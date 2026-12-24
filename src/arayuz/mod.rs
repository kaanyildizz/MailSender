//! Yönetim arayüzü (yerel pencere, iced).
//!
//! Durum (`Uygulama`) ve mesajlar (`Mesaj`) burada; sayfalar kendi
//! modüllerinde. `update` saf tutulur: arka plan işleri (veritabanı, SMTP)
//! `Task` olarak döner, sonuçları mesaj olarak gelir. Bu sayede arayüz
//! mantığı pencere açmadan mesajlarla test edilebilir.

mod ayarlar;
mod bilesen;
mod ikon;
mod izleme;
mod kurallar;
mod sihirbaz;
mod tema;

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use iced::{
    Alignment::Center,
    Element, Length::Fill, Subscription, Task,
    widget::{button, center, column, container, image, mouse_area, opaque, row, stack, text},
    window,
};

use crate::{
    kayit::Kayit,
    servis,
    vt::{Kolon, TabloBilgisi},
    yapilandirma::Yapilandirma,
};
use bilesen::Oge;
use tema::{KALIN, Tur};

pub use ayarlar::AyarMesaji;
pub use izleme::{LogSatiri, ServisIslemi};
pub use kurallar::KuralMesaji;

const PENCERE_IKONU: &[u8] = include_bytes!("../../varliklar/mailsender.png");
const LOGO: &[u8] = include_bytes!("../../varliklar/logo64.png");

pub fn calistir() -> anyhow::Result<()> {
    let ikon = window::icon::from_file_data(PENCERE_IKONU, None).ok();
    iced::application(Uygulama::baslat, Uygulama::guncelle, Uygulama::gorunum)
        .title(|u: &Uygulama| if u.degisti() { "MailSender • kaydedilmemiş değişiklikler".to_string() } else { "MailSender".to_string() })
        .theme(|_: &Uygulama| tema::tema())
        .subscription(Uygulama::abonelik)
        .default_font(tema::YAZI)
        .window(window::Settings {
            size: iced::Size::new(1320.0, 860.0),
            min_size: Some(iced::Size::new(1080.0, 680.0)),
            icon: ikon,
            exit_on_close_request: false,
            ..window::Settings::default()
        })
        .centered()
        .run()
        .map_err(|e| anyhow::anyhow!("Arayüz açılamadı: {e}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sayfa {
    Kurallar,
    Veritabani,
    Eposta,
    Kurum,
    Servis,
    Gecmis,
}

impl Sayfa {
    const HEPSI: [Sayfa; 6] = [Sayfa::Kurallar, Sayfa::Veritabani, Sayfa::Eposta, Sayfa::Kurum, Sayfa::Servis, Sayfa::Gecmis];

    fn ad(self) -> &'static str {
        match self {
            Sayfa::Kurallar => "Mailler",
            Sayfa::Veritabani => "Veritabanı",
            Sayfa::Eposta => "E-posta",
            Sayfa::Kurum => "Kurum",
            Sayfa::Servis => "Servis",
            Sayfa::Gecmis => "Loglar",
        }
    }

    fn aciklama(self) -> &'static str {
        match self {
            Sayfa::Kurallar => "Mail içeriklerini oluşturun: hangi kayıtlar için, kime ve hangi içerikle mail gideceğini belirleyin.",
            Sayfa::Veritabani => "Kayıtların okunacağı PostgreSQL veritabanı.",
            Sayfa::Eposta => "Maillerin gönderileceği SMTP sunucusu.",
            Sayfa::Kurum => "Maillerin üst ve alt bilgisinde görünen kurum bilgileri.",
            Sayfa::Servis => "Arka planda çalışan Windows servisi.",
            Sayfa::Gecmis => "Her mailin anlık durumu ve servisin son logları. Ayrıntılı kayıt logs klasöründeki günlük dosyalardadır.",
        }
    }

    fn ikon(self) -> &'static [u8] {
        match self {
            Sayfa::Kurallar => ikon::KURALLAR,
            Sayfa::Veritabani => ikon::VERITABANI,
            Sayfa::Eposta => ikon::EPOSTA,
            Sayfa::Kurum => ikon::KURUM,
            Sayfa::Servis => ikon::SERVIS,
            Sayfa::Gecmis => ikon::GECMIS,
        }
    }
}

/// Arka planda yüklenen bir bilgi.
#[derive(Debug, Clone)]
pub enum Yukleme<T> {
    Yukleniyor,
    Hata(String),
    Hazir(T),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabloSecenegi {
    pub sema: String,
    pub ad: String,
}

impl std::fmt::Display for TabloSecenegi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.sema == "public" { write!(f, "{}", self.ad) } else { write!(f, "{}.{}", self.sema, self.ad) }
    }
}

struct Bildirim {
    tur: Tur,
    metin: String,
    zaman: Instant,
}

/// Onay penceresi.
struct Onay {
    baslik: String,
    metin: String,
    /// (yazı, mesaj, tehlikeli mi)
    eylemler: Vec<(String, Mesaj, bool)>,
}

