//! config.toml: bağlantı, SMTP, kurum bilgileri, servis ayarları ve kurallar.
//!
//! Dosya exe ile aynı dizindedir. Arayüz yazar, servis okur. Şifreler
//! `dpapi:...` biçiminde şifreli saklanır (bkz. sifreleme.rs).

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::sifreleme;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Yapilandirma {
    pub veritabani: Veritabani,
    pub smtp: Smtp,
    pub kurum: Kurum,
    pub servis: ServisAyari,
    #[serde(rename = "kural")]
    pub kurallar: Vec<Kural>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Veritabani {
    pub sunucu: String,
    pub port: u16,
    pub veritabani: String,
    pub kullanici: String,
    /// Bellekte düz metin; dosyada şifreli.
    pub sifre: String,
}

impl Default for Veritabani {
    fn default() -> Self {
        Self {
            sunucu: String::new(),
            port: 5432,
            veritabani: String::new(),
            kullanici: String::new(),
            sifre: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Guvenlik {
    /// Şifresiz (genellikle port 25, iç ağ relay).
    #[default]
    Yok,
    /// Düz bağlanıp STARTTLS ile şifreler (genellikle 587).
    Starttls,
    /// Baştan TLS (genellikle 465).
    Tls,
}

impl Guvenlik {
    pub const HEPSI: [Guvenlik; 3] = [Guvenlik::Yok, Guvenlik::Starttls, Guvenlik::Tls];

    pub fn etiket(self) -> &'static str {
        match self {
            Guvenlik::Yok => "Şifrelemesiz",
            Guvenlik::Starttls => "STARTTLS",
            Guvenlik::Tls => "SSL/TLS",
        }
    }

    /// Bu güvenlik türü için alışılmış port.
    pub fn varsayilan_port(self) -> u16 {
        match self {
            Guvenlik::Yok => 25,
            Guvenlik::Starttls => 587,
            Guvenlik::Tls => 465,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Smtp {
    pub sunucu: String,
    pub port: u16,
    pub guvenlik: Guvenlik,
    /// Kurum içi sunucularda kendinden imzalı sertifika olabilir; false ise sertifika denetlenmez.
    pub sertifika_dogrula: bool,
    /// false: izinli relay (IP ile izin), kullanıcı adı/şifre gönderilmez.
    pub kimlik_dogrulama: bool,
    pub kullanici_adi: String,
    pub sifre: String,
    pub gonderen_adres: String,
    pub gonderen_ad: String,
    /// Test maillerinin gönderileceği adres.
    pub test_alicisi: String,
    /// Bir mailin (ekler dahil) en büyük boyutu, MB. Ekler bu sınırı aşmayacak şekilde hazırlanır.
    pub azami_mail_mb: u32,
}

impl Smtp {
    /// Bayt cinsinden mail boyutu sınırı (1..100 MB).
    pub fn azami_bayt(&self) -> usize {
        self.azami_mail_mb.clamp(1, 100) as usize * 1024 * 1024
    }
}

impl Default for Smtp {
    fn default() -> Self {
        Self {
            sunucu: String::new(),
            port: 25,
            guvenlik: Guvenlik::Yok,
            sertifika_dogrula: true,
            kimlik_dogrulama: false,
            kullanici_adi: String::new(),
            sifre: String::new(),
            gonderen_adres: String::new(),
            gonderen_ad: String::new(),
            test_alicisi: String::new(),
            azami_mail_mb: 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Kurum {
    /// Exe dizinindeki logo dosyasının adı (ör. logo.png). Boşsa logosuz.
    pub logo_dosyasi: String,
    pub bakanlik_adi: String,
    pub mudurluk_adi: String,
    pub kurum_adi: String,
    pub uygulama_adi: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServisAyari {
    /// Veritabanı kaç saniyede bir kontrol edilir.
    pub yoklama_araligi_sn: u64,
    /// Bir turda en fazla kaç mail gönderilir (toplu gönderime karşı fren).
    pub tur_basina_azami_mail: u32,
    /// Geçici hatada en fazla deneme; sonra HATA.
    pub azami_deneme: u32,
}

impl Default for ServisAyari {
    fn default() -> Self {
        Self { yoklama_araligi_sn: 30, tur_basina_azami_mail: 50, azami_deneme: 10 }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Islem {
    #[default]
    Esit,
    EsitDegil,
    Buyuk,
    BuyukEsit,
    Kucuk,
    KucukEsit,
    Bos,
    Dolu,
    BosMetin,
    Icerir,
    IleBaslar,
    /// Tarih kolonu bugünden itibaren N gün/hafta/ay/yıl içinde (geçmiş tarihler hariç).
    KalanSure,
}

impl Islem {
    pub const HEPSI: [Islem; 12] = [
        Islem::Esit,
        Islem::EsitDegil,
        Islem::Buyuk,
        Islem::BuyukEsit,
        Islem::Kucuk,
        Islem::KucukEsit,
        Islem::Bos,
        Islem::Dolu,
        Islem::BosMetin,
        Islem::Icerir,
        Islem::IleBaslar,
        Islem::KalanSure,
    ];

    pub fn etiket(self) -> &'static str {
        match self {
            Islem::Esit => "eşittir (=)",
            Islem::EsitDegil => "eşit değildir (<>)",
            Islem::Buyuk => "büyüktür (>)",
            Islem::BuyukEsit => "büyük eşittir (>=)",
            Islem::Kucuk => "küçüktür (<)",
            Islem::KucukEsit => "küçük eşittir (<=)",
            Islem::Bos => "boş (NULL)",
            Islem::Dolu => "dolu (NULL değil)",
            Islem::BosMetin => "boş metin ('')",
            Islem::Icerir => "içerir",
            Islem::IleBaslar => "ile başlar",
            Islem::KalanSure => "kalan süre (tarih)",
        }
    }

    /// Değer kutusu gerekli mi?
    pub fn deger_ister(self) -> bool {
        !matches!(self, Islem::Bos | Islem::Dolu | Islem::BosMetin)
    }
}

/// Kalan süre koşulunun birimi.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SureBirimi {
    #[default]
    Gun,
    Hafta,
    Ay,
    Yil,
}

impl SureBirimi {
    pub const HEPSI: [SureBirimi; 4] = [SureBirimi::Gun, SureBirimi::Hafta, SureBirimi::Ay, SureBirimi::Yil];

    pub fn etiket(self) -> &'static str {
        match self {
            SureBirimi::Gun => "gün",
            SureBirimi::Hafta => "hafta",
            SureBirimi::Ay => "ay",
            SureBirimi::Yil => "yıl",
        }
    }

    /// PostgreSQL interval birimi (sabit metin; kullanıcı girdisi değil).
    pub fn sql(self) -> &'static str {
        match self {
            SureBirimi::Gun => "days",
            SureBirimi::Hafta => "weeks",
            SureBirimi::Ay => "months",
            SureBirimi::Yil => "years",
        }
    }
}

impl std::fmt::Display for SureBirimi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.etiket())
    }
}

/// Kalan süre koşulunda girilebilecek en büyük sayı.
pub const SURE_AZAMI: u32 = 36_500;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kosul {
    pub kolon: String,
    pub islem: Islem,
    /// Kalan süre koşulunda sayı (ör. "30").
    #[serde(default)]
    pub deger: String,
    /// Yalnızca kalan süre koşulunda: deger'in birimi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birim: Option<SureBirimi>,
}


impl std::fmt::Display for Islem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.etiket())
    }
}

impl Kosul {
    /// Kalan süre koşulunun sayısı (1..SURE_AZAMI); geçersizse None.
    pub fn sure(&self) -> Option<u32> {
        self.deger.trim().parse::<u32>().ok().filter(|n| (1..=SURE_AZAMI).contains(n))
    }

    pub fn aciklama(&self) -> String {
        if self.islem == Islem::KalanSure {
            let birim = self.birim.unwrap_or_default();
            return format!("{} bugünden itibaren {} {} içinde", self.kolon, self.deger.trim(), birim.etiket());
        }
        if self.islem.deger_ister() {
            format!("{} {} '{}'", self.kolon, self.islem.etiket(), self.deger)
        } else {
            format!("{} {}", self.kolon, self.islem.etiket())
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KaynakTuru {
    /// Bir tablo veya view seçilir.
    #[default]
    Tablo,
    /// Kullanıcının yazdığı SELECT sorgusu (join'li sorgular için).
    Sorgu,
}

/// Mailde gösterilecek bir kolon ve başlığı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailKolonu {
    pub kolon: String,
    /// Boşsa kolon adı kullanılır.
    #[serde(default)]
    pub baslik: String,
}

impl MailKolonu {
    pub fn gorunen_baslik(&self) -> &str {
        if self.baslik.trim().is_empty() { &self.kolon } else { self.baslik.trim() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Kural {
    /// Değişmeyen kimlik; gönderim kayıtları buna bağlıdır.
    pub id: String,
    pub ad: String,
    pub aktif: bool,
    pub kaynak: KaynakTuru,
    pub sema: String,
    pub tablo: String,
    /// KaynakTuru::Sorgu için SELECT sorgusu.
    pub sorgu: String,
    #[serde(rename = "kosul")]
    pub kosullar: Vec<Kosul>,
    /// Anlık gönderim: koşula yeni bir kayıt girince o an koşula uyan tüm kayıtlar hemen gönderilir.
    pub anlik_gonder: bool,
    /// Her kaydı tekil tanımlayan kolon; anlık gönderimde yeni kaydı tanımak için gerekir.
    pub anahtar_kolon: String,
    /// Zamanlanmış gönderim: seçilen günlerde ve saatte.
    pub zamanli_gonder: bool,
    /// Gönderim günleri: 1 = Pazartesi ... 7 = Pazar.
    pub rapor_gunleri: Vec<u8>,
    /// Gönderim saati, SS:DD (ör. 08:30).
    pub rapor_saati: String,
    /// Koşula uyan kayıt yokken de mail gönderilsin mi?
    pub bos_rapor_gonder: bool,
    /// Eski sürümlerin alanları (gönderim türü, bekleme, mevcut kayıtlara
    /// gönder). Okunur, yazılmaz: artık her mail o an koşula uyan kayıtların
    /// tamamını gönderir. `gonderim` yüklemede anlık/zamanlanmış seçimine çevrilir.
    #[serde(skip_serializing)]
    pub gonderim: String,
    #[serde(skip_serializing)]
    pub bekleme_sn: u64,
    #[serde(skip_serializing)]
    pub mevcutlara_gonder: bool,
    /// Liste maillerinde gövdede gösterilen kayıt sayısı. Daha fazla kayıt
    /// varsa tamamı Excel ve PDF eki olarak gönderilir.
    pub onizleme_sayisi: u32,
    /// Eski ayar biçimi: kayıt başına mail için alıcı kolonu. Okunur, kullanılmaz, yazılmaz.
    #[serde(skip_serializing)]
    pub alici_kolon: String,
    /// Sabit alıcılar (Kime), virgülle ayrılmış.
    pub sabit_alicilar: String,
    /// Bilgi (CC) alıcıları, virgülle ayrılmış.
    pub bilgi_alicilar: String,
    pub konu: String,
    pub govde: String,
    /// Mailde gösterilecek kolonlar. Liste maillerinde boşsa tüm kolonlar gösterilir.
    #[serde(rename = "mail_kolonu")]
    pub mail_kolonlari: Vec<MailKolonu>,
    /// Eski ayar biçimi: kayıt başına maildeki düğme. Okunur, kullanılmaz, yazılmaz.
    #[serde(skip_serializing)]
    pub buton_yazisi: String,
    #[serde(skip_serializing)]
    pub buton_linki: String,
    /// Eski ayar biçimi uyumluluğu: "Etiket: {{kolon}}" satırları. Okunurken
    /// mail_kolonlari'na çevrilir, hiçbir zaman yazılmaz.
    #[serde(skip_serializing)]
    pub bilgi_kutusu: String,
}

impl Default for Kural {
    fn default() -> Self {
        Self {
            id: yeni_kimlik(),
            ad: "Yeni mail".into(),
            aktif: false,
            kaynak: KaynakTuru::Tablo,
            sema: "public".into(),
            tablo: String::new(),
            sorgu: String::new(),
            kosullar: Vec::new(),
            anlik_gonder: true,
            anahtar_kolon: String::new(),
            zamanli_gonder: false,
            rapor_gunleri: vec![1, 2, 3, 4, 5],
            rapor_saati: "08:00".into(),
            bos_rapor_gonder: false,
            gonderim: String::new(),
            bekleme_sn: 0,
            mevcutlara_gonder: false,
            onizleme_sayisi: 20,
            alici_kolon: String::new(),
            sabit_alicilar: String::new(),
            bilgi_alicilar: String::new(),
            konu: String::new(),
            govde: String::new(),
            mail_kolonlari: Vec::new(),
            buton_yazisi: String::new(),
            buton_linki: String::new(),
            bilgi_kutusu: String::new(),
        }
    }
}

impl Kural {
    /// Loglarda gösterilen kısa seçim özeti: kaynak ve koşullar.
    pub fn secim_ozeti(&self) -> String {
        let kaynak = match self.kaynak {
            KaynakTuru::Tablo => format!("Kaynak: {}.{}", self.sema, self.tablo),
            KaynakTuru::Sorgu => "Kaynak: SQL sorgusu".to_string(),
        };
        if self.kosullar.is_empty() {
            return format!("{kaynak}; koşul yok.");
        }
        let kosullar: Vec<String> = self.kosullar.iter().map(Kosul::aciklama).collect();
        format!("{kaynak}; koşullar: {}.", kosullar.join(" VE "))
    }

    /// Eski biçimdeki bilgi kutusunu yeni yapıya çevirir: "Etiket: {{kolon}}"
    /// satırları mail kolonu olur; başka biçimdeki satırlar gövdenin sonuna eklenir.
    fn eski_bilgi_kutusunu_cevir(&mut self) {
        let eski = std::mem::take(&mut self.bilgi_kutusu);
        let mut artan = Vec::new();
        for satir in eski.lines().map(str::trim).filter(|s| !s.is_empty()) {
            let (etiket, deger) = satir.split_once(':').map(|(e, d)| (e.trim(), d.trim())).unwrap_or(("", satir));
            let tek_kolon = deger
                .strip_prefix("{{")
                .and_then(|x| x.strip_suffix("}}"))
                .map(str::trim)
                .filter(|x| !x.is_empty() && !x.contains("{{") && !x.contains("}}"));
            match tek_kolon {
                Some(kolon) if self.mail_kolonlari.iter().all(|m| m.kolon != kolon) => {
                    self.mail_kolonlari.push(MailKolonu { kolon: kolon.to_string(), baslik: etiket.to_string() })
                }
                Some(_) => {}
                None => artan.push(satir.to_string()),
            }
        }
        if !artan.is_empty() {
            if !self.govde.trim().is_empty() {
                self.govde.push_str("\n\n");
            }
            self.govde.push_str(&artan.join("\n"));
        }
    }
}

/// "08:30" -> (8, 30)
pub fn saat_coz(s: &str) -> Option<(u8, u8)> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.trim().parse::<u8>().ok()?, m.trim().parse::<u8>().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// Tanım imzasının sürüm öneki. Bu önekle başlamayan kayıtlı imza eski
/// sürümden kalmadır: güncellemede mail gönderilmeden yenisiyle değiştirilir.
pub const IMZA_ONEKI: &str = "v3\u{1e}";

const GUN_ADLARI: [&str; 7] = ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"];

impl Kural {
    /// Değişince mailin hemen gönderildiği kısım: veri kaynağı, koşullar,
    /// gönderim ayarları (anlık, anahtar kolon, zamanlama) ve alıcılar. Konu, mesaj ve maildeki kolonlar dahil değil.
    /// Kalan süre koşulunda hesaplanan tarih değil sayı ve birim imzalanır.
    pub fn tanim_imzasi(&self) -> String {
        let kosullar: Vec<String> = self
            .kosullar
            .iter()
            .map(|k| {
                let birim = if k.islem == Islem::KalanSure { format!("{:?}", k.birim.unwrap_or_default()) } else { String::new() };
                format!("{}\u{1f}{:?}\u{1f}{}\u{1f}{birim}", k.kolon, k.islem, k.deger)
            })
            .collect();
        let kaynak = match self.kaynak {
            KaynakTuru::Tablo => format!("tablo\u{1f}{}\u{1f}{}", self.sema, self.tablo),
            KaynakTuru::Sorgu => format!("sorgu\u{1f}{}", self.sorgu.split_whitespace().collect::<Vec<_>>().join(" ")),
        };
        let anlik = if self.anlik_gonder { format!("anlik\u{1f}{}", self.anahtar_kolon) } else { String::new() };
        let zaman = if self.zamanli_gonder { format!("{:?}\u{1f}{}", self.rapor_gunleri, self.rapor_saati.trim()) } else { String::new() };
        let zaman = format!("{anlik}\u{1f}{zaman}\u{1f}{}", self.bos_rapor_gonder);
        let adres = |m: &str| adresleri_bol(m).iter().map(|a| a.to_lowercase()).collect::<Vec<_>>().join(",");
        let alicilar = format!("{}\u{1f}{}", adres(&self.sabit_alicilar), adres(&self.bilgi_alicilar));
        format!("{IMZA_ONEKI}{kaynak}\u{1e}{}\u{1e}{zaman}\u{1e}{alicilar}", kosullar.join("\u{1d}"))
    }

    /// "anlık (koşula yeni kayıt girince) + her gün 08:30" gibi gönderim özeti.
    pub fn gonderim_ozeti(&self) -> String {
        let mut v = Vec::new();
        if self.anlik_gonder {
            v.push("anlık (koşula yeni kayıt girince)".to_string());
        }
        if self.zamanli_gonder {
            v.push(self.zamanlama_ozeti());
        }
        if v.is_empty() {
            return "yalnızca tanım değişince".into();
        }
        v.join(" + ")
    }

    /// "her gün 08:30", "Pzt, Sal, Çar 08:30"; zamanlanmış gönderim kapalıysa "kapalı".
    pub fn zamanlama_ozeti(&self) -> String {
        if !self.zamanli_gonder || self.rapor_gunleri.is_empty() {
            return "zamanlanmış gönderim kapalı".into();
        }
        let gunler = if self.rapor_gunleri.len() == 7 {
            "her gün".to_string()
        } else if self.rapor_gunleri == [1, 2, 3, 4, 5] {
            "hafta içi her gün".to_string()
        } else {
            self.rapor_gunleri
                .iter()
                .filter_map(|g| GUN_ADLARI.get(usize::from(*g).wrapping_sub(1)))
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!("{gunler} {}", self.rapor_saati.trim())
    }
}

pub fn yeni_kimlik() -> String {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("k{n:x}")
}

pub fn dosya_yolu() -> Result<PathBuf> {
    Ok(crate::exe_dizini()?.join("config.toml"))
}

impl Yapilandirma {
    /// Dosya yoksa varsayılan döner. Şifreli alanlar çözülür.
    pub fn yukle() -> Result<Self> {
        let yol = dosya_yolu()?;
        if !yol.exists() {
            return Ok(Self::default());
        }
        let metin = std::fs::read_to_string(&yol)
            .with_context(|| format!("Ayar dosyası okunamadı: {}", yol.display()))?;
        Self::metinden(&metin).with_context(|| format!("Ayar dosyası: {}", yol.display()))
    }

    pub(crate) fn metinden(metin: &str) -> Result<Self> {
        let metin = metin.strip_prefix('\u{feff}').unwrap_or(metin);
        let mut y: Yapilandirma = toml::from_str(metin).context("Ayar dosyası hatalı")?;
        // Eski ayar biçimi uyumluluğu: kimlik_dogrulama alanı yoktu, kullanıcı adı doluysa AUTH yapılırdı.
        let ham: toml::Table = toml::from_str(metin).context("Ayar dosyası hatalı")?;
        let kd_var = ham.get("smtp").and_then(|s| s.as_table()).is_some_and(|s| s.contains_key("kimlik_dogrulama"));
        if !kd_var {
            y.smtp.kimlik_dogrulama = !y.smtp.kullanici_adi.trim().is_empty();
        }
        // Anlık/zamanlanmış seçimi yazılmamış ayarlar: eski gönderim türünden çevrilir.
        let ham_kurallar = ham.get("kural").and_then(|v| v.as_array());
        for (i, k) in y.kurallar.iter_mut().enumerate() {
            k.eski_bilgi_kutusunu_cevir();
            let t = ham_kurallar.and_then(|a| a.get(i)).and_then(|v| v.as_table());
            let var = |ad: &str| t.is_some_and(|t| t.contains_key(ad));
            let rapor = k.gonderim == "rapor";
            // Anahtar kolonu olmayan eski mail anlık olamaz (yeni kaydı tanıyamaz).
            if !var("anlik_gonder") {
                k.anlik_gonder = !rapor && !k.anahtar_kolon.trim().is_empty();
            }
            if !var("zamanli_gonder") {
                k.zamanli_gonder = if k.gonderim.is_empty() { !k.rapor_gunleri.is_empty() } else { rapor };
            }
        }
        y.veritabani.sifre = sifreleme::coz(&y.veritabani.sifre).context("Veritabanı şifresi")?;
        y.smtp.sifre = sifreleme::coz(&y.smtp.sifre).context("SMTP şifresi")?;
        Ok(y)
    }

    fn metne_cevir(&self) -> Result<String> {
        let mut kopya = self.clone();
        kopya.veritabani.sifre = sifreleme::sifrele(&self.veritabani.sifre)?;
        kopya.smtp.sifre = sifreleme::sifrele(&self.smtp.sifre)?;
        Ok(format!(
            "# MailSender ayarları. Arayüzden düzenleyin (MailSender.exe).\n\
             # Şifreler bu sunucuya özel olarak şifrelidir; dosya başka sunucuda çözülemez.\n\n{}",
            toml::to_string_pretty(&kopya).context("Ayarlar yazıya dönüştürülemedi")?
        ))
    }

    /// Şifreleri şifreleyerek kaydeder. Dosya yerinde yazılır ki servis
    /// kurulumunun verdiği dosya izinleri korunsun.
    pub fn kaydet(&self) -> Result<()> {
        let metin = self.metne_cevir()?;
        let yol = dosya_yolu()?;
        std::fs::write(&yol, metin).with_context(|| format!("Ayar dosyası yazılamadı: {}", yol.display()))
    }
}

/// Virgül veya noktalı virgülle ayrılmış adres listesini böler.
pub fn adresleri_bol(metin: &str) -> Vec<String> {
    metin
        .split([',', ';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Önceki deneme sürümlerinin yazdığı ayar dosyası okunabilmeli (güncellemede ayarlar korunur).
    #[test]
    fn eski_surum_ayari_okunur() {
        let eski = r#"
[veritabani]
sunucu = "10.0.0.5"
port = 5432
veritabani = "kurum_db"
kullanici = "okur"
sifre = ""

[smtp]
sunucu = "mail.kurum.gov.tr"
port = 25
guvenlik = "yok"
kullanici_adi = ""
sifre = ""
gonderen_adres = "bilgi@kurum.gov.tr"
gonderen_ad = ""

[kurum]
logo_dosyasi = "logo.png"
bakanlik_adi = "Örnek Bakanlığı"
mudurluk_adi = ""
kurum_adi = ""
uygulama_adi = ""

[servis]
yoklama_araligi_sn = 30
tur_basina_azami_mail = 50
azami_deneme = 10

[[kural]]
id = "k18efe0e316b299d0"
ad = "Yeni başvurular"
aktif = true
sema = "public"
tablo = "basvuru"
anahtar_kolon = "id"
kosul = [{ kolon = "durum", islem = "esit", deger = "ONAY" }]
bekleme_sn = 30
alici_kolon = "eposta"
sabit_alicilar = ""
bilgi_alicilar = ""
konu = "Başvurunuz {{id}}"
govde = "Sayın {{ad}}"
bilgi_kutusu = ""
buton_yazisi = ""
buton_linki = ""
"#;
        let y = Yapilandirma::metinden(eski).expect("eski ayar okunmalı");
        let k = &y.kurallar[0];
        assert_eq!(k.kaynak, KaynakTuru::Tablo);
        assert_eq!(k.kosullar.len(), 1);
        assert_eq!(y.smtp.azami_mail_mb, 20);
        assert!(!y.smtp.kimlik_dogrulama && y.smtp.sertifika_dogrula);
    }

    #[test]
    fn kaydet_yukle_gidis_donus() {
        let mut y = Yapilandirma::default();
        y.veritabani.sunucu = "10.0.0.5".into();
        y.veritabani.sifre = "p@ss'\"=;# x".into();
        y.smtp.sifre = "smtp şifre".into();
        y.smtp.guvenlik = Guvenlik::Starttls;
        y.kurum.uygulama_adi = "Örnek Uygulama".into();
        let mut k = Kural { ad: "Başvuru onayı".into(), aktif: true, tablo: "Başvuru Tablosu".into(), ..Kural::default() };
        k.anahtar_kolon = "id".into();
        k.kosullar.push(Kosul { kolon: "durum".into(), islem: Islem::Esit, deger: "' OR 1=1 --".into(), birim: None });
        k.kosullar.push(Kosul { kolon: "silindi".into(), islem: Islem::Bos, deger: String::new(), birim: None });
        k.kosullar.push(Kosul { kolon: "bitis".into(), islem: Islem::KalanSure, deger: "1".into(), birim: Some(SureBirimi::Ay) });
        k.govde = "Sayın {{ad}},\n\nBaşvurunuz onaylandı.\nİyi günler".into();
        k.mail_kolonlari.push(MailKolonu { kolon: "id".into(), baslik: "Başvuru No".into() });
        k.mail_kolonlari.push(MailKolonu { kolon: "tarih".into(), baslik: String::new() });
        k.kaynak = KaynakTuru::Sorgu;
        k.sorgu = "SELECT a.id, b.adi AS il\nFROM a LEFT JOIN b ON b.id = a.il_id -- yorum\nWHERE a.x = 'y;z'".into();
        y.kurallar.push(k);
        y.kurallar.push(Kural::default());

        let metin = y.metne_cevir().unwrap();
        assert!(!metin.contains("p@ss"), "şifre düz metin yazılmamalı");
        assert!(metin.contains("dpapi:"));
        let geri = Yapilandirma::metinden(&metin).unwrap();
        assert_eq!(toml::to_string(&geri).unwrap(), toml::to_string(&y).unwrap());
        assert_eq!(geri.veritabani.sifre, y.veritabani.sifre);
        assert_eq!(geri.kurallar[0].kosullar, y.kurallar[0].kosullar);
        assert_eq!(metin.matches("birim").count(), 1, "birim yalnızca kalan süre koşulunda yazılır");
        assert_eq!(geri.kurallar[0].sorgu, y.kurallar[0].sorgu);
        assert_eq!(geri.kurallar[0].mail_kolonlari, y.kurallar[0].mail_kolonlari);
        assert!(!metin.contains("bilgi_kutusu"));
        assert!(metin.contains("kimlik_dogrulama"));
        // BOM'lu dosya da okunur.
        assert!(Yapilandirma::metinden(&format!("\u{feff}{metin}")).is_ok());
    }

    /// Tek gönderim türünden önceki ayar (yeni kayıtlar / rapor türü, anahtar
    /// kolon, bekleme, mevcut kayıtlara gönder) okunur; bu alanlar yazılmaz.
    #[test]
    fn gonderim_turlu_ayar_okunur() {
        let eski = r#"
[[kural]]
id = "r1"
ad = "Yeni kayıtlar"
aktif = true
kaynak = "tablo"
sema = "public"
tablo = "yapi_ruhsat"
anahtar_kolon = "objectid"
kosul = [{ kolon = "yr_bitis_trh", islem = "kucuk", deger = "2027-06-11" }]
gonderim = "yeni_kayitlar"
bekleme_sn = 0
mevcutlara_gonder = true
rapor_gunleri = [1, 2, 3, 4, 5]
rapor_saati = "08:00"
bos_rapor_gonder = false
onizleme_sayisi = 20
sabit_alicilar = "a@b.c"

[[kural]]
id = "r2"
ad = "Rapor"
gonderim = "rapor"
rapor_gunleri = [1, 3]
rapor_saati = "09:15"
"#;
        let y = Yapilandirma::metinden(eski).expect("eski gönderim türlü ayar okunmalı");
        assert_eq!(y.kurallar.len(), 2);
        let (a, b) = (&y.kurallar[0], &y.kurallar[1]);
        assert!(a.anlik_gonder && !a.zamanli_gonder && a.anahtar_kolon == "objectid", "yeni kayıtlar türü anlık olur");
        assert!(!b.anlik_gonder && b.zamanli_gonder, "rapor türü zamanlanmış olur");
        assert_eq!(a.gonderim_ozeti(), "anlık (koşula yeni kayıt girince)");
        assert_eq!(b.gonderim_ozeti(), "Pzt, Çar 09:15");
        let metin = y.metne_cevir().unwrap();
        for alan in ["gonderim =", "bekleme_sn", "mevcutlara_gonder"] {
            assert!(!metin.contains(alan), "{alan} yazılmamalı");
        }
        let geri = Yapilandirma::metinden(&metin).unwrap();
        assert_eq!(geri.kurallar, y.kurallar.iter().cloned().map(|mut k| { k.gonderim.clear(); k.bekleme_sn = 0; k.mevcutlara_gonder = false; k }).collect::<Vec<_>>());
        // Anlık/zamanlanmış alanı olmayan tek türlü ayar: gün varsa zamanlanmış, anlık açık.
        let tek = Yapilandirma::metinden("[[kural]]\nid = \"t\"\nrapor_gunleri = [4]\nrapor_saati = \"17:21\"\n").unwrap();
        assert!(!tek.kurallar[0].anlik_gonder && tek.kurallar[0].zamanli_gonder, "anahtarsız eski mail anlık olmaz");
        let tek = Yapilandirma::metinden("[[kural]]\nid = \"t\"\nanahtar_kolon = \"id\"\nrapor_gunleri = [4]\n").unwrap();
        assert!(tek.kurallar[0].anlik_gonder && tek.kurallar[0].zamanli_gonder);
    }

    #[test]
    fn tanim_imzasi() {
        let k = Kural {
            tablo: "t".into(),
            anahtar_kolon: "id".into(),
            zamanli_gonder: true,
            sabit_alicilar: "A@b.c, x@y.z".into(),
            kosullar: vec![Kosul { kolon: "bitis".into(), islem: Islem::KalanSure, deger: "30".into(), birim: Some(SureBirimi::Gun) }],
            ..Kural::default()
        };
        let imza = k.tanim_imzasi();
        assert!(imza.starts_with(IMZA_ONEKI));
        let ayni = |f: &dyn Fn(&mut Kural)| {
            let mut x = k.clone();
            f(&mut x);
            x.tanim_imzasi() == imza
        };
        // Gönderimi tetiklemeyenler
        assert!(ayni(&|x| x.konu = "yeni konu".into()));
        assert!(ayni(&|x| x.govde = "yeni mesaj".into()));
        assert!(ayni(&|x| x.ad = "yeni ad".into()));
        assert!(ayni(&|x| x.mail_kolonlari.push(MailKolonu { kolon: "a".into(), baslik: String::new() })));
        assert!(ayni(&|x| x.sabit_alicilar = "a@b.c;  x@y.z".into()), "yalnızca yazım farkı");
        // Tetikleyenler
        assert!(!ayni(&|x| x.sabit_alicilar = "a@b.c".into()));
        assert!(!ayni(&|x| x.bilgi_alicilar = "c@d.e".into()));
        assert!(!ayni(&|x| x.tablo = "t2".into()));
        assert!(!ayni(&|x| x.kosullar[0].deger = "31".into()));
        assert!(!ayni(&|x| x.kosullar[0].birim = Some(SureBirimi::Ay)));
        assert!(!ayni(&|x| x.rapor_saati = "09:00".into()));
        assert!(!ayni(&|x| x.rapor_gunleri = vec![1]));
        assert!(!ayni(&|x| x.bos_rapor_gonder = true));
        assert!(!ayni(&|x| x.anlik_gonder = false));
        assert!(!ayni(&|x| x.zamanli_gonder = false));
        assert!(!ayni(&|x| x.anahtar_kolon = "objectid".into()));
        let mut kapali = k.clone();
        kapali.zamanli_gonder = false;
        assert!(ayni_imza(&kapali, |x| x.rapor_saati = "11:11".into()), "zamanlama kapalıyken saat imzayı değiştirmez");
        assert_eq!(k.kosullar[0].aciklama(), "bitis bugünden itibaren 30 gün içinde");
        assert_eq!(Kural { anlik_gonder: false, ..Kural::default() }.gonderim_ozeti(), "yalnızca tanım değişince");
    }

    fn ayni_imza(k: &Kural, f: impl Fn(&mut Kural)) -> bool {
        let mut x = k.clone();
        f(&mut x);
        x.tanim_imzasi() == k.tanim_imzasi()
    }

    #[test]
    fn surum_1_0_0_ayari_okunur() {
        let eski = r#"
[smtp]
sunucu = "mail.kurum.local"
port = 587
guvenlik = "starttls"
kullanici_adi = "servis"
sifre = "x"
gonderen_adres = "a@b.c"

[[kural]]
id = "r1"
ad = "Eski kural"
sema = "public"
tablo = "t"
anahtar_kolon = "id"
govde = "Merhaba"
bilgi_kutusu = """
Başvuru No: {{id}}
Tarih: {{ tarih }}
Durum: {{durum}} ({{kod}})
Serbest metin"""
"#;
        let y = Yapilandirma::metinden(eski).expect("eski biçimdeki ayar okunmalı");
        assert!(y.smtp.kimlik_dogrulama, "kullanıcı adı varsa kimlik doğrulama açık sayılmalı");
        let k = &y.kurallar[0];
        assert_eq!(
            k.mail_kolonlari,
            vec![
                MailKolonu { kolon: "id".into(), baslik: "Başvuru No".into() },
                MailKolonu { kolon: "tarih".into(), baslik: "Tarih".into() }
            ]
        );
        assert_eq!(k.govde, "Merhaba\n\nDurum: {{durum}} ({{kod}})\nSerbest metin");
        let eski_tur = Yapilandirma::metinden("[[kural]]\nid = \"a\"\ngonderim = \"her_kayit\"\nalici_kolon = \"e\"\n").unwrap();
        let metin = eski_tur.metne_cevir().unwrap();
        assert!(!metin.contains("alici_kolon") && !metin.contains("gonderim"), "eski alanlar yazılmamalı");
        let relay = Yapilandirma::metinden("[smtp]\nsunucu = \"r\"\n").unwrap();
        assert!(!relay.smtp.kimlik_dogrulama);
        let acik = Yapilandirma::metinden("[smtp]\nkimlik_dogrulama = false\nkullanici_adi = \"u\"\n").unwrap();
        assert!(!acik.smtp.kimlik_dogrulama, "açıkça yazılan değer korunmalı");
    }
}
