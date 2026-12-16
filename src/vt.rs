//! Kurum veritabanı (PostgreSQL) erişimi. Sadece okuma.
//!
//! Güvenlik:
//! - Her sorgu `BEGIN TRANSACTION READ ONLY` ... `ROLLBACK` arasında çalışır.
//!   INSERT, UPDATE, DELETE, DDL, nextval gibi yazma işlemleri veritabanı
//!   tarafından reddedilir; oturum ayarı değişiklikleri (set_config) geri alınır.
//!   Oturum da ayrıca salt okunur açılır ve her sorguya 60 sn süre sınırı konur.
//! - Kullanıcının yazdığı sorgu sadece hazırlanmış ifade (extended protocol)
//!   olarak ve `SELECT ... FROM (<sorgu>) AS kaynak` içine sarılarak çalışır:
//!   tek ifade olmak zorundadır ve bir alt sorgu olmalıdır (SELECT veya VALUES).
//! - Kolon adları sorgunun/tablonun kendi kolon listesinden doğrulanır ve
//!   tırnaklanır. Koşul değerleri ve kayıt anahtarları sorguya hiçbir zaman
//!   metin olarak eklenmez; parametre olarak gider.

use std::{collections::HashMap, time::Duration};

use anyhow::{Context, Result, bail};
use tokio_postgres::{Client, NoTls, Row, types::ToSql};

use crate::yapilandirma::{Islem, KaynakTuru, Kosul, Kural, Veritabani};

/// Bir kural için bir seferde okunacak en fazla kayıt.
pub const AZAMI_SATIR: usize = 100_000;

pub async fn baglan(v: &Veritabani) -> Result<Client> {
    if v.sunucu.trim().is_empty() || v.veritabani.trim().is_empty() || v.kullanici.trim().is_empty() {
        bail!("Veritabanı bilgileri eksik (sunucu, veritabanı ve kullanıcı gerekli)");
    }
    let mut ayar = tokio_postgres::Config::new();
    ayar.host(v.sunucu.trim())
        .port(v.port)
        .dbname(v.veritabani.trim())
        .user(v.kullanici.trim())
        .application_name("MailSender")
        .connect_timeout(Duration::from_secs(10))
        .keepalives_idle(Duration::from_secs(60))
        .options("-c default_transaction_read_only=on -c statement_timeout=60000");
    if !v.sifre.is_empty() {
        ayar.password(v.sifre.as_str());
    }
    let (istemci, baglanti) = ayar.connect(NoTls).await.context("Veritabanına bağlanılamadı")?;
    tokio::spawn(async move {
        if let Err(e) = baglanti.await {
            tracing::warn!("Veritabanı bağlantısı koptu: {e}");
        }
    });
    Ok(istemci)
}

/// Bağlantı veya sorgu hatasında kullanıcıya ne yapması gerektiği. Sunucu
/// mesajları sunucunun dilinde gelebildiği için SQLSTATE koduna ve işletim
/// sistemi hata türüne bakılır, metne değil.
pub fn hata_ipucu(e: &anyhow::Error) -> Option<&'static str> {
    use std::io::ErrorKind;
    for x in e.chain() {
        if let Some(pg) = x.downcast_ref::<tokio_postgres::Error>()
            && let Some(kod) = pg.code()
        {
            let ipucu = match kod.code() {
                "28P01" => "Kullanıcı adı veya şifre yanlış. Bilgileri veritabanı yöneticisinden teyit edin.",
                "28000" => "Veritabanı sunucusu bu bilgisayardan gelen bağlantıya izin vermiyor. Veritabanı yöneticisinden, bu bilgisayarın IP adresini bu kullanıcı ve veritabanı için pg_hba.conf dosyasına eklemesini isteyin.",
                "3D000" => "Bu adda bir veritabanı yok. Veritabanı adını kontrol edin (büyük/küçük harf fark eder).",
                "42501" => "Kullanıcının bu veritabanına veya tablolara erişim yetkisi yok. Veritabanı yöneticisinden gerekli tablolar için SELECT (ve veritabanı için CONNECT) yetkisi isteyin.",
                "53300" => "Veritabanı sunucusunda bağlantı sınırı dolu. Biraz sonra tekrar deneyin; sürerse veritabanı yöneticisine bildirin.",
                _ => continue,
            };
            return Some(ipucu);
        }
        if let Some(io) = x.downcast_ref::<std::io::Error>() {
            if matches!(io.raw_os_error(), Some(11001 | 11004)) {
                return Some("Sunucu adı bulunamadı. Sunucu adını veya IP adresini kontrol edin.");
            }
            match io.kind() {
                ErrorKind::ConnectionRefused => {
                    return Some("Sunucuya ulaşıldı ama bu portta PostgreSQL yanıt vermiyor. Portu (genelde 5432) kontrol edin. Doğruysa PostgreSQL'in çalıştığını ve dışarıdan bağlantı kabul ettiğini (listen_addresses) veritabanı yöneticisine sorun.");
                }
                ErrorKind::TimedOut => {
                    return Some("Sunucuya ulaşılamadı (zaman aşımı). Sunucu adresini kontrol edin. Doğruysa aradaki güvenlik duvarının bu bilgisayardan veritabanı portuna izin verdiğini BT ile kontrol edin.");
                }
                _ => {}
            }
        }
    }
    if format!("{e:#}").contains("password missing") {
        return Some("Bu kullanıcı için şifre gerekiyor. Şifre alanını doldurun.");
    }
    None
}