pub struct Uygulama {
    /// Düzenlenen ayarlar.
    yap: Yapilandirma,
    /// Diskteki (son kaydedilen) ayarlar.
    kayitli: Yapilandirma,
    /// Ayar dosyası okunamadıysa nedeni (arayüz yine açılır).
    yukleme_hatasi: Option<String>,
    sayfa: Sayfa,
    kural: kurallar::Durum,
    /// Veritabanı ayarının imzası -> tablo listesi.
    tablolar: Option<(String, Yukleme<Vec<TabloSecenegi>>)>,
    /// Aranabilir tablo seçicinin durumu (tablo listesiyle birlikte yenilenir).
    tablo_kutusu: iced::widget::combo_box::State<TabloSecenegi>,
    /// Kaynak imzası -> kolonlar ve önerilen anahtar.
    kaynaklar: HashMap<String, Yukleme<(Vec<Kolon>, Option<String>)>>,
    /// Kural kimliği -> son başarıyla okunan kolonlar (sorgu değişse de seçiciler boş kalmasın).
    son_kolonlar: HashMap<String, Vec<Kolon>>,
    /// Servisin kurallar için yazdığı son hata: kural -> (hata, zaman).
    kural_durumlari: HashMap<String, (String, i64)>,
    /// Servisin her mail için son kontrolü: (zaman, koşula uyan kayıt).
    kural_izleme: HashMap<String, (i64, i64)>,
    servis: Option<Result<Option<windows_service::service::ServiceState>, String>>,
    bildirim: Option<Bildirim>,
    onay: Option<Onay>,
    tik: u64,
    /// Veritabanı testi: (kullanıcı, süper kullanıcı mı, tablo sayısı).
    vt_testi: Option<Yukleme<(String, bool, usize)>>,
    /// Veritabanı testi başarısızsa kullanıcıya ne yapması gerektiği.
    vt_ipucu: Option<&'static str>,
    /// SMTP testi: gönderilen adres.
    smtp_testi: Option<Yukleme<String>>,
    smtp_ipucu: Option<&'static str>,
    /// Kurum sayfasındaki logo önizlemesi: (dosya adı, resim).
    logo_onizleme: Option<(String, Option<image::Handle>)>,
    /// Süren servis işlemi (düğmeler bu sırada kapalı).
    servis_islemde: Option<ServisIslemi>,
    /// Loglar sayfası: servis log dosyasının son satırları (en yenisi önce).
    son_loglar: Vec<LogSatiri>,
    /// Kural -> (gönderilemeyen kayıt sayısı, son hata).
    gonderilemeyen: HashMap<String, (i64, String)>,
    /// Kurulum sihirbazı açıksa durumu.
    sihirbaz: Option<sihirbaz::Durum>,
    /// Kurulu servis başka klasördeki bir exe'yi çalıştırıyorsa onun yolu.
    servis_baska_exe: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Mesaj {
    Sayfa(Sayfa),
    Kaydet,
    Tik,
    BildirimKapat,
    OnayKapat,
    KapatmaIstegi,
    Cik,
    KaydetVeCik,
    Kural(KuralMesaji),
    TablolarGeldi(String, Result<Vec<TabloSecenegi>, String>),
    KaynakGeldi(String, String, Result<(Vec<Kolon>, Option<String>), String>),
    Ayar(AyarMesaji),
    VtTest,
    /// Hata: (metin, ne yapmalı)
    VtTestGeldi(Result<(String, bool, usize), (String, Option<&'static str>)>),
    SmtpTest,
    SmtpTestGeldi(Result<String, String>),
    LogoSec,
    LogoGeldi(Option<Result<String, String>>),
    LogoKaldir,
    Servis(ServisIslemi),
    ServisKaldirOnaylandi,
    ServisIslemiBitti(ServisIslemi, Result<(), String>),
    KlasoruAc,
    LogKlasoruAc,
    LogDosyasiAc,
    TekrarGonder(String),
    TekrarGeldi(Result<usize, String>),
    Sihirbaz(sihirbaz::SihirbazMesaji),
    SihirbazAc,
}

impl Uygulama {
    fn baslat() -> (Self, Task<Mesaj>) {
        let (yap, yukleme_hatasi) = match Yapilandirma::yukle() {
            Ok(y) => (y, None),
            Err(e) => (Yapilandirma::default(), Some(format!("{e:#}"))),
        };
        // İlk açılış (ayar dosyası yok): kurulum sihirbazı. Dosya okunamadıysa
        // açılmaz; kurulu bir sistemin ayarlarının üzerine yazılmasın.
        let ilk_kurulum = yukleme_hatasi.is_none()
            && crate::yapilandirma::dosya_yolu().is_ok_and(|y| matches!(y.try_exists(), Ok(false)));
        let mut u = Self::yeni(yap, yukleme_hatasi);
        u.durumlari_yenile();
        if ilk_kurulum {
            u.sihirbaz = Some(sihirbaz::Durum::ilk());
        }
        let gorev = if u.yap.kurallar.is_empty() { u.tablolari_yukle() } else { u.kural_sec(0) };
        (u, gorev)
    }

    fn yeni(yap: Yapilandirma, yukleme_hatasi: Option<String>) -> Self {
        Self {
            kayitli: yap.clone(),
            yap,
            yukleme_hatasi,
            sayfa: Sayfa::Kurallar,
            kural: kurallar::Durum::default(),
            tablolar: None,
            tablo_kutusu: iced::widget::combo_box::State::new(vec![]),
            kaynaklar: HashMap::new(),
            son_kolonlar: HashMap::new(),
            kural_durumlari: HashMap::new(),
            kural_izleme: HashMap::new(),
            servis: None,
            bildirim: None,
            onay: None,
            tik: 0,
            vt_testi: None,
            vt_ipucu: None,
            smtp_testi: None,
            smtp_ipucu: None,
            logo_onizleme: None,
            servis_islemde: None,
            son_loglar: Vec::new(),
            gonderilemeyen: HashMap::new(),
            sihirbaz: None,
            servis_baska_exe: None,
        }
    }

    pub fn degisti(&self) -> bool {
        self.yap != self.kayitli
    }

    fn bildir(&mut self, tur: Tur, metin: impl Into<String>) {
        self.bildirim = Some(Bildirim { tur, metin: metin.into(), zaman: Instant::now() });
    }

    /// Servis durumu ve kuralların son hataları.
    fn durumlari_yenile(&mut self) {
        self.servis = Some(servis::durum().map_err(|e| format!("{e:#}")));
        // Servis başka bir klasörden kurulmuşsa bu penceredeki ayarlar onu etkilemez.
        self.servis_baska_exe = servis::kurulu_exe().ok().flatten().and_then(|kurulu| {
            let bu = std::env::current_exe().ok()?;
            let ayni = kurulu.to_string_lossy().to_lowercase() == bu.to_string_lossy().to_lowercase();
            (!ayni).then(|| kurulu.display().to_string())
        });
        if let Ok(Some(k)) = Kayit::varsa_ac() {
            if let Ok(d) = k.kural_durumlari() {
                self.kural_durumlari = d;
            }
            if let Ok(d) = k.kural_izlemeleri() {
                self.kural_izleme = d;
            }
        }
    }

    /// Kaydetmeyi engelleyen durum (yoksa None): aktif bir mailde, kayıtlı
    /// halinde olmayan bir eksik. Servis böyle bir maili hazırlayamaz. Eski
    /// ayardan gelen (kayıtlı halinde de bulunan) eksikler engellemez; yoksa
    /// kullanıcı başka bir ayarı kaydetmek için o maili değiştirmek zorunda kalırdı.
    fn kayit_engeli(&self) -> Option<String> {
        for k in self.yap.kurallar.iter().filter(|k| k.aktif) {
            let eski = self.kayitli.kurallar.iter().find(|x| x.id == k.id && x.aktif).map(|x| self.tum_sorunlar(x)).unwrap_or_default();
            let yeni: Vec<String> = self.tum_sorunlar(k).into_iter().filter(|s| !eski.contains(s)).collect();
            if !yeni.is_empty() {
                return Some(format!("Kaydedilmedi. \"{}\" maili aktif ama eksiği var: {}. Eksiği tamamlayın veya maili pasif yapın.", k.ad, yeni.join(" · ")));
            }
        }
        None
    }

    fn kaydet(&mut self) -> bool {
        if let Some(e) = self.kayit_engeli() {
            self.onay = None;
            self.bildir(Tur::Uyari, e);
            return false;
        }
        let tamam = self.kaydet_sessiz();
        if tamam {
            self.bildir(Tur::Basari, "Kaydedildi. Servis değişiklikleri birkaç saniye içinde uygular.");
        }
        tamam
    }

    /// Kaydeder; yalnızca hata olursa bildirir.
    fn kaydet_sessiz(&mut self) -> bool {
        match self.yap.kaydet() {
            Ok(()) => {
                self.kayitli = self.yap.clone();
                true
            }
            Err(e) => {
                self.bildir(Tur::Hata, format!("Kaydedilemedi: {e:#}"));
                false
            }
        }
    }

    /// Veritabanı ayarının imzası: değişince tablo ve kolon bilgileri yeniden okunur.
    fn vt_imzasi(&self) -> String {
        let v = &self.yap.veritabani;
        format!("{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}", v.sunucu, v.port, v.veritabani, v.kullanici, v.sifre)
    }

    fn vt_ayarli(&self) -> bool {
        let v = &self.yap.veritabani;
        !v.sunucu.trim().is_empty() && !v.veritabani.trim().is_empty() && !v.kullanici.trim().is_empty()
    }

    /// Tablo listesi bu veritabanı ayarı için yoksa yükler.
    fn tablolari_yukle(&mut self) -> Task<Mesaj> {
        let imza = self.vt_imzasi();
        if !self.vt_ayarli() || self.tablolar.as_ref().is_some_and(|(i, d)| *i == imza && !matches!(d, Yukleme::Hata(_))) {
            return Task::none();
        }
        self.tablolar = Some((imza.clone(), Yukleme::Yukleniyor));
        let yap = self.yap.clone();
        Task::perform(
            async move {
                crate::motor::tablo_listesi(&yap)
                    .await
                    .map(|v| v.into_iter().map(|TabloBilgisi { sema, ad }| TabloSecenegi { sema, ad }).collect())
                    .map_err(|e| format!("{e:#}"))
            },
            move |r| Mesaj::TablolarGeldi(imza.clone(), r),
        )
    }

    fn tablolari_ayarla(&mut self, imza: String, v: Vec<TabloSecenegi>) {
        self.tablo_kutusu = iced::widget::combo_box::State::new(v.clone());
        self.tablolar = Some((imza, Yukleme::Hazir(v)));
    }

    fn kural_sec(&mut self, i: usize) -> Task<Mesaj> {
        self.kural.sec(&self.yap, i);
        Task::batch([self.tablolari_yukle(), self.kaynagi_yukle(false), self.sayimi_planla()])
    }

    fn guncelle(&mut self, mesaj: Mesaj) -> Task<Mesaj> {
        match mesaj {
            Mesaj::Sayfa(s) => {
                self.sayfa = s;
                match s {
                    Sayfa::Kurallar => return self.tablolari_yukle(),
                    Sayfa::Kurum => self.logo_onizlemesini_yenile(),
                    Sayfa::Servis => self.durumlari_yenile(),
                    Sayfa::Gecmis => self.loglari_yenile(),
                    _ => {}
                }
            }
            Mesaj::Kaydet => {
                // Yeni mail adımlarındayken üstteki Kaydet, son adımdaki düğmeyle aynı
                // denetimden geçer (eksik bir mail aktif kaydedilmez) ve adımları kapatır.
                if self.kural.yeni.is_some() {
                    return self.guncelle(Mesaj::Kural(KuralMesaji::YeniBitir));
                }
                self.kaydet();
            }
            Mesaj::Tik => {
                self.tik += 1;
                if self.bildirim.as_ref().is_some_and(|b| b.zaman.elapsed() > Duration::from_secs(5)) {
                    self.bildirim = None;
                }
                if self.tik.is_multiple_of(5) && self.servis_islemde.is_none() {
                    self.durumlari_yenile();
                }
                if self.tik.is_multiple_of(3) && self.sayfa == Sayfa::Gecmis {
                    self.loglari_yenile();
                }
            }
            Mesaj::BildirimKapat => self.bildirim = None,
            Mesaj::OnayKapat => self.onay = None,
            Mesaj::KapatmaIstegi => {
                if !self.degisti() {
                    return iced::exit();
                }
                self.onay = Some(Onay {
                    baslik: "Kaydedilmemiş değişiklikler var".into(),
                    metin: "Çıkmadan önce değişiklikleri kaydetmek ister misiniz?".into(),
                    eylemler: vec![
                        ("Kaydetmeden çık".into(), Mesaj::Cik, true),
                        ("Kaydet ve çık".into(), Mesaj::KaydetVeCik, false),
                    ],
                });
            }
            Mesaj::Cik => return iced::exit(),
            Mesaj::KaydetVeCik => {
                self.onay = None;
                if self.kaydet() {
                    return iced::exit();
                }
            }
            Mesaj::TablolarGeldi(imza, r) => {
                if self.tablolar.as_ref().is_some_and(|(i, _)| *i == imza) {
                    match r {
                        Ok(v) => self.tablolari_ayarla(imza, v),
                        Err(e) => self.tablolar = Some((imza, Yukleme::Hata(e))),
                    }
                }
            }
            Mesaj::KaynakGeldi(imza, kural_id, r) => {
                let d = match r {
                    Ok((kolonlar, pk)) => {
                        self.son_kolonlar.insert(kural_id.clone(), kolonlar.clone());
                        // Tablo seçilince anahtar boşsa birincil anahtar önerilir. Yalnızca
                        // anlık gönderim açıkken: aksi halde mail açılır açılmaz ayar
                        // değişir ve yersiz "Kaydedilmemiş değişiklikler" uyarısı çıkar.
                        if let Some(k) = self.yap.kurallar.iter_mut().find(|k| k.id == kural_id)
                            && k.anlik_gonder
                            && k.anahtar_kolon.is_empty()
                            && let Some(p) = &pk
                        {
                            k.anahtar_kolon = p.clone();
                        }
                        Yukleme::Hazir((kolonlar, pk))
                    }
                    Err(e) => Yukleme::Hata(e),
                };
                self.kaynaklar.insert(imza, d);
                // Seçili mailin kolonları geldiyse kayıt sayısı kendiliğinden hesaplanır.
                if self.kural.secili.and_then(|i| self.yap.kurallar.get(i)).is_some_and(|k| k.id == kural_id) {
                    return self.sayimi_planla();
                }
            }
            Mesaj::Kural(m) => return self.kural_guncelle(m),
            Mesaj::Ayar(m) => return self.ayar_guncelle(m),
            Mesaj::VtTest => return self.vt_test_et(),
            Mesaj::VtTestGeldi(r) => {
                self.vt_ipucu = r.as_ref().err().and_then(|(_, i)| *i);
                self.vt_testi = Some(match r {
                    Ok(v) => Yukleme::Hazir(v),
                    Err((e, _)) => Yukleme::Hata(e),
                });
            }
            Mesaj::SmtpTest => return self.smtp_test_et(),
            Mesaj::SmtpTestGeldi(r) => {
                self.smtp_ipucu = r.as_ref().err().and_then(|e| izleme::ne_yapmali(e));
                self.smtp_testi = Some(match r {
                    Ok(a) => Yukleme::Hazir(a),
                    Err(e) => Yukleme::Hata(e),
                });
            }
            Mesaj::LogoSec => return self.logo_sec(),
            Mesaj::LogoGeldi(None) => {}
            Mesaj::LogoGeldi(Some(Ok(ad))) => {
                // Aynı adla değiştirilen logo kaydetmeden de geçerlidir (servis her gönderimde dosyayı okur).
                let ayni = self.kayitli.kurum.logo_dosyasi.trim() == ad;
                self.yap.kurum.logo_dosyasi = ad;
                self.logo_onizlemesini_yenile();
                self.bildir(
                    Tur::Basari,
                    if self.sihirbaz.is_some() {
                        "Logo kopyalandı."
                    } else if ayni && self.yap.kurum == self.kayitli.kurum {
                        "Logo değiştirildi. Sonraki maillerde yeni logo kullanılır."
                    } else {
                        "Logo kopyalandı. Kullanılması için ayarları kaydedin."
                    },
                );
            }
            Mesaj::LogoGeldi(Some(Err(e))) => self.bildir(Tur::Hata, e),
            Mesaj::LogoKaldir => self.yap.kurum.logo_dosyasi.clear(),
            Mesaj::Servis(i) => return self.servis_islemi(i, false),
            Mesaj::ServisKaldirOnaylandi => return self.servis_islemi(ServisIslemi::Kaldir, true),
            Mesaj::ServisIslemiBitti(i, r) => self.servis_islemi_bitti(i, r),
            Mesaj::LogKlasoruAc => {
                if let Ok(d) = crate::exe_dizini()
                    && let Err(e) = std::process::Command::new("explorer.exe").arg(d.join("logs")).spawn()
                {
                    self.bildir(Tur::Hata, format!("Log klasörü açılamadı: {e}"));
                }
                return Task::none();
            }
            Mesaj::KlasoruAc => {
                if let Ok(d) = crate::exe_dizini()
                    && let Err(e) = std::process::Command::new("explorer.exe").arg(d).spawn()
                {
                    self.bildir(Tur::Hata, format!("Klasör açılamadı: {e}"));
                }
            }
            Mesaj::LogDosyasiAc => {
                match izleme::log_dosyalari().first() {
                    Some(f) => {
                        if let Err(e) = std::process::Command::new("notepad.exe").arg(f).spawn() {
                            self.bildir(Tur::Hata, format!("Log dosyası açılamadı: {e}"));
                        }
                    }
                    None => self.bildir(Tur::Uyari, "Henüz log dosyası yok."),
                }
            }
            Mesaj::TekrarGonder(kural_id) => return self.tekrar_gonder(kural_id),
            Mesaj::Sihirbaz(m) => return self.sihirbaz_guncelle(m),
            Mesaj::SihirbazAc => {
                self.sihirbaz = Some(sihirbaz::Durum::yeniden());
                self.sihirbaz_git(sihirbaz::Adim::Hosgeldin);
            }
            Mesaj::TekrarGeldi(r) => {
                match r {
                    Ok(n) if n > 0 => self.bildir(Tur::Basari, format!("{n} gönderim tekrar kuyruğa alındı; servis bir sonraki kontrolde koşula uyan tüm kayıtlarla gönderir.")),
                    Ok(_) => self.bildir(Tur::Uyari, "Gönderilemeyen kayıt kalmadı."),
                    Err(e) => self.bildir(Tur::Hata, format!("Kuyruğa alınamadı: {e}")),
                }
                self.loglari_yenile();
            }
        }
        Task::none()
    }

    fn abonelik(&self) -> Subscription<Mesaj> {
        Subscription::batch([
            iced::time::every(Duration::from_secs(1)).map(|_| Mesaj::Tik),
            window::close_requests().map(|_| Mesaj::KapatmaIstegi),
        ])
    }

    fn gorunum(&self) -> Element<'_, Mesaj> {
        let govde: Oge<'_, Mesaj> = match self.sihirbaz {
            Some(d) => self.sihirbaz_gorunumu(d),
            None => self.ana_gorunum(),
        };

        let mut katmanlar = stack![govde];
        if let Some(b) = &self.bildirim {
            katmanlar = katmanlar.push(
                container(
                    mouse_area(
                        container(
                            row![
                                bilesen::nokta(b.tur.nokta()),
                                text(&b.metin).size(13).width(iced::Length::Shrink).color(iced::Color::WHITE),
                            ]
                            .spacing(10)
                            .align_y(Center),
                        )
                        .padding([12, 16])
                        .max_width(520)
                        .style(tema::bildirim(b.tur)),
                    )
                    .on_press(Mesaj::BildirimKapat),
                )
                .width(Fill)
                .height(Fill)
                .align_right(Fill)
                .align_bottom(Fill)
                .padding(24),
            );
        }
        if let Some(o) = &self.onay {
            let mut eylemler = row![bilesen::yatay_bosluk(), bilesen::ikincil_dugme("Vazgeç", None, Some(Mesaj::OnayKapat))].spacing(10);
            for (yazi, m, tehlikeli) in &o.eylemler {
                let d: Oge<'_, Mesaj> = if *tehlikeli {
                    button(text(yazi.as_str()).size(13).font(KALIN)).padding([8, 14]).style(tema::tehlike_dolu).on_press(m.clone()).into()
                } else {
                    button(text(yazi.as_str()).size(13).font(KALIN)).padding([8, 14]).style(tema::ana_dugme).on_press(m.clone()).into()
                };
                eylemler = eylemler.push(d);
            }
            let kutu = container(
                column![
                    text(&o.baslik).size(17).font(KALIN).color(tema::METIN),
                    text(&o.metin).size(14).color(tema::IKINCIL),
                    bilesen::bosluk(6.0),
                    eylemler,
                ]
                .spacing(10),
            )
            .padding(24)
            .width(460)
            .style(tema::modal);
            katmanlar = katmanlar.push(opaque(mouse_area(center(opaque(kutu)).style(tema::karartma)).on_press(Mesaj::OnayKapat)));
        }
        katmanlar.into()
    }

