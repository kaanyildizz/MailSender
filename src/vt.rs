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

use crate::yapilandirma::{Islem, KaynakTuru, Kural, Veritabani};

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
    Sayi,
    /// Değer "GG.AA.YYYY" biçiminde gelir.
    Tarih,
    /// Değer "GG.AA.YYYY SS:DD" biçiminde gelir.
    TarihSaat,
}

impl Kolon {
    pub fn bicim(&self) -> Bicim {
        match self.oid {
            20 | 21 | 23 | 700 | 701 | 1700 => Bicim::Sayi,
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
    anahtar_var: bool,
    secim: String,
    from_where: String,
    parametreler: Vec<String>,
    /// Teşhis için: kaynağın FROM kısmı ve her koşul ayrı ayrı.
    from: String,
    parcalar: Vec<KosulParcasi>,
    /// Anahtarlı türlerde örtük koşul: (anahtar kolon adı, SQL).
    anahtar_kosulu: Option<(String, String)>,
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

/// Liste maillerinde gövde ve konuda kullanılabilen özel alanlar.
pub const LISTE_ALANLARI: [&str; 2] = ["kayit_sayisi", "tarih"];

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

pub async fn planla(c: &Client, k: &Kural) -> Result<Plan> {
    let katalog = kolonlar(c, k).await?;
    let turler: HashMap<&str, &Kolon> = katalog.iter().map(|x| (x.ad.as_str(), x)).collect();
    let tum: Vec<String> = katalog.iter().filter(|x| x.varsayilan).map(|x| x.ad.clone()).collect();
    let kolonlar = kullanilan_kolonlar(k, &tum);
    let anahtar_var = k.gonderim.kayit_izler();
    if anahtar_var && k.anahtar_kolon.is_empty() {
        bail!("Anahtar kolon seçilmemiş");
    }

    let mut denetle: Vec<&str> = kolonlar.iter().map(String::as_str).chain(k.kosullar.iter().map(|x| x.kolon.as_str())).collect();
    if anahtar_var {
        denetle.push(&k.anahtar_kolon);
    }
    let eksik: Vec<&str> = denetle.into_iter().filter(|x| !turler.contains_key(x)).collect();
    if !eksik.is_empty() {
        bail!("Kaynakta olmayan kolon: {}", eksik.join(", "));
    }

    let mut kosullar = Vec::new();
    let anahtar_kosulu = anahtar_var.then(|| (k.anahtar_kolon.clone(), format!("kaynak.{} IS NOT NULL", tirnakla(&k.anahtar_kolon))));
    if let Some((_, sql)) = &anahtar_kosulu {
        kosullar.push(sql.clone());
    }
    let mut parametreler = Vec::new();
    let mut parcalar = Vec::new();
    for x in &k.kosullar {
        let kol = format!("kaynak.{}", tirnakla(&x.kolon));
        // Tür adı veritabanının kendisinden gelir (kullanıcı girdisi değil).
        let tur = &turler[x.kolon.as_str()].tur;
        let karsilastir = |op: &str| (format!("{kol} {op} ("), format!(")::{tur}"), Some(x.deger.clone()));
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
        };
        let parca = KosulParcasi { aciklama: x.aciklama(), on, arka, deger };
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
    if anahtar_var {
        secim.push(format!("kaynak.{}::text", tirnakla(&k.anahtar_kolon)));
    }
    secim.extend(kolonlar.iter().map(|x| bicimle(turler[x.as_str()])));
    if secim.is_empty() {
        secim.push("NULL".into());
    }
    let bicimler = kolonlar.iter().map(|x| (x.clone(), turler[x.as_str()].bicim())).collect();
    let from = kaynak_from(&kaynak_sql(k)?);
    Ok(Plan {
        kolonlar,
        bicimler,
        anahtar_var,
        secim: secim.join(", "),
        from_where: format!("{from} WHERE {}", kosullar.join(" AND ")),
        parametreler,
        from,
        parcalar,
        anahtar_kosulu,
    })
}

#[derive(Debug, Clone)]
pub struct Satir {
    pub anahtar: String,
    pub degerler: HashMap<String, Option<String>>,
}

impl Satir {
    /// Kaydın değişip değişmediğini anlamak için kullanılan özet.
    pub fn parmak_izi(&self, kolonlar: &[String]) -> String {
        kolonlar
            .iter()
            .map(|k| self.degerler.get(k).cloned().flatten().unwrap_or_else(|| "\u{0}".into()))
            .collect::<Vec<_>>()
            .join("\u{1f}")
    }
}

fn satira(plan: &Plan, r: &Row) -> Satir {
    let ofset = usize::from(plan.anahtar_var);
    let anahtar = if plan.anahtar_var { r.get::<_, Option<String>>(0).unwrap_or_default() } else { String::new() };
    let degerler = plan.kolonlar.iter().enumerate().map(|(i, k)| (k.clone(), r.get::<_, Option<String>>(i + ofset))).collect();
    Satir { anahtar, degerler }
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

/// Koşulu sağlayan kayıtların sadece anahtarları (tekil). Kolon değerleri gerekmediğinde.
pub async fn eslesen_anahtarlar(c: &Client, plan: &Plan, anahtar_kolon: &str) -> Result<Vec<String>> {
    let sql = format!(
        "SELECT DISTINCT kaynak.{}::text {} LIMIT {}",
        tirnakla(anahtar_kolon),
        plan.from_where,
        AZAMI_SATIR + 1
    );
    let satirlar = oku(c, &sql, &plan.parametreler).await.context("Kural sorgusu çalışmadı")?;
    if satirlar.len() > AZAMI_SATIR {
        bail!("Koşulu sağlayan kayıt sayısı {AZAMI_SATIR}'i aşıyor; koşulları daraltın");
    }
    Ok(satirlar.iter().map(|r| r.get::<_, String>(0)).collect())
}

/// Anahtarları verilen kayıtlardan hâlâ koşulu sağlayanlar.
pub async fn anahtarlarla(c: &Client, plan: &Plan, anahtar_kolon: &str, anahtarlar: &[String]) -> Result<Vec<Satir>> {
    if anahtarlar.is_empty() {
        return Ok(Vec::new());
    }
    let mut p = plan.parametreler.clone();
    p.push(anahtarlar.join("\u{1f}"));
    let sql = format!(
        "SELECT {} {} AND kaynak.{}::text = ANY (string_to_array(${}::text, chr(31))) LIMIT {}",
        plan.secim,
        plan.from_where,
        tirnakla(anahtar_kolon),
        p.len(),
        AZAMI_SATIR + 1
    );
    let satirlar = oku(c, &sql, &p).await.context("Kayıt okunamadı")?;
    Ok(satirlar.iter().map(|r| satira(plan, r)).collect())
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
    if let Some((ad, sql)) = &plan.anahtar_kosulu {
        let r = oku(c, &format!("SELECT count(*) {} WHERE {sql}", plan.from), &[]).await.context("Sayım sorgusu çalışmadı")?;
        kosullar.push((format!("anahtar kolon {ad} dolu"), r[0].get(0)));
    }
    for p in &plan.parcalar {
        let deger: Vec<String> = p.deger.iter().cloned().collect();
        let sql = format!("SELECT count(*) {} WHERE {}", plan.from, p.sql(1));
        let r = oku(c, &sql, &deger).await.with_context(|| format!("Koşul sayılamadı: {}", p.aciklama))?;
        kosullar.push((p.aciklama.clone(), r[0].get(0)));
    }
    Ok(Sayim { eslesen, kaynak: Some(kaynak), kosullar })
}