/// Hatanın kullanıcıya gösterilecek metni. Sunucu giriş sırasındaki hata
/// mesajını kendi dilinde ve kodlamasında gönderir; Türkçe sunucularda metin
/// bozuk gelir (\u{FFFD}). O durumda bozuk metin yerine hata kodu yazılır.
pub fn hata_metni(e: &anyhow::Error) -> String {
    let m = format!("{e:#}");
    if !m.contains('\u{FFFD}') {
        return m;
    }
    let kod = e.chain().find_map(|x| x.downcast_ref::<tokio_postgres::Error>().and_then(|p| p.code()).map(|c| c.code().to_string()));
    match kod {
        Some(k) => format!("{e}: sunucu hata kodu {k}"),
        None => m,
    }
}

fn refler(p: &[String]) -> Vec<&(dyn ToSql + Sync)> {
    p.iter().map(|x| x as &(dyn ToSql + Sync)).collect()
}

/// Sorguyu salt okunur bir işlem içinde çalıştırır ve işlemi geri alır.
async fn oku(c: &Client, sql: &str, p: &[String]) -> Result<Vec<Row>> {
    c.batch_execute("BEGIN TRANSACTION READ ONLY").await.context("Salt okunur işlem başlatılamadı")?;
    let sonuc = c.query(sql, &refler(p)).await;
    c.batch_execute("ROLLBACK").await.context("İşlem kapatılamadı")?;
    Ok(sonuc?)
}

/// Sorguyu çalıştırmadan hazırlar (kolon adları ve türleri için).
async fn hazirla(c: &Client, sql: &str) -> Result<tokio_postgres::Statement> {
    c.batch_execute("BEGIN TRANSACTION READ ONLY").await.context("Salt okunur işlem başlatılamadı")?;
    let sonuc = c.prepare(sql).await;
    c.batch_execute("ROLLBACK").await.context("İşlem kapatılamadı")?;
    Ok(sonuc?)
}

pub fn tirnakla(ad: &str) -> String {
    format!("\"{}\"", ad.replace('"', "\"\""))
}

