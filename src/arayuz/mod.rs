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
    kayit::{GecmisSatiri, Kayit},
    servis,
    vt::{Kolon, TabloBilgisi},
    yapilandirma::Yapilandirma,
};
use bilesen::Oge;
use tema::{KALIN, Tur};

pub use ayarlar::AyarMesaji;
pub use izleme::{GecmisFiltresi, ServisIslemi};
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
            Sayfa::Gecmis => "Gönderilen, gönderilemeyen ve iptal edilen mailler; gönderilemeyenlerin nedeni ve ne yapılması gerektiği.",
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
    /// SMTP testi: gönderilen adres.
    smtp_testi: Option<Yukleme<String>>,
    /// Kurum sayfasındaki logo önizlemesi: (dosya adı, resim).
    logo_onizleme: Option<(String, Option<image::Handle>)>,
    /// Süren servis işlemi (düğmeler bu sırada kapalı).
    servis_islemde: Option<ServisIslemi>,
    gecmis: Option<Yukleme<Vec<GecmisSatiri>>>,
    gecmis_filtre: GecmisFiltresi,
    gecmis_atlanan: bool,
}

#[derive(Debug, Clone)]
pub enum Mesaj {
    Sayfa(Sayfa),
    Kaydet,
    Tik,
    BildirimKapat,
    OnayKapat,
    KapatmaIstegi(window::Id),
    Cik,
    KaydetVeCik,
    Kural(KuralMesaji),
    TablolarGeldi(String, Result<Vec<TabloSecenegi>, String>),
    KaynakGeldi(String, String, Result<(Vec<Kolon>, Option<String>), String>),
    Ayar(AyarMesaji),
    VtTest,
    VtTestGeldi(Result<(String, bool, usize), String>),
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
    GecmisYenile,
    GecmisGeldi(Result<Vec<GecmisSatiri>, String>),
    GecmisFiltre(GecmisFiltresi),
    GecmisAtlanan(bool),
    TekrarGonder(i64),
    TekrarGeldi(Result<bool, String>),
}

impl Uygulama {
    fn baslat() -> (Self, Task<Mesaj>) {
        let (yap, yukleme_hatasi) = match Yapilandirma::yukle() {
            Ok(y) => (y, None),
            Err(e) => (Yapilandirma::default(), Some(format!("{e:#}"))),
        };
        let mut u = Self::yeni(yap, yukleme_hatasi);
        u.durumlari_yenile();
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
            smtp_testi: None,
            logo_onizleme: None,
            servis_islemde: None,
            gecmis: None,
            gecmis_filtre: GecmisFiltresi::default(),
            gecmis_atlanan: false,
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
        if let Ok(Some(k)) = Kayit::varsa_ac() {
            if let Ok(d) = k.kural_durumlari() {
                self.kural_durumlari = d;
            }
            if let Ok(d) = k.kural_izlemeleri() {
                self.kural_izleme = d;
            }
        }
    }