    fn ana_gorunum(&self) -> Oge<'_, Mesaj> {
        let icerik: Oge<'_, Mesaj> = match self.sayfa {
            Sayfa::Kurallar => self.kurallar_sayfasi(),
            Sayfa::Veritabani => self.veritabani_sayfasi(),
            Sayfa::Eposta => self.eposta_sayfasi(),
            Sayfa::Kurum => self.kurum_sayfasi(),
            Sayfa::Servis => self.servis_sayfasi(),
            Sayfa::Gecmis => self.gecmis_sayfasi(),
        };
        let mut ana = column![self.ust_serit()].height(Fill).width(Fill);
        if let Some(h) = &self.yukleme_hatasi {
            ana = ana.push(container(bilesen::serit(Tur::Hata, format!("Ayar dosyası okunamadı, boş ayarlarla açıldı. Kaydederseniz dosyanın üzerine yazılır. {h}"))).padding([12, 28]));
        }
        let ana = ana.push(icerik);
        row![self.yan_panel(), ana].height(Fill).into()
    }

    fn yan_panel(&self) -> Oge<'_, Mesaj> {
        let baslik = row![
            image(image::Handle::from_bytes(LOGO)).width(34).height(34),
            column![
                text("MailSender").size(17).font(KALIN).color(iced::Color::WHITE),
                text(format!("Sürüm {}", env!("CARGO_PKG_VERSION"))).size(11).color(tema::YAN_METIN),
            ]
            .spacing(0),
        ]
        .spacing(10)
        .align_y(Center);

        let mut menu = column![].spacing(4);
        for s in Sayfa::HEPSI {
            let secili = s == self.sayfa;
            let renk = if secili { iced::Color::WHITE } else { tema::YAN_METIN };
            menu = menu.push(
                button(
                    row![bilesen::ikon(s.ikon(), 18.0, renk), text(s.ad()).size(14).font(if secili { KALIN } else { tema::YAZI })]
                        .spacing(12)
                        .align_y(Center),
                )
                .width(Fill)
                .padding([10, 12])
                .style(tema::menu_ogesi(secili))
                .on_press(Mesaj::Sayfa(s)),
            );
        }

        let (renk, durum) = match &self.servis {
            None => (tema::YER_TUTUCU, "Servis durumu okunuyor".to_string()),
            Some(Err(_)) => (tema::YER_TUTUCU, "Servis durumu okunamadı".to_string()),
            Some(Ok(d)) => {
                let renk = match d {
                    Some(windows_service::service::ServiceState::Running) => tema::BASARI,
                    None => tema::YER_TUTUCU,
                    Some(windows_service::service::ServiceState::Stopped) => tema::HATA,
                    Some(_) => tema::UYARI,
                };
                (renk, format!("Servis: {}", servis::durum_metni(*d)))
            }
        };
        let servis_satiri = button(
            row![bilesen::nokta(renk), text(durum).size(12).color(tema::YAN_METIN)].spacing(8).align_y(Center),
        )
        .width(Fill)
        .padding([10, 12])
        .style(tema::menu_ogesi(false))
        .on_press(Mesaj::Sayfa(Sayfa::Servis));

        let sihirbaz = button(
            row![bilesen::ikon(ikon::KURULUM, 18.0, tema::YAN_METIN), text("Kurulum sihirbazı").size(14).color(tema::YAN_METIN)]
                .spacing(12)
                .align_y(Center),
        )
        .width(Fill)
        .padding([10, 12])
        .style(tema::menu_ogesi(false))
        .on_press(Mesaj::SihirbazAc);

        container(column![baslik, bilesen::bosluk(18.0), menu, iced::widget::Space::new().height(Fill), sihirbaz, servis_satiri].spacing(6))
            .padding([22, 14])
            .width(232)
            .height(Fill)
            .style(tema::yan_panel)
            .into()
    }

    fn ust_serit(&self) -> Oge<'_, Mesaj> {
        let mut sag = row![].spacing(12).align_y(Center);
        if self.degisti() {
            sag = sag.push(
                row![bilesen::nokta(tema::UYARI), text("Kaydedilmemiş değişiklikler").size(12).color(tema::IKINCIL)]
                    .spacing(6)
                    .align_y(Center),
            );
        }
        sag = sag.push(bilesen::ana_dugme("Kaydet", None, self.degisti().then_some(Mesaj::Kaydet)));
        container(
            row![
                column![
                    text(self.sayfa.ad()).size(21).font(KALIN).color(tema::METIN),
                    text(self.sayfa.aciklama()).size(13).color(tema::SOLUK),
                ]
                .spacing(2)
                .width(Fill),
                sag,
            ]
            .align_y(Center),
        )
        .padding([16, 28])
        .width(Fill)
        .style(tema::ust_serit)
        .into()
    }
}


