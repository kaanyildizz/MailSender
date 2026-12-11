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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Islem {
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
}

impl Islem {
    pub const HEPSI: [Islem; 11] = [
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
        }
    }

    /// Değer kutusu gerekli mi?
    pub fn deger_ister(self) -> bool {
        !matches!(self, Islem::Bos | Islem::Dolu | Islem::BosMetin)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kosul {
    pub kolon: String,
    pub islem: Islem,
    #[serde(default)]
    pub deger: String,
}

impl std::fmt::Display for Islem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.etiket())
    }
}

impl Kosul {
    pub fn aciklama(&self) -> String {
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GonderimTuru {
    /// Koşula yeni giren kayıtlar her kontrolde tek mailde tablo olarak gider.
    /// Eski "her kayıt için ayrı mail" (her_kayit) ayarları bu türe çevrilir.
    #[default]
    #[serde(alias = "her_kayit")]
    YeniKayitlar,
    /// Belirlenen gün ve saatte o an koşula uyan tüm kayıtların listesi gider.
    Rapor,
}

impl GonderimTuru {
    /// Kayıtları tek tek izleyip yeni gelenleri tespit eden türler.
    pub fn kayit_izler(self) -> bool {
        !matches!(self, GonderimTuru::Rapor)
    }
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
    /// Her kaydı tekil tanımlayan kolon (rapor türünde gerekmez).
    pub anahtar_kolon: String,
    #[serde(rename = "kosul")]
    pub kosullar: Vec<Kosul>,
    pub gonderim: GonderimTuru,
    /// Kayıt bu kadar saniye değişmeden koşulu sağlarsa gönderilir.
    pub bekleme_sn: u64,
    /// Mail açıldığında (veya seçim değiştiğinde) koşula o an uyan kayıtlara da
    /// gönderilsin mi? false: bu kayıtlar ATLANDI olur, yalnızca sonradan uyanlara gider.
    pub mevcutlara_gonder: bool,
    /// Rapor günleri: 1 = Pazartesi ... 7 = Pazar.
    pub rapor_gunleri: Vec<u8>,
    /// Rapor saati, SS:DD (ör. 08:30).
    pub rapor_saati: String,
    /// Koşula uyan kayıt yokken de rapor gönderilsin mi?
    pub bos_rapor_gonder: bool,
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
            anahtar_kolon: String::new(),
            kosullar: Vec::new(),
            gonderim: GonderimTuru::YeniKayitlar,
            bekleme_sn: 0,
            mevcutlara_gonder: false,
            rapor_gunleri: vec![1, 2, 3, 4, 5],
            rapor_saati: "08:00".into(),
            bos_rapor_gonder: false,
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

impl Kural {
    /// Hangi kayıtların seçildiğini belirleyen kısım. Bu değişirse kural
    /// yeniden başlatılır ve o an koşulu sağlayan kayıtlar atlanır
    /// (koşul değiştirince mevcut kayıtlara toplu mail gitmesin diye).
    pub fn secim_imzasi(&self) -> String {
        let kosullar: Vec<String> = self
            .kosullar
            .iter()
            .map(|k| format!("{}\u{1f}{:?}\u{1f}{}", k.kolon, k.islem, k.deger))
            .collect();
        let kaynak = match self.kaynak {
            KaynakTuru::Tablo => format!("tablo\u{1f}{}\u{1f}{}", self.sema, self.tablo),
            KaynakTuru::Sorgu => format!("sorgu\u{1f}{}", self.sorgu.split_whitespace().collect::<Vec<_>>().join(" ")),
        };
        let tur = match self.gonderim {
            GonderimTuru::Rapor => format!("rapor\u{1f}{:?}\u{1f}{}", self.rapor_gunleri, self.rapor_saati.trim()),
            t => format!("{t:?}\u{1f}{}", self.anahtar_kolon),
        };
        // Seçenek açılınca kural yeniden başlar ve atlanmış kayıtlar da kuyruğa girer.
        // Kapalıyken imzaya eklenmez: mevcut kuralların imzası değişmez.
        let mevcut = if self.mevcutlara_gonder && self.gonderim != GonderimTuru::Rapor { "\u{1e}mevcut" } else { "" };
        format!("{kaynak}\u{1e}{tur}\u{1e}{}{mevcut}", kosullar.join("\u{1d}"))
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
        for k in &mut y.kurallar {
            k.eski_bilgi_kutusunu_cevir();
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
        assert_eq!((k.kaynak, k.gonderim), (KaynakTuru::Tablo, GonderimTuru::YeniKayitlar));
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
        k.kosullar.push(Kosul { kolon: "durum".into(), islem: Islem::Esit, deger: "' OR 1=1 --".into() });
        k.kosullar.push(Kosul { kolon: "silindi".into(), islem: Islem::Bos, deger: String::new() });
        k.bekleme_sn = 30;
        k.govde = "Sayın {{ad}},\n\nBaşvurunuz onaylandı.\nİyi günler".into();
        k.mail_kolonlari.push(MailKolonu { kolon: "id".into(), baslik: "Başvuru No".into() });
        k.mail_kolonlari.push(MailKolonu { kolon: "tarih".into(), baslik: String::new() });
        k.gonderim = GonderimTuru::Rapor;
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
        assert_eq!(geri.kurallar[0].kosullar.len(), 2);
        assert_eq!(geri.kurallar[0].sorgu, y.kurallar[0].sorgu);
        assert_eq!(geri.kurallar[0].mail_kolonlari, y.kurallar[0].mail_kolonlari);
        assert!(!metin.contains("bilgi_kutusu"));
        assert!(metin.contains("kimlik_dogrulama"));
        // BOM'lu dosya da okunur.
        assert!(Yapilandirma::metinden(&format!("\u{feff}{metin}")).is_ok());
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
        assert_eq!(k.gonderim, GonderimTuru::YeniKayitlar);
        let eski_tur = Yapilandirma::metinden("[[kural]]\nid = \"a\"\ngonderim = \"her_kayit\"\nalici_kolon = \"e\"\n").unwrap();
        assert_eq!(eski_tur.kurallar[0].gonderim, GonderimTuru::YeniKayitlar, "eski kayıt başına mail liste mailine çevrilmeli");
        assert!(!eski_tur.metne_cevir().unwrap().contains("alici_kolon"), "eski alanlar yazılmamalı");
        let relay = Yapilandirma::metinden("[smtp]\nsunucu = \"r\"\n").unwrap();
        assert!(!relay.smtp.kimlik_dogrulama);
        let acik = Yapilandirma::metinden("[smtp]\nkimlik_dogrulama = false\nkullanici_adi = \"u\"\n").unwrap();
        assert!(!acik.smtp.kimlik_dogrulama, "açıkça yazılan değer korunmalı");
    }
}