fn like_kacis(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

#[derive(Debug, Clone)]
pub struct TabloBilgisi {
    pub sema: String,
    pub ad: String,
}

/// Kullanıcının görebildiği tablo ve view'ler.
pub async fn tablolar(c: &Client) -> Result<Vec<TabloBilgisi>> {
    let satirlar = oku(
        c,
        "SELECT table_schema::text, table_name::text
           FROM information_schema.tables
          WHERE table_schema NOT IN ('pg_catalog', 'information_schema')
            AND table_schema NOT LIKE 'pg\\_%'
          ORDER BY 1, 2",
        &[],
    )
    .await
    .context("Tablo listesi okunamadı")?;
    Ok(satirlar.iter().map(|r| TabloBilgisi { sema: r.get(0), ad: r.get(1) }).collect())
}

/// Tek kolonlu birincil anahtar varsa adı.
pub async fn birincil_anahtar(c: &Client, sema: &str, tablo: &str) -> Result<Option<String>> {
    let satirlar = oku(
        c,
        "SELECT a.attname::text
           FROM pg_catalog.pg_index i
           JOIN pg_catalog.pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = ANY (i.indkey)
          WHERE i.indrelid = to_regclass(format('%I.%I', $1::text, $2::text))
            AND i.indisprimary",
        &[sema.to_string(), tablo.to_string()],
    )
    .await
    .context("Birincil anahtar okunamadı")?;
    Ok(if satirlar.len() == 1 { Some(satirlar[0].get(0)) } else { None })
}

/// Kuralın veri kaynağı: tablo için `SELECT * FROM "şema"."tablo"`, sorgu için
/// kullanıcının sorgusu (sondaki noktalı virgüller atılır).
pub fn kaynak_sql(k: &Kural) -> Result<String> {
    match k.kaynak {
        KaynakTuru::Tablo => {
            if k.tablo.trim().is_empty() {
                bail!("Tablo seçilmemiş");
            }
            Ok(format!("SELECT * FROM {}.{}", tirnakla(&k.sema), tirnakla(&k.tablo)))
        }
        KaynakTuru::Sorgu => {
            let mut s = k.sorgu.trim();
            while let Some(x) = s.strip_suffix(';') {
                s = x.trim_end();
            }
            if s.is_empty() {
                bail!("Sorgu boş");
            }
            Ok(s.to_string())
        }
    }
}

/// Alt sorgu olarak sarılmış kaynak. Satır sonları, kullanıcının sorgusundaki
/// `--` yorumunun sarmalayıcıyı etkilemesini önler.
fn kaynak_from(kaynak: &str) -> String {
    format!("FROM (\n{kaynak}\n) AS kaynak")
}

#[derive(Debug, Clone)]
pub struct Kolon {
    pub ad: String,
    /// Kullanıcıya gösterilen tür adı, ör. "int4", "date", "geometry".
    pub tur_adi: String,
    /// Kolon seçilmediğinde listede gösterilir mi? Geometri ve ikili
    /// veri kolonları mailde anlamsız ve çok büyük olduğu için hayır.
    pub varsayilan: bool,
    /// Dönüşüm için tam tür adı, ör. "pg_catalog"."int4".
    tur: String,
    oid: u32,
}

/// Ek dosyalarda (Excel) hücre türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bicim {
    Metin,
    /// Tamsayı (ada, parsel, kimlik): olduğu gibi gösterilir.
    Sayi,
    /// Ondalıklı sayı (numeric, real, double): mailde ve PDF'te Türkçe biçimde (2.300,25).
    Ondalik,
    /// Değer "GG.AA.YYYY" biçiminde gelir.
    Tarih,
    /// Değer "GG.AA.YYYY SS:DD" biçiminde gelir.
    TarihSaat,
}

impl Kolon {
    /// Testler için: veritabanına bağlanmadan kolon.
    #[cfg(test)]
    pub fn deneme(ad: &str, tur_adi: &str, oid: u32) -> Self {
        Self { ad: ad.into(), tur_adi: tur_adi.into(), varsayilan: true, tur: format!("pg_catalog.{tur_adi}"), oid }
    }

    /// Mantıksal (boolean) kolon mu?
    pub fn mantiksal(&self) -> bool {
        self.oid == 16
    }

    pub fn bicim(&self) -> Bicim {
        match self.oid {
            20 | 21 | 23 => Bicim::Sayi,
            700 | 701 | 1700 => Bicim::Ondalik,
            1082 => Bicim::Tarih,
            1114 | 1184 => Bicim::TarihSaat,
            _ => Bicim::Metin,
        }
    }
}

/// Mailde varsayılan olarak gösterilmeyen türler.
const BUYUK_TURLER: [&str; 7] = ["bytea", "geometry", "geography", "raster", "tsvector", "box2d", "box3d"];