/// Pencere açmadan sayfa görüntüsü üretir (gözle kontrol için; normal testlerde çalışmaz).
/// MS_GORUNTU_AYAR=<config.toml> MS_GORUNTU_CIKTI=<klasör> cargo test goruntu -- --ignored
#[cfg(test)]
mod goruntu {
    use super::*;
    use std::path::{Path, PathBuf};

    fn cek(u: &Uygulama, ad: &str, boy: f32, cikti: &Path) {
        let yol = cikti.join(format!("{ad}.png"));
        let ayar = iced::Settings { default_font: tema::YAZI, ..iced::Settings::default() };
        let genislik = std::env::var("MS_GORUNTU_GENISLIK").ok().and_then(|g| g.parse().ok()).unwrap_or(1320.0);
        let mut s = iced_test::Simulator::with_size(ayar, (genislik, boy), u.gorunum());
        let resim = s.snapshot(&tema::tema()).expect("görüntü");
        for d in std::fs::read_dir(cikti).unwrap().flatten() {
            if d.file_name().to_string_lossy().starts_with(&format!("{ad}-")) {
                let _ = std::fs::remove_file(d.path());
            }
        }
        resim.matches_image(&yol).expect("kaydet");
    }

    fn kaynaklari_doldur(u: &mut Uygulama, rt: &tokio::runtime::Runtime) {
        let yap = u.yap.clone();
        if let Ok(v) = rt.block_on(crate::motor::tablo_listesi(&yap)) {
            let v = v.into_iter().map(|TabloBilgisi { sema, ad }| TabloSecenegi { sema, ad }).collect();
            let imza = u.vt_imzasi();
            u.tablolari_ayarla(imza, v);
        }
        for k in &yap.kurallar {
            let imza = u.kaynak_imzasi(k);
            let r = rt.block_on(crate::motor::kaynak_bilgisi(&yap, k)).map_err(|e| format!("{e:#}"));
            let _ = u.guncelle(Mesaj::KaynakGeldi(imza, k.id.clone(), r));
        }
    }