    fn kaydet(&mut self) -> bool {
        match self.yap.kaydet() {
            Ok(()) => {
                self.kayitli = self.yap.clone();
                self.bildir(Tur::Basari, "Kaydedildi. Servis değişiklikleri birkaç saniye içinde uygular.");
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
        Task::batch([self.tablolari_yukle(), self.kaynagi_yukle(false)])
    }

    fn guncelle(&mut self, mesaj: Mesaj) -> Task<Mesaj> {
        match mesaj {
            Mesaj::Sayfa(s) => {
                self.sayfa = s;
                match s {
                    Sayfa::Kurallar => return self.tablolari_yukle(),
                    Sayfa::Kurum => self.logo_onizlemesini_yenile(),
                    Sayfa::Servis => self.durumlari_yenile(),
                    Sayfa::Gecmis => return self.gecmisi_yukle(),
                    _ => {}
                }
            }
            Mesaj::Kaydet => {
                self.kaydet();
            }
            Mesaj::Tik => {
                self.tik += 1;
                if self.bildirim.as_ref().is_some_and(|b| b.zaman.elapsed() > Duration::from_secs(5)) {
                    self.bildirim = None;
                }
                if self.tik % 5 == 0 && self.servis_islemde.is_none() {
                    self.durumlari_yenile();
                }
            }
            Mesaj::BildirimKapat => self.bildirim = None,
            Mesaj::OnayKapat => self.onay = None,
            Mesaj::KapatmaIstegi(_) => {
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
                        // Tablo seçilince anahtar boşsa birincil anahtar önerilir.
                        if let Some(k) = self.yap.kurallar.iter_mut().find(|k| k.id == kural_id)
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
            }
            Mesaj::Kural(m) => return self.kural_guncelle(m),
            Mesaj::Ayar(m) => return self.ayar_guncelle(m),
            Mesaj::VtTest => return self.vt_test_et(),
            Mesaj::VtTestGeldi(r) => {
                self.vt_testi = Some(match r {
                    Ok(v) => Yukleme::Hazir(v),
                    Err(e) => Yukleme::Hata(e),
                });
            }
            Mesaj::SmtpTest => return self.smtp_test_et(),
            Mesaj::SmtpTestGeldi(r) => {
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
                    if ayni && self.yap.kurum == self.kayitli.kurum {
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
            Mesaj::GecmisYenile => return self.gecmisi_yukle(),
            Mesaj::GecmisGeldi(r) => {
                self.gecmis = Some(match r {
                    Ok(v) => Yukleme::Hazir(v),
                    Err(e) => Yukleme::Hata(e),
                });
            }
            Mesaj::GecmisFiltre(f) => self.gecmis_filtre = f,
            Mesaj::GecmisAtlanan(b) => {
                self.gecmis_atlanan = b;
                self.gecmis = None;
                return self.gecmisi_yukle();
            }
            Mesaj::TekrarGonder(id) => return self.tekrar_gonder(id),
            Mesaj::TekrarGeldi(r) => {
                match r {
                    Ok(true) => self.bildir(Tur::Basari, "Tekrar kuyruğa alındı; servis bir sonraki kontrolde gönderir."),
                    Ok(false) => self.bildir(Tur::Uyari, "Bu kayıt artık gönderilemedi durumunda değil."),
                    Err(e) => self.bildir(Tur::Hata, format!("Kuyruğa alınamadı: {e}")),
                }
                return self.gecmisi_yukle();
            }
        }
        Task::none()
    }

    fn abonelik(&self) -> Subscription<Mesaj> {
        Subscription::batch([
            iced::time::every(Duration::from_secs(1)).map(|_| Mesaj::Tik),
            window::close_requests().map(Mesaj::KapatmaIstegi),
        ])
    }

    fn gorunum(&self) -> Element<'_, Mesaj> {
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
        let govde = row![self.yan_panel(), ana].height(Fill);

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

        container(column![baslik, bilesen::bosluk(18.0), menu, iced::widget::Space::new().height(Fill), servis_satiri].spacing(6))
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

        // "Mevcut kayıtlara da gönder" seçeneği ve aranabilir tablo seçici
        if let Some(i) = u.yap.kurallar.iter().position(|k| k.kaynak == crate::yapilandirma::KaynakTuru::Tablo && k.gonderim != crate::yapilandirma::GonderimTuru::Rapor) {
            u.kural.sec(&u.yap, i);
            u.yap.kurallar[i].mevcutlara_gonder = true;
            cek(&u, "kural_mevcut", 1500.0, &cikti);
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

            let simdi = time::OffsetDateTime::now_utc().unix_timestamp();
            let satir = |id: i64, dk: i64, kural: &str, anahtar: &str, alici: &str, durum: &str, deneme: u32, hata: &str| GecmisSatiri {
                id,
                zaman: simdi - dk * 60,
                kural_adi: kural.into(),
                satir_anahtari: anahtar.into(),
                alicilar: alici.into(),
                durum: durum.into(),
                deneme,
                son_hata: hata.into(),
            };
            u.gecmis = Some(Yukleme::Hazir(vec![
                satir(6, 2, "Yeni başvurular", "1043", "basvuru@kurum.gov.tr", "GONDERILECEK", 0, ""),
                satir(5, 14, "Yeni başvurular", "1042", "ali.veli@kurum.gov.tr,mudur@kurum.gov.tr", "HATA", 1, "kalıcı hata: Sunucu kimlik doğrulama istiyor; kullanıcı adı ve şifre girin (permanent error (530): 5.7.57 Client not authenticated to send mail.)"),
                satir(7, 20, "Yapı ruhsatı 6 aydan az kalanlar", "rapor:2026-12-10 17:21", "", "IPTAL", 0, "Koşula uyan kayıt yok; rapor gönderilmedi. Rapor saatinde veritabanında bu koşula uyan 0 kayıt bulundu. Kaynak: public.yapi_ruhsat; koşullar: bitis_tarihi küçüktür (<) '2027-06-10' VE durum eşittir (=) 'AKTIF'."),
                satir(4, 75, "Tahsisi bitecek taşınmazlar raporu", "rapor:2026-12-10 08:30", "mudur@kurum.gov.tr", "GONDERILDI", 1, ""),
                satir(3, 190, "Yeni başvurular", "1041", "basvuru@kurum.gov.tr", "IPTAL", 1, "Gönderim anında kayıt artık koşulu sağlamıyor"),
                satir(2, 300, "Yeni başvurular", "1040", "basvuru@kurum.gov.tr", "GONDERILDI", 2, ""),
                satir(1, 1500, "Tahsisi bitecek taşınmazlar raporu", "rapor:2026-12-09 08:30", "mudur@kurum.gov.tr", "GONDERILDI", 1, ""),
            ]));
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
            cek(&u, "sayfa_gecmis", 1600.0, &cikti);
            u.gecmis_filtre = GecmisFiltresi::Hatali;
            cek(&u, "sayfa_gecmis_hatali", 1100.0, &cikti);
            u.gecmis = Some(Yukleme::Hazir(vec![]));
            u.gecmis_filtre = GecmisFiltresi::Tumu;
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