/// Kaynağın kolonları. Sorgu çalıştırılmaz, sadece hazırlanır.
pub async fn kolonlar(c: &Client, k: &Kural) -> Result<Vec<Kolon>> {
    let kaynak = kaynak_sql(k)?;
    let st = hazirla(c, &format!("SELECT * {} LIMIT 0", kaynak_from(&kaynak))).await.map_err(|e| {
        let ne = match k.kaynak {
            KaynakTuru::Tablo => format!("{}.{} okunamadı (tablo yok veya okuma yetkisi yok)", k.sema, k.tablo),
            KaynakTuru::Sorgu => "Sorgu hatalı".to_string(),
        };
        e.context(ne)
    })?;
    let mut v: Vec<Kolon> = Vec::new();
    for kol in st.columns() {
        if v.iter().any(|x| x.ad == kol.name()) {
            bail!(
                "Sorguda '{}' adlı iki kolon var. Birine AS ile farklı bir ad verin (ör. iller.adi AS il_adi).",
                kol.name()
            );
        }
        let t = kol.type_();
        v.push(Kolon {
            ad: kol.name().to_string(),
            tur_adi: t.name().to_string(),
            varsayilan: !BUYUK_TURLER.contains(&t.name()),
            tur: format!("{}.{}", tirnakla(t.schema()), tirnakla(t.name())),
            oid: t.oid(),
        });
    }
    if v.is_empty() {
        bail!("Kaynakta hiç kolon yok");
    }
    Ok(v)
}

/// Kuralın doğrulanmış sorgu planı.
#[derive(Debug, Clone)]
pub struct Plan {
    /// Okunan kolonlar (anahtar hariç).
    pub kolonlar: Vec<String>,
    /// Okunan kolonların ek dosyalardaki hücre türü.
    pub bicimler: HashMap<String, Bicim>,
    secim: String,
    from_where: String,
    parametreler: Vec<String>,
    /// Teşhis için: kaynağın FROM kısmı ve her koşul ayrı ayrı.
    from: String,
    parcalar: Vec<KosulParcasi>,
}

/// Tek bir koşulun SQL'i: `on $n::text arka` (değer yoksa yalnızca `on`).
#[derive(Debug, Clone)]
struct KosulParcasi {
    aciklama: String,
    on: String,
    arka: String,
    deger: Option<String>,
}

impl KosulParcasi {
    fn sql(&self, n: usize) -> String {
        match self.deger {
            Some(_) => format!("{}${n}::text{}", self.on, self.arka),
            None => self.on.clone(),
        }
    }
}

/// "Eşleşen kayıtları say" sonucu. Eşleşen 0 ise koşul koşul döküm de verilir.
#[derive(Debug, Clone, PartialEq)]
pub struct Sayim {
    pub eslesen: i64,
    /// Kaynaktaki toplam kayıt (koşulsuz); yalnızca eşleşen 0 iken dolu.
    pub kaynak: Option<i64>,
    /// (koşul açıklaması, yalnız bu koşula uyan kayıt sayısı); yalnızca eşleşen 0 iken dolu.
    pub kosullar: Vec<(String, i64)>,
}


/// Kuralın kullandığı kolonlar. `tum`: kolon seçilmediğinde gösterilecek kolonlar.
pub fn kullanilan_kolonlar(k: &Kural, tum: &[String]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if k.mail_kolonlari.is_empty() {
        v.extend(tum.iter().cloned());
    } else {
        v.extend(k.mail_kolonlari.iter().map(|m| m.kolon.clone()));
    }
    let mut gorulen = std::collections::HashSet::new();
    v.retain(|c| gorulen.insert(c.clone()));
    v
}

/// Değeri mailde okunur biçimde gösterir (tarih: GG.AA.YYYY, mantıksal: Evet/Hayır).
fn bicimle(kol: &Kolon) -> String {
    let k = format!("kaynak.{}", tirnakla(&kol.ad));
    match kol.oid {
        1082 => format!("to_char({k}, 'DD.MM.YYYY')"),
        1114 | 1184 => format!("to_char({k}, 'DD.MM.YYYY HH24:MI')"),
        16 => format!("CASE WHEN {k} THEN 'Evet' WHEN NOT {k} THEN 'Hayır' END"),
        _ => format!("{k}::text"),
    }
}