    #[test]
    #[ignore]
    fn goruntu() {
        let (Ok(ayar), Ok(cikti)) = (std::env::var("MS_GORUNTU_AYAR"), std::env::var("MS_GORUNTU_CIKTI")) else {
            panic!("MS_GORUNTU_AYAR ve MS_GORUNTU_CIKTI gerekli");
        };
        let cikti = PathBuf::from(cikti);
        std::fs::create_dir_all(&cikti).unwrap();
        let yap = Yapilandirma::metinden(&std::fs::read_to_string(ayar).unwrap()).unwrap();
        let mut u = Uygulama::yeni(yap, None);
        u.servis = Some(servis::durum().map_err(|e| format!("{e:#}")));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        kaynaklari_doldur(&mut u, &rt);

        let adlar: Vec<String> = std::env::var("MS_GORUNTU_KURALLAR")
            .map(|s| s.split(',').map(str::to_string).collect())
            .unwrap_or_default();
        for (i, k) in u.yap.kurallar.clone().iter().enumerate() {
            if !adlar.is_empty() && !adlar.iter().any(|a| k.ad.contains(a.as_str())) {
                continue;
            }
            u.kural.sec(&u.yap, i);
            cek(&u, &format!("kural{i:02}_ilk"), 860.0, &cikti);
            cek(&u, &format!("kural{i:02}_tam"), 3000.0, &cikti);
        }

        // Kalan süre koşulu, "hemen gönderilecek" uyarısı ve aranabilir tablo seçici
        if let Some(i) = u.yap.kurallar.iter().position(|k| k.kaynak == crate::yapilandirma::KaynakTuru::Tablo) {
            u.kural.sec(&u.yap, i);
            u.yap.kurallar[i].kosullar.push(crate::yapilandirma::Kosul {
                kolon: "yr_bitis_trh".into(),
                islem: crate::yapilandirma::Islem::KalanSure,
                deger: "1".into(),
                birim: Some(crate::yapilandirma::SureBirimi::Ay),
            });
            u.yap.kurallar[i].aktif = true;
            u.yap.kurallar[i].anlik_gonder = true;
            u.yap.kurallar[i].zamanli_gonder = true;
            if u.yap.kurallar[i].anahtar_kolon.is_empty() {
                u.yap.kurallar[i].anahtar_kolon = "objectid".into();
            }
            cek(&u, "kural_kalan_sure", 3000.0, &cikti);
            u.kural.sayi = Some(Yukleme::Hazir(crate::vt::Sayim {
                eslesen: 0,
                kaynak: Some(1250),
                kosullar: vec![("yr_bitis_trh küçüktür (<) '2027-06-11'".into(), 214), ("yr_veren_kurum_adi eşittir (=) 'Çankaya Belediyesi'".into(), 0)],
            }));
            cek(&u, "kural_sayim", 3000.0, &cikti);
            u.kural.sayi = None;
            // Tablo arama: kutuya tıkla, "temin" yaz, listeyi çek, Enter ile seç.
            let ayar = iced::Settings { default_font: tema::YAZI, ..iced::Settings::default() };
            let mut s = iced_test::Simulator::with_size(ayar, (1320.0, 1500.0), u.gorunum());
            s.point_at((918.0, 411.0));
            let _ = s.simulate(iced_test::simulator::click());
            let _ = s.typewrite("temin");
            let resim = s.snapshot(&tema::tema()).expect("görüntü");
            let _ = std::fs::remove_file(cikti.join("tablo_ara-tiny-skia.png"));
            resim.matches_image(cikti.join("tablo_ara.png")).expect("kaydet");
            let _ = s.tap_key(iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown));
            let _ = s.tap_key(iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter));
            let secilen: Vec<String> = s
                .into_messages()
                .filter_map(|m| match m {
                    Mesaj::Kural(kurallar::KuralMesaji::Tablo(t)) => Some(t.to_string()),
                    _ => None,
                })
                .collect();
            println!("TABLO_SECIMI {secilen:?}");
            u.yap = u.kayitli.clone();
        }

        // Kurulum sihirbazı ve adım adım yeni mail (veritabanı gerekmez).
        if std::env::var("MS_GORUNTU_SIHIRBAZ").is_ok() {
            use sihirbaz::{Adim, Durum, SihirbazMesaji};
            let mut s = Uygulama::yeni(Yapilandirma::default(), None);
            s.servis = u.servis.clone();
            s.servis_baska_exe = None;
            s.sihirbaz = Some(Durum::ilk());
            cek(&s, "sihirbaz_1_hosgeldin", 860.0, &cikti);
            s.sihirbaz_git(Adim::Veritabani);
            cek(&s, "sihirbaz_2_vt_bos", 860.0, &cikti);
            s.yap.veritabani = u.yap.veritabani.clone();
            s.vt_testi = Some(Yukleme::Hata("Veritabanına bağlanılamadı: sunucu hata kodu 28P01".into()));
            s.vt_ipucu = Some("Kullanıcı adı veya şifre yanlış. Bilgileri veritabanı yöneticisinden teyit edin.");
            cek(&s, "sihirbaz_2_vt_hata", 860.0, &cikti);
            s.vt_testi = None;
            let _ = s.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::Ileri));
            cek(&s, "sihirbaz_2_vt_onay", 860.0, &cikti);
            s.onay = None;
            s.vt_testi = Some(Yukleme::Hazir(("mailsender_okur".into(), false, 41)));
            s.vt_ipucu = None;
            cek(&s, "sihirbaz_2_vt_tamam", 860.0, &cikti);
            s.sihirbaz_git(Adim::Eposta);
            s.yap.smtp = u.yap.smtp.clone();
            s.yap.smtp.test_alicisi = "yetkili@test.local".into();
            let hata = "Test maili gönderilemedi: permanent error (550): 5.7.1 Unable to relay".to_string();
            s.smtp_ipucu = izleme::ne_yapmali(&hata);
            s.smtp_testi = Some(Yukleme::Hata(hata));
            cek(&s, "sihirbaz_3_eposta_hata", 860.0, &cikti);
            s.smtp_testi = Some(Yukleme::Hazir("yetkili@test.local".into()));
            s.smtp_ipucu = None;
            s.yap.kurum = u.yap.kurum.clone();
            s.sihirbaz_git(Adim::Kurum);
            cek(&s, "sihirbaz_4_kurum", 860.0, &cikti);
            s.sihirbaz_git(Adim::Servis);
            s.servis = Some(Ok(None));
            cek(&s, "sihirbaz_5_servis_yok", 860.0, &cikti);
            s.servis = Some(Ok(Some(windows_service::service::ServiceState::Running)));
            s.servis_baska_exe = Some("C:\\MailSender\\MailSender.exe".into());
            cek(&s, "sihirbaz_5_servis_var", 860.0, &cikti);
            s.servis_baska_exe = None;
            s.sihirbaz_git(Adim::Bitti);
            cek(&s, "sihirbaz_6_bitti", 860.0, &cikti);
            s.servis = Some(Ok(None));
            cek(&s, "sihirbaz_6_bitti_servissiz", 860.0, &cikti);

            // Yeni mail adımları (kolonlar elle verilir).
            s.servis = Some(Ok(Some(windows_service::service::ServiceState::Running)));
            let _ = s.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::IlkMail));
            s.tablolari_ayarla(s.vt_imzasi(), vec![TabloSecenegi { sema: "public".into(), ad: "yapi_ruhsat".into() }]);
            cek(&s, "yeni_1_kaynak_bos", 860.0, &cikti);
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::Ad("Ruhsat süresi dolacak yapılar".into())));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::Tablo(TabloSecenegi { sema: "public".into(), ad: "yapi_ruhsat".into() })));
            let k = s.yap.kurallar[0].clone();
            let kolonlar = vec![
                Kolon::deneme("objectid", "int4", 23),
                Kolon::deneme("ruhsat_no", "varchar", 1043),
                Kolon::deneme("il", "varchar", 1043),
                Kolon::deneme("ada", "int4", 23),
                Kolon::deneme("insaat_alani", "numeric", 1700),
                Kolon::deneme("yr_bitis_trh", "date", 1082),
            ];
            let _ = s.guncelle(Mesaj::KaynakGeldi(s.kaynak_imzasi(&k), k.id.clone(), Ok((kolonlar, Some("objectid".into())))));
            cek(&s, "yeni_1_kaynak", 860.0, &cikti);
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::YeniIleri));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulEkle));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulKolon(0, "yr_bitis_trh".into())));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulIslem(0, crate::yapilandirma::Islem::KalanSure)));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulEkle));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulKolon(1, "il".into())));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulIslem(1, crate::yapilandirma::Islem::Icerir)));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulDeger(1, "Ankara".into())));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulEkle));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulKolon(2, "yr_bitis_trh".into())));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulTarih(2, "01.01.2025".into())));
            let sayim = crate::vt::Sayim { eslesen: 90, kaynak: Some(1250), kosullar: vec![] };
            s.kural.sayi = Some(Yukleme::Hazir(sayim.clone()));
            cek(&s, "yeni_2_kosullar", 980.0, &cikti);
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulTarih(2, "31.02.2025".into())));
            cek(&s, "yeni_2_kosullar_hata", 980.0, &cikti);
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::KosulTarih(2, "01.01.2025".into())));
            s.kural.sayi = Some(Yukleme::Hazir(sayim.clone()));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::YeniIleri));
            cek(&s, "yeni_3_gonderim_bos", 1100.0, &cikti);
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::Kime("imar@kurum.gov.tr".into())));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::Zaman(kurallar::GonderimZamani::GunSaat)));
            cek(&s, "yeni_3_gonderim_zamanli", 1100.0, &cikti);
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::Zaman(kurallar::GonderimZamani::Ikisi)));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::YeniIleri));
            cek(&s, "yeni_4_icerik", 1300.0, &cikti);
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::YeniIleri));
            cek(&s, "yeni_5_dene", 860.0, &cikti);
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::Aktif(true)));
            cek(&s, "yeni_5_dene_aktif", 860.0, &cikti);
            // Çok geniş tablo uyarısı (kolon seçilmeden 294 kolon).
            let genis: Vec<Kolon> = (0..294).map(|i| Kolon::deneme(&format!("yr_kolon_{i}"), "varchar", 1043)).collect();
            let k = s.yap.kurallar[0].clone();
            let _ = s.guncelle(Mesaj::KaynakGeldi(s.kaynak_imzasi(&k), k.id.clone(), Ok((genis, None))));
            let _ = s.guncelle(Mesaj::Kural(kurallar::KuralMesaji::YeniGeri));
            cek(&s, "yeni_4_icerik_genis", 1300.0, &cikti);
        }

        // Diğer sayfalar
        if std::env::var("MS_GORUNTU_SAYFALAR").is_ok() {
            u.vt_testi = Some(match rt.block_on(crate::motor::vt_test(&u.yap)) {
                Ok(v) => Yukleme::Hazir(v),
                Err(e) => Yukleme::Hata(format!("{e:#}")),
            });
            u.sayfa = Sayfa::Veritabani;
            cek(&u, "sayfa_vt", 860.0, &cikti);
            u.vt_testi = Some(Yukleme::Hazir(("postgres".into(), true, 41)));
            cek(&u, "sayfa_vt_super", 860.0, &cikti);

            u.sayfa = Sayfa::Eposta;
            u.yap.smtp.test_alicisi = "yetkili@test.local".into();
            u.kayitli.smtp.test_alicisi = u.yap.smtp.test_alicisi.clone();
            u.smtp_testi = Some(Yukleme::Hazir(u.yap.smtp.test_alicisi.clone()));
            cek(&u, "sayfa_eposta", 1100.0, &cikti);
            let _ = u.guncelle(Mesaj::Ayar(AyarMesaji::SmKimlik(false)));
            let _ = u.guncelle(Mesaj::Ayar(AyarMesaji::SmGuvenlik(crate::yapilandirma::Guvenlik::Starttls)));
            cek(&u, "sayfa_eposta_relay", 1100.0, &cikti);
            u.yap = u.kayitli.clone();

            u.sayfa = Sayfa::Kurum;
            u.logo_onizleme = Some((u.yap.kurum.logo_dosyasi.trim().to_string(), Some(image::Handle::from_bytes(LOGO))));
            cek(&u, "sayfa_kurum", 860.0, &cikti);

            u.sayfa = Sayfa::Servis;
            cek(&u, "sayfa_servis", 860.0, &cikti);
            let gercek = u.servis.clone();
            u.servis = Some(Ok(Some(windows_service::service::ServiceState::Running)));
            cek(&u, "sayfa_servis_calisiyor", 860.0, &cikti);
            u.yap.servis.azami_deneme = 0;
            cek(&u, "sayfa_servis_eksik", 860.0, &cikti);
            u.yap = u.kayitli.clone();
            u.servis = gercek;

            let l = |zaman: &str, seviye: Tur, metin: &str| LogSatiri { zaman: zaman.into(), seviye, metin: metin.into() };
            u.son_loglar = vec![
                l("15:21:06", Tur::Bilgi, "Mail 'Yeni başvurular': tanım değişikliği maili (3 kayıt) gönderildi. Alıcılar: basvuru@kurum.gov.tr. Konu: 3 yeni başvuru. Ekler: Yeni_basvurular_20261211_1521.xlsx (8 KB), Yeni_basvurular_20261211_1521.pdf (27 KB)."),
                l("15:21:03", Tur::Bilgi, "Mail 'Yeni başvurular': koşula uyan kayıt sayısı 3 (önceki: 2)"),
                l("15:20:58", Tur::Bilgi, "Mail 'Yeni başvurular' değişti: koşullar (önceki: Kaynak: public.basvuru; koşullar: durum eşittir (=) 'YENI'). Mail hemen gönderilecek (koşula şu an uyan tüm kayıtlar). Güncel tanım: Kaynak: public.basvuru; koşullar: basvuru_trh bugünden itibaren 30 gün içinde; zamanlama: her gün 08:00; kayıt yoksa: gönderilmez; alıcı: 1 Kime, 0 CC"),
                l("15:10:41", Tur::Hata, "Mail 'Tahsis raporu': kalıcı hata: Sunucu kimlik doğrulama istiyor; kullanıcı adı ve şifre girin (permanent error (530): 5.7.57 Client not authenticated to send mail.)"),
                l("15:00:12", Tur::Bilgi, "Mail 'Yapı ruhsatı' izleniyor: son 10 dk'da 20 kontrol, koşula şu an uyan 7 kayıt; sonraki zamanlanmış gönderim: 12.12.2026 08:00."),
            ];
            if let Some(k) = u.kayitli.kurallar.get(1) {
                u.gonderilemeyen.insert(k.id.clone(), (2, "kalıcı hata: Sunucu kimlik doğrulama istiyor; kullanıcı adı ve şifre girin (permanent error (530): 5.7.57)".into()));
            }
            u.sayfa = Sayfa::Gecmis;
            let simdi = crate::kayit::simdi();
            let idler: Vec<String> = u.kayitli.kurallar.iter().map(|k| k.id.clone()).collect();
            if let Some(i) = idler.first() {
                u.kural_izleme.insert(i.clone(), (simdi - 25, 0));
            }
            if let Some(i) = idler.get(1) {
                u.kural_izleme.insert(i.clone(), (simdi - 3600, 12));
            }
            if let Some(i) = idler.get(2) {
                u.kural_izleme.insert(i.clone(), (simdi - 25, 37));
            }
            cek(&u, "sayfa_gecmis", 1100.0, &cikti);
            u.son_loglar.clear();
            u.gonderilemeyen.clear();
            cek(&u, "sayfa_gecmis_bos", 860.0, &cikti);
            u.sayfa = Sayfa::Kurallar;
        }

        // Onay penceresi ve değişiklik göstergesi
        u.kural.sec(&u.yap, 0);
        u.yap.kurallar[0].ad.push_str(" (düzenlendi)");
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::SilOnayi));
        cek(&u, "onay", 860.0, &cikti);

        // Boş durum
        let mut bos = Uygulama::yeni(Yapilandirma::default(), None);
        bos.servis = u.servis.clone();
        cek(&bos, "bos", 860.0, &cikti);
    }
}