/// Değer yalnızca tarih mi (YYYY-AA-GG, saatsiz)?
fn yalniz_tarih(v: &str) -> bool {
    let b = v.trim().as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Tek bir koşulun SQL parçası. Kolon adı tırnaklanır, tür adı veritabanından
/// gelir; kullanıcı değeri yalnızca parametre olarak gider.
fn kosul_parcasi(x: &Kosul, kolon: &Kolon) -> Result<KosulParcasi> {
    let kol = format!("kaynak.{}", tirnakla(&x.kolon));
    // Saatli (timestamp) kolon yalnızca tarihle karşılaştırılıyorsa gün üzerinden
    // karşılaştırılır: "bu tarihte 01.01.2025" o günün tamamı, "bu tarih veya öncesi"
    // o günün sonuna kadar demektir (yalnızca gece yarısı değil).
    let gun_bazinda = matches!(kolon.oid, 1114 | 1184) && yalniz_tarih(&x.deger);
    // Tür adı veritabanının kendisinden gelir (kullanıcı girdisi değil).
    let tur = &kolon.tur;
    let karsilastir = |op: &str| {
        if gun_bazinda {
            (format!("({kol})::date {op} ("), ")::date".to_string(), Some(x.deger.trim().to_string()))
        } else {
            (format!("{kol} {op} ("), format!(")::{tur}"), Some(x.deger.clone()))
        }
    };
    let (on, arka, deger) = match x.islem {
        Islem::Esit => karsilastir("="),
        Islem::EsitDegil => karsilastir("IS DISTINCT FROM"),
        Islem::Buyuk => karsilastir(">"),
        Islem::BuyukEsit => karsilastir(">="),
        Islem::Kucuk => karsilastir("<"),
        Islem::KucukEsit => karsilastir("<="),
        Islem::Bos => (format!("{kol} IS NULL"), String::new(), None),
        Islem::Dolu => (format!("{kol} IS NOT NULL"), String::new(), None),
        Islem::BosMetin => (format!("{kol}::text = ''"), String::new(), None),
        Islem::Icerir => (format!("{kol}::text ILIKE "), String::new(), Some(format!("%{}%", like_kacis(&x.deger)))),
        Islem::IleBaslar => (format!("{kol}::text ILIKE "), String::new(), Some(format!("{}%", like_kacis(&x.deger)))),
        Islem::KalanSure => {
            // Bugün (dahil) ile bugün + N birim (dahil) arası; geçmiş tarihler hariç.
            // Parametre yalnızca sayı ve sabit birim adından oluşur ("30 days").
            if !matches!(kolon.oid, 1082 | 1114 | 1184) {
                bail!("Kalan süre koşulu yalnızca tarih kolonlarında kullanılabilir; '{}' tarih kolonu değil", x.kolon);
            }
            let Some(n) = x.sure() else {
                bail!("'{}' kalan süre koşulunda süre 1 ile {} arasında bir sayı olmalı", x.kolon, crate::yapilandirma::SURE_AZAMI);
            };
            let birim = x.birim.unwrap_or_default().sql();
            (
                format!("({kol} >= CURRENT_DATE AND {kol} < CURRENT_DATE + "),
                "::interval + interval '1 day')".to_string(),
                Some(format!("{n} {birim}")),
            )
        }
    };
    Ok(KosulParcasi { aciklama: x.aciklama(), on, arka, deger })
}

pub async fn planla(c: &Client, k: &Kural) -> Result<Plan> {
    let katalog = kolonlar(c, k).await?;
    let turler: HashMap<&str, &Kolon> = katalog.iter().map(|x| (x.ad.as_str(), x)).collect();
    let tum: Vec<String> = katalog.iter().filter(|x| x.varsayilan).map(|x| x.ad.clone()).collect();
    let kolonlar = kullanilan_kolonlar(k, &tum);

    if k.anlik_gonder && k.anahtar_kolon.trim().is_empty() {
        bail!("\"Yeni kayıt gelince\" gönderimi için kayıtları ayırt eden kolon seçilmemiş (Mailler sayfası, Gönderim bölümü)");
    }
    let mut denetle: Vec<&str> = kolonlar.iter().map(String::as_str).chain(k.kosullar.iter().map(|x| x.kolon.as_str())).collect();
    if k.anlik_gonder {
        denetle.push(&k.anahtar_kolon);
    }
    let eksik: Vec<&str> = denetle.into_iter().filter(|x| !turler.contains_key(x)).collect();
    if !eksik.is_empty() {
        bail!("Kaynakta olmayan kolon: {}", eksik.join(", "));
    }

    let mut kosullar = Vec::new();
    let mut parametreler = Vec::new();
    let mut parcalar = Vec::new();
    for x in &k.kosullar {
        let parca = kosul_parcasi(x, turler[x.kolon.as_str()])?;
        if let Some(d) = &parca.deger {
            parametreler.push(d.clone());
        }
        kosullar.push(parca.sql(parametreler.len()));
        parcalar.push(parca);
    }
    if kosullar.is_empty() {
        kosullar.push("TRUE".into());
    }

    let mut secim = Vec::new();
    secim.extend(kolonlar.iter().map(|x| bicimle(turler[x.as_str()])));
    if secim.is_empty() {
        secim.push("NULL".into());
    }
    let bicimler = kolonlar.iter().map(|x| (x.clone(), turler[x.as_str()].bicim())).collect();
    let from = kaynak_from(&kaynak_sql(k)?);
    Ok(Plan {
        kolonlar,
        bicimler,
        secim: secim.join(", "),
        from_where: format!("{from} WHERE {}", kosullar.join(" AND ")),
        parametreler,
        from,
        parcalar,
    })
}

#[derive(Debug, Clone)]
pub struct Satir {
    pub degerler: HashMap<String, Option<String>>,
}

fn satira(plan: &Plan, r: &Row) -> Satir {
    let degerler = plan.kolonlar.iter().enumerate().map(|(i, k)| (k.clone(), r.get::<_, Option<String>>(i))).collect();
    Satir { degerler }
}

/// Koşulu sağlayan tüm kayıtlar (en fazla AZAMI_SATIR).
pub async fn eslesenler(c: &Client, plan: &Plan) -> Result<Vec<Satir>> {
    let sql = format!("SELECT {} {} LIMIT {}", plan.secim, plan.from_where, AZAMI_SATIR + 1);
    let satirlar = oku(c, &sql, &plan.parametreler).await.context("Kural sorgusu çalışmadı")?;
    if satirlar.len() > AZAMI_SATIR {
        bail!("Koşulu sağlayan kayıt sayısı {AZAMI_SATIR}'i aşıyor; koşulları daraltın");
    }
    Ok(satirlar.iter().map(|r| satira(plan, r)).collect())
}

/// Koşulu sağlayan kayıtların anahtarları (tekil, boş olmayan). Anlık gönderimde
/// koşula yeni giren kaydı tanımak için kullanılır.
pub async fn eslesen_anahtarlar(c: &Client, plan: &Plan, anahtar_kolon: &str) -> Result<Vec<String>> {
    let kol = format!("kaynak.{}", tirnakla(anahtar_kolon));
    let sql = format!("SELECT DISTINCT {kol}::text {} AND {kol} IS NOT NULL LIMIT {}", plan.from_where, AZAMI_SATIR + 1);
    let satirlar = oku(c, &sql, &plan.parametreler).await.context("Anahtar sorgusu çalışmadı")?;
    if satirlar.len() > AZAMI_SATIR {
        bail!("Koşulu sağlayan kayıt sayısı {AZAMI_SATIR}'i aşıyor; koşulları daraltın");
    }
    Ok(satirlar.iter().map(|r| r.get::<_, String>(0)).collect())
}

pub async fn sayi(c: &Client, plan: &Plan) -> Result<i64> {
    let sql = format!("SELECT count(*) {}", plan.from_where);
    let r = oku(c, &sql, &plan.parametreler).await.context("Sayım sorgusu çalışmadı")?;
    Ok(r[0].get(0))
}

/// Eşleşen kayıt sayısı; 0 ise kaynaktaki toplam ve her koşulun tek başına
/// geçirdiği kayıt sayısı da hesaplanır (hangi koşulun kayıtları elediğini görmek için).
pub async fn sayim(c: &Client, plan: &Plan) -> Result<Sayim> {
    let eslesen = sayi(c, plan).await?;
    if eslesen > 0 {
        return Ok(Sayim { eslesen, kaynak: None, kosullar: Vec::new() });
    }
    let r = oku(c, &format!("SELECT count(*) {}", plan.from), &[]).await.context("Sayım sorgusu çalışmadı")?;
    let kaynak: i64 = r[0].get(0);
    let mut kosullar = Vec::new();
    for p in &plan.parcalar {
        let deger: Vec<String> = p.deger.iter().cloned().collect();
        let sql = format!("SELECT count(*) {} WHERE {}", plan.from, p.sql(1));
        let r = oku(c, &sql, &deger).await.with_context(|| format!("Koşul sayılamadı: {}", p.aciklama))?;
        kosullar.push((p.aciklama.clone(), r[0].get(0)));
    }
    Ok(Sayim { eslesen, kaynak: Some(kaynak), kosullar })
}


#[cfg(test)]
mod ipucu_testleri {
    use super::*;

    #[test]
    fn saatli_kolonda_tarih_gun_bazinda() {
        let k = |islem, deger: &str| Kosul { kolon: "onay".into(), islem, deger: deger.into(), birim: None };
        let saatli = Kolon::deneme("onay", "timestamp", 1114);
        let tarih = Kolon::deneme("onay", "date", 1082);
        // Saatli kolon + yalnızca tarih: gün üzerinden ("bu tarihte" o günün tamamı).
        let p = kosul_parcasi(&k(Islem::Esit, "2025-01-01"), &saatli).unwrap();
        assert_eq!(p.sql(1), "(kaynak.\"onay\")::date = ($1::text)::date");
        let p = kosul_parcasi(&k(Islem::KucukEsit, "2025-01-01"), &saatli).unwrap();
        assert!(p.sql(1).starts_with("(kaynak.\"onay\")::date <= "));
        // Saat de yazılmışsa kolonun kendi türüyle.
        let p = kosul_parcasi(&k(Islem::Buyuk, "2025-01-01 14:30"), &saatli).unwrap();
        assert_eq!(p.sql(1), "kaynak.\"onay\" > ($1::text)::pg_catalog.timestamp");
        // Düz tarih kolonu değişmez.
        let p = kosul_parcasi(&k(Islem::Buyuk, "2025-08-01"), &tarih).unwrap();
        assert_eq!(p.sql(1), "kaynak.\"onay\" > ($1::text)::pg_catalog.date");
        assert!(yalniz_tarih("2025-01-01") && !yalniz_tarih("01.01.2025") && !yalniz_tarih("2025-1-01"));
    }

    fn dene(sunucu: &str, port: u16, kullanici: &str, sifre: &str) -> (String, Option<&'static str>) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let v = Veritabani {
            sunucu: sunucu.into(),
            port,
            veritabani: "testkadikoy".into(),
            kullanici: kullanici.into(),
            sifre: sifre.into(),
        };
        let e = rt.block_on(baglan(&v)).err().expect("bağlanmamalı");
        (format!("{e:#}"), hata_ipucu(&e))
    }

    #[test]
    fn kapali_port() {
        let (m, i) = dene("127.0.0.1", 1, "x", "x");
        assert!(i.is_some_and(|i| i.contains("Portu")), "{m}");
    }

    /// Ağ ve yerel PostgreSQL gerektirir: cargo test ipucu_agi -- --ignored --nocapture
    #[test]
    #[ignore]
    fn ipucu_agi() {
        for (s, p, k, sf) in [("yok-sunucu.invalid", 5432, "x", "x"), ("127.0.0.1", 5432, "mailsender_deneme_yok", "yanlis"), ("127.0.0.1", 5432, "mailsender_deneme_yok", "")] {
            let (m, i) = dene(s, p, k, sf);
            println!("{s}:{p} {k}\n  hata: {m}\n  ipucu: {i:?}");
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            let v = Veritabani { sunucu: s.into(), port: p, veritabani: "testkadikoy".into(), kullanici: k.into(), sifre: sf.into() };
            println!("  gösterilen: {}", hata_metni(&rt.block_on(baglan(&v)).err().unwrap()));
        }
    }
}
