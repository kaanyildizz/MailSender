//! Adım adım kurulum sihirbazı.
//!
//! Ayar dosyası yokken (ilk açılış) kendiliğinden açılır; sol menüdeki
//! "Kurulum sihirbazı" ile sonradan da açılabilir. Veritabanı, E-posta ve
//! Kurum adımları ayar sayfalarının aynı içeriğini kullanır; ayarlar servis
//! kurulurken ve son adıma geçerken kaydedilir.

use iced::{
    Alignment::Center,
    Length::{Fill, Shrink},
    Task,
    widget::{column, container, image, row, scrollable, text},
};
use windows_service::service::ServiceState;

use super::{
    KuralMesaji, LOGO, Mesaj, Onay, Sayfa, ServisIslemi, Uygulama, Yukleme,
    ayarlar::{self, Parcalar},
    bilesen::{self, Oge, kart},
    ikon,
    tema::{self, KALIN, Tur},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Adim {
    Hosgeldin,
    Veritabani,
    Eposta,
    Kurum,
    Servis,
    Bitti,
}

impl Adim {
    pub const HEPSI: [Adim; 6] = [Adim::Hosgeldin, Adim::Veritabani, Adim::Eposta, Adim::Kurum, Adim::Servis, Adim::Bitti];

    fn ad(self) -> &'static str {
        match self {
            Adim::Hosgeldin => "Hoş geldiniz",
            Adim::Veritabani => "Veritabanı",
            Adim::Eposta => "E-posta",
            Adim::Kurum => "Kurum",
            Adim::Servis => "Servis",
            Adim::Bitti => "Bitti",
        }
    }

    fn sira(self) -> usize {
        Self::HEPSI.iter().position(|a| *a == self).unwrap_or(0)
    }

    fn sonraki(self) -> Option<Adim> {
        Self::HEPSI.get(self.sira() + 1).copied()
    }

    fn onceki(self) -> Option<Adim> {
        self.sira().checked_sub(1).map(|i| Self::HEPSI[i])
    }
}

/// Sihirbazın durumu: bulunulan adım ve ulaşılan en ileri adım (gösterge
/// üzerinden yalnızca oraya kadar gidilebilir).
#[derive(Debug, Clone, Copy)]
pub struct Durum {
    pub adim: Adim,
    en_ileri: Adim,
}

impl Durum {
    /// İlk açılış: adımlar sırayla.
    pub fn ilk() -> Self {
        Self { adim: Adim::Hosgeldin, en_ileri: Adim::Hosgeldin }
    }

    /// Menüden açılış: ayarlar zaten var, adımlar arasında serbestçe gezilir.
    pub fn yeniden() -> Self {
        Self { adim: Adim::Hosgeldin, en_ileri: Adim::Bitti }
    }
}

#[derive(Debug, Clone)]
pub enum SihirbazMesaji {
    Ileri,
    Geri,
    Git(Adim),
    /// Test edilmemiş veya başarısız bağlantıyla devam.
    TestsizDevam,
    /// Uyarı penceresinden: bu adımın testini çalıştır.
    Test,
    Kapat,
    IlkMail,
}

/// Bilgi kutusundaki madde.
fn madde<'a>(metin: &'a str) -> Oge<'a, Mesaj> {
    row![text("•").size(14).color(tema::ANA), text(metin).size(14).color(tema::IKINCIL).width(Fill)].spacing(8).into()
}

impl Uygulama {
    pub(super) fn sihirbaz_guncelle(&mut self, m: SihirbazMesaji) -> Task<Mesaj> {
        use SihirbazMesaji as M;
        let Some(d) = self.sihirbaz else { return Task::none() };
        match m {
            M::Ileri => {
                // Bağlantı denenmeden veya başarısızken ilerlemeden önce sorulur.
                let (test, ad) = match d.adim {
                    Adim::Veritabani => (self.vt_testi.as_ref().map(|t| matches!(t, Yukleme::Hazir(_))), "Veritabanı bağlantısı"),
                    Adim::Eposta => (self.smtp_testi.as_ref().map(|t| matches!(t, Yukleme::Hazir(_))), "E-posta ayarları"),
                    _ => (Some(true), ""),
                };
                if test != Some(true) && self.sihirbaz_eksikleri(d.adim).is_empty() {
                    let metin = match (d.adim, test) {
                        (Adim::Veritabani, Some(false)) => "Bağlantı testi başarısız oldu. Bilgiler yanlışsa servis kayıtları okuyamaz ve mail gönderemez.",
                        (Adim::Veritabani, _) => "Bağlantı henüz denenmedi. Bilgiler yanlışsa servis kayıtları okuyamaz ve mail gönderemez.",
                        (_, Some(false)) => "Test maili gönderilemedi. Ayarlar yanlışsa servis mail gönderemez.",
                        _ => "Test maili henüz gönderilmedi. Ayarlar yanlışsa servis mail gönderemez.",
                    };
                    self.onay = Some(Onay {
                        baslik: format!("{ad} doğrulanmadı"),
                        metin: metin.into(),
                        eylemler: vec![
                            ("Yine de devam et".into(), Mesaj::Sihirbaz(M::TestsizDevam), true),
                            ("Şimdi test et".into(), Mesaj::Sihirbaz(M::Test), false),
                        ],
                    });
                    return Task::none();
                }
                return self.sihirbaz_ilerle();
            }
            M::TestsizDevam => {
                self.onay = None;
                return self.sihirbaz_ilerle();
            }
            M::Test => {
                self.onay = None;
                return match d.adim {
                    Adim::Veritabani => self.vt_test_et(),
                    Adim::Eposta => self.smtp_test_et(),
                    _ => Task::none(),
                };
            }
            M::Geri => {
                if let Some(o) = d.adim.onceki() {
                    self.sihirbaz_git(o);
                }
            }
            M::Git(a) => {
                if a <= d.en_ileri {
                    self.sihirbaz_git(a);
                }
            }
            M::Kapat => {
                self.sihirbaz = None;
                self.sayfa = Sayfa::Kurallar;
                return self.tablolari_yukle();
            }
            M::IlkMail => {
                self.sihirbaz = None;
                self.sayfa = Sayfa::Kurallar;
                return self.kural_guncelle(KuralMesaji::Yeni);
            }
        }
        Task::none()
    }

    fn sihirbaz_ilerle(&mut self) -> Task<Mesaj> {
        let Some(d) = self.sihirbaz else { return Task::none() };
        if !self.sihirbaz_eksikleri(d.adim).is_empty() {
            return Task::none();
        }
        let Some(s) = d.adim.sonraki() else { return Task::none() };
        // Son adıma geçerken ayarlar kaydedilir.
        if s == Adim::Bitti && self.degisti() && !self.kaydet_sessiz() {
            return Task::none();
        }
        self.sihirbaz_git(s);
        Task::none()
    }

    pub(super) fn sihirbaz_git(&mut self, a: Adim) {
        if let Some(d) = &mut self.sihirbaz {
            d.adim = a;
            d.en_ileri = d.en_ileri.max(a);
        }
        match a {
            Adim::Kurum => self.logo_onizlemesini_yenile(),
            Adim::Servis | Adim::Bitti => self.durumlari_yenile(),
            _ => {}
        }
    }

    /// İlerlemek için doldurulması gereken alanlar.
    fn sihirbaz_eksikleri(&self, a: Adim) -> Vec<&'static str> {
        match a {
            Adim::Veritabani => ayarlar::vt_eksikleri(&self.yap),
            Adim::Eposta => ayarlar::smtp_eksikleri(&self.yap),
            _ => Vec::new(),
        }
    }

    pub(super) fn sihirbaz_gorunumu(&self, d: Durum) -> Oge<'_, Mesaj> {
        let ust = container(
            row![
                image(image::Handle::from_bytes(LOGO)).width(34).height(34),
                column![
                    text("MailSender kurulumu").size(17).font(KALIN).color(tema::METIN),
                    text(format!("Adım {} / {} · {}", d.adim.sira() + 1, Adim::HEPSI.len(), d.adim.ad())).size(12).color(tema::SOLUK),
                ]
                .spacing(0)
                .width(Fill),
                bilesen::metin_dugme("Sihirbazı kapat", Some(ikon::KAPAT), Some(Mesaj::Sihirbaz(SihirbazMesaji::Kapat))),
            ]
            .spacing(12)
            .align_y(Center),
        )
        .padding([14, 28])
        .width(Fill)
        .style(tema::ust_serit);

        let gosterge = container(
            container(bilesen::adimlar(&Adim::HEPSI.map(Adim::ad), d.adim.sira(), d.en_ileri.sira(), |i| {
                Mesaj::Sihirbaz(SihirbazMesaji::Git(Adim::HEPSI[i]))
            }))
            .max_width(ayarlar::AZAMI_GENISLIK - 56.0),
        )
        .padding(bilesen::ic_bosluk(18.0, 28.0, 0.0, 28.0))
        .width(Fill);

        let icerik: Oge<'_, Mesaj> = match d.adim {
            Adim::Hosgeldin => self.hosgeldin_adimi(),
            Adim::Veritabani | Adim::Eposta | Adim::Kurum => {
                let a = d.adim;
                ayarlar::iki_sutunlu(move || self.ayar_adimi(a))
            }
            Adim::Servis => self.servis_adimi(),
            Adim::Bitti => self.bitti_adimi(),
        };

        column![ust, gosterge, container(icerik).width(Fill).height(Fill), self.sihirbaz_alti(d)].into()
    }

    /// Ortalanmış, kaydırılabilir tek sütun.
    fn orta_sutun<'a>(&self, icerik: iced::widget::Column<'a, Mesaj>) -> Oge<'a, Mesaj> {
        scrollable(container(container(icerik.spacing(16)).max_width(860)).center_x(Fill).padding(bilesen::ic_bosluk(20.0, 28.0, 28.0, 28.0)))
            .height(Fill)
            .width(Fill)
            .style(tema::kaydirma)
            .into()
    }

    fn hosgeldin_adimi(&self) -> Oge<'_, Mesaj> {
        let adim = |simge: &'static [u8], baslik: &'static str, metin: &'static str| -> Oge<'_, Mesaj> {
            row![
                container(bilesen::ikon(simge, 20.0, tema::ANA)).padding(10).style(tema::kart_ici),
                column![text(baslik).size(15).font(KALIN).color(tema::METIN), text(metin).size(13).color(tema::IKINCIL)].spacing(2).width(Fill),
            ]
            .spacing(14)
            .align_y(Center)
            .into()
        };
        let adimlar = column![
            adim(ikon::VERITABANI, "1. Veritabanı", "Kayıtların okunacağı PostgreSQL veritabanına bağlanıp test edersiniz."),
            adim(ikon::EPOSTA, "2. E-posta", "Maillerin gönderileceği sunucuyu girip kendinize test maili gönderirsiniz."),
            adim(ikon::KURUM, "3. Kurum", "Mailin üst ve alt bilgisindeki kurum adlarını ve logoyu belirlersiniz (isteğe bağlı)."),
            adim(ikon::SERVIS, "4. Servis", "Mailleri arka planda gönderen Windows servisini tek tıkla kurarsınız."),
        ]
        .spacing(14);
        let hazirlik = column![
            madde("Veritabanı: sunucu adresi, veritabanı adı ve yalnızca okuma yetkisi olan bir kullanıcının adı ve şifresi. Veritabanı yöneticinizden alabilirsiniz."),
            madde("E-posta: kurumun mail (SMTP) sunucusunun adresi ve portu, gönderen adresi; sunucu istiyorsa kullanıcı adı ve şifre. BT biriminizden alabilirsiniz."),
            madde("Kurum logosu: PNG, JPG, WebP, GIF veya BMP dosyası (isteğe bağlı)."),
        ]
        .spacing(8);
        self.orta_sutun(column![
            text("MailSender'a hoş geldiniz").size(26).font(KALIN).color(tema::METIN),
            text("MailSender, kurumunuzun PostgreSQL veritabanında belirlediğiniz koşullara uyan kayıtları kurum logolu bir e-postada tablo olarak gönderir; kayıtların tamamını Excel ve PDF olarak ekler.")
                .size(15)
                .color(tema::IKINCIL),
            kart("Kurulum 4 adımda tamamlanır", Some("Yaklaşık 5 dakika sürer."), None, adimlar),
            kart("Başlamadan önce hazırlayın", None, None, hazirlik),
            bilesen::serit(
                Tur::Bilgi,
                "Her adımda bilgileri test edebilir, Geri ile önceki adıma dönebilirsiniz. Ayarlar servis kurulurken ve son adımda kaydedilir. Sihirbazı daha sonra sol menüdeki \"Kurulum sihirbazı\" ile yeniden açabilirsiniz.",
            ),
        ])
    }

    /// Veritabanı, E-posta ve Kurum adımları: ayar sayfasının içeriği ve üstte yol gösteren şerit.
    fn ayar_adimi(&self, a: Adim) -> Parcalar<'_> {
        let (mut p, rehber) = match a {
            Adim::Veritabani => (
                self.veritabani_parcalari(),
                "Kurumun PostgreSQL veritabanı bilgilerini girip \"Bağlantıyı test et\"e basın. Bilgileri veritabanı yöneticinizden alabilirsiniz. Test başarılı olunca İleri'ye basın.",
            ),
            Adim::Eposta => (
                self.eposta_parcalari(),
                "Kurumun mail sunucusunu ve gönderen adresini girin. Test adresine kendi adresinizi yazıp \"Test maili gönder\"e basın; mail gelen kutunuza ulaşınca İleri'ye basın. Bilgileri BT biriminizden alabilirsiniz.",
            ),
            _ => (
                self.kurum_parcalari(),
                "Mailin üst ve alt bilgisinde görünecek kurum adlarını yazın, isterseniz logo seçin. Mailin nasıl görüneceği sağda görünür. Bu adım isteğe bağlıdır; boş bırakılan satırlar mailde gösterilmez.",
            ),
        };
        p.ust.insert(0, bilesen::serit(Tur::Bilgi, rehber));
        p
    }

    fn servis_adimi(&self) -> Oge<'_, Mesaj> {
        let durum = match &self.servis {
            Some(Ok(d)) => Ok(*d),
            Some(Err(e)) => Err(e.as_str()),
            None => Err(""),
        };
        let mut servis = column![].spacing(12);
        if let Some(i) = self.servis_islemde {
            servis = servis.push(bilesen::aciklama(i.surerken()));
        } else {
            match durum {
                Ok(None) => {
                    servis = servis
                        .push(text("Servis henüz kurulu değil.").size(15).font(KALIN).color(tema::METIN))
                        .push(bilesen::aciklama(
                            "\"Servisi kur\" ayarları kaydeder ve servisi kurup başlatır. Servis bilgisayar açılınca kendiliğinden başlar, hata olursa yeniden başlar. Ayar dosyası yalnızca servis ve yöneticiler tarafından okunabilecek şekilde kilitlenir.",
                        ))
                        .push(bilesen::ana_dugme("Servisi kur", Some(ikon::ARTI), Some(Mesaj::Servis(ServisIslemi::Kur))));
                }
                Ok(Some(ServiceState::Running)) => {
                    servis = servis.push(bilesen::serit(Tur::Basari, "Servis kurulu ve çalışıyor. Kaydettiğiniz ayarları birkaç saniye içinde kendisi uygular."));
                }
                Ok(Some(ServiceState::Stopped)) => {
                    servis = servis
                        .push(bilesen::serit(Tur::Uyari, "Servis kurulu ama durmuş. Servis durduğu sürece mail gönderilmez."))
                        .push(bilesen::ana_dugme("Servisi başlat", None, Some(Mesaj::Servis(ServisIslemi::Baslat))));
                }
                Ok(Some(d)) => {
                    servis = servis.push(bilesen::aciklama(format!("Servis durumu: {}", crate::servis::durum_metni(Some(d)))));
                }
                Err("") => servis = servis.push(bilesen::aciklama("Servis durumu okunuyor…")),
                Err(e) => servis = servis.push(bilesen::serit(Tur::Hata, format!("Servis durumu okunamadı: {e}"))),
            }
        }
        if let Some(y) = &self.servis_baska_exe {
            servis = servis.push(bilesen::serit(
                Tur::Uyari,
                format!("Bu bilgisayardaki servis başka bir klasördeki MailSender'ı çalıştırıyor: {y}. Bu klasördeki ayarlar o servisi etkilemez."),
            ));
        }

        // Girilen ayarların özeti
        let v = &self.yap.veritabani;
        let s = &self.yap.smtp;
        let k = &self.yap.kurum;
        let satir = |baslik: &'static str, deger: String, test: Option<bool>| -> Oge<'_, Mesaj> {
            let mut r = row![text(baslik).size(13).font(KALIN).color(tema::METIN).width(110), text(deger).size(13).color(tema::IKINCIL).width(Fill)]
                .spacing(10)
                .align_y(Center);
            r = r.push(match test {
                Some(true) => bilesen::rozet(Tur::Basari, "Test edildi"),
                Some(false) => bilesen::rozet(Tur::Uyari, "Test edilmedi"),
                None => bilesen::bosluk(0.0),
            });
            r.into()
        };
        let bos = |x: &str| if x.trim().is_empty() { "girilmedi".to_string() } else { x.trim().to_string() };
        let ozet = column![
            satir("Veritabanı", format!("{}@{}:{}/{}", v.kullanici.trim(), v.sunucu.trim(), v.port, v.veritabani.trim()), Some(matches!(self.vt_testi, Some(Yukleme::Hazir(_))))),
            satir("E-posta", format!("{}:{} · gönderen {}", s.sunucu.trim(), s.port, bos(&s.gonderen_adres)), Some(matches!(self.smtp_testi, Some(Yukleme::Hazir(_))))),
            satir("Uygulama adı", if k.uygulama_adi.trim().is_empty() { "MailSender".into() } else { k.uygulama_adi.trim().to_string() }, None),
            satir("Kurum", bos(&[k.bakanlik_adi.trim(), k.mudurluk_adi.trim()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" - ")), None),
            satir("Logo", if k.logo_dosyasi.trim().is_empty() { "yok".into() } else { k.logo_dosyasi.trim().to_string() }, None),
        ]
        .spacing(10);

        self.orta_sutun(column![
            bilesen::serit(
                Tur::Bilgi,
                "MailSender mailleri arka planda çalışan bir Windows servisiyle gönderir. Servis kimse oturum açmasa da çalışır; bu pencereyi kapatmanız gönderimi durdurmaz.",
            ),
            kart("Servis", None, None, servis),
            kart("Girdiğiniz ayarlar", Some("Değiştirmek için üstteki adımlara tıklayın."), None, ozet),
        ])
    }

    fn bitti_adimi(&self) -> Oge<'_, Mesaj> {
        let kurulu = matches!(self.servis, Some(Ok(Some(_))));
        let mail_var = !self.yap.kurallar.is_empty();
        let mut c = column![
            container(bilesen::ikon(ikon::ONAY, 34.0, tema::BASARI_KOYU)).padding(12).style(tema::serit(Tur::Basari)),
            text(if kurulu { "Kurulum tamamlandı" } else { "Ayarlar kaydedildi" }).size(24).font(KALIN).color(tema::METIN),
            text(if kurulu { "Ayarlar kaydedildi ve servis kurulu." } else { "Servis kurulunca mailler gönderilmeye başlar." }).size(14).color(tema::IKINCIL),
        ]
        .spacing(10)
        .align_x(Center)
        .width(Fill);
        if !kurulu {
            c = c.push(bilesen::serit(
                Tur::Uyari,
                "Servis kurulu değil; servis kurulmadan mail gönderilmez. Geri dönüp servisi kurabilir veya daha sonra Servis sayfasından kurabilirsiniz.",
            ));
        }
        let sonraki = column![
            bilesen::aciklama(
                "Hangi tablodaki hangi kayıtların, kime ve ne zaman gönderileceğini adım adım tanımlayacaksınız: veri kaynağı, koşullar, gönderim ve alıcılar, içerik. Sonunda kendinize örnek mail gönderip deneyebilir, ardından maili aktif edersiniz.",
            ),
            row![
                bilesen::ana_dugme(if mail_var { "Yeni mail oluştur" } else { "İlk maili oluştur" }, Some(ikon::ARTI), Some(Mesaj::Sihirbaz(SihirbazMesaji::IlkMail))),
                bilesen::ikincil_dugme(if mail_var { "Maillere git" } else { "Daha sonra" }, None, Some(Mesaj::Sihirbaz(SihirbazMesaji::Kapat))),
            ]
            .spacing(10),
        ]
        .spacing(14);
        self.orta_sutun(column![
            c,
            kart(if mail_var { "Sıradaki adım" } else { "Sıradaki adım: ilk mailiniz" }, None, None, sonraki),
            bilesen::aciklama("Bu sihirbazı sol menüdeki \"Kurulum sihirbazı\" ile daha sonra yeniden açabilirsiniz."),
        ])
    }

    fn sihirbaz_alti(&self, d: Durum) -> Oge<'_, Mesaj> {
        let geri: Oge<'_, Mesaj> = match d.adim.onceki() {
            Some(_) if d.adim != Adim::Hosgeldin => bilesen::ikincil_dugme("Geri", None, Some(Mesaj::Sihirbaz(SihirbazMesaji::Geri))),
            _ => bilesen::bosluk(0.0),
        };
        let eksik = self.sihirbaz_eksikleri(d.adim);
        let bilgi: Oge<'_, Mesaj> = if !eksik.is_empty() {
            text(format!("Devam etmek için doldurun: {}", eksik.join(", "))).size(13).color(tema::UYARI_KOYU).into()
        } else {
            let tamam = match d.adim {
                Adim::Veritabani => matches!(self.vt_testi, Some(Yukleme::Hazir(_))).then_some("Bağlantı test edildi"),
                Adim::Eposta => matches!(self.smtp_testi, Some(Yukleme::Hazir(_))).then_some("Test maili gönderildi"),
                _ => None,
            };
            match tamam {
                Some(t) => row![bilesen::ikon(ikon::ONAY, 16.0, tema::BASARI_KOYU), text(t).size(13).color(tema::BASARI_KOYU)].spacing(6).align_y(Center).into(),
                None => bilesen::bosluk(0.0),
            }
        };
        let ileri = match d.adim {
            Adim::Hosgeldin => bilesen::ana_dugme("Kuruluma başla", None, Some(Mesaj::Sihirbaz(SihirbazMesaji::Ileri))),
            Adim::Bitti => bilesen::ana_dugme("Bitir", None, Some(Mesaj::Sihirbaz(SihirbazMesaji::Kapat))),
            Adim::Servis => bilesen::ana_dugme("İleri", None, self.servis_islemde.is_none().then_some(Mesaj::Sihirbaz(SihirbazMesaji::Ileri))),
            _ => bilesen::ana_dugme("İleri", None, eksik.is_empty().then_some(Mesaj::Sihirbaz(SihirbazMesaji::Ileri))),
        };
        container(row![geri, container(bilgi).width(Fill).center_x(Fill), ileri].spacing(16).align_y(Center).height(Shrink))
            .padding([14, 28])
            .width(Fill)
            .style(tema::alt_serit)
            .into()
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::yapilandirma::Yapilandirma;

    #[test]
    fn adimlar_ve_kayit() {
        let mut u = Uygulama::yeni(Yapilandirma::default(), None);
        u.sihirbaz = Some(Durum::ilk());
        let _ = u.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::Ileri));
        assert_eq!(u.sihirbaz.unwrap().adim, Adim::Veritabani);
        // Eksik alanlar varken ilerlenmez; gösterge ileri adıma izin vermez.
        let _ = u.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::Ileri));
        assert_eq!(u.sihirbaz.unwrap().adim, Adim::Veritabani);
        let _ = u.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::Git(Adim::Kurum)));
        assert_eq!(u.sihirbaz.unwrap().adim, Adim::Veritabani);
        // Alanlar dolu ama test edilmedi: önce sorulur.
        for m in [ayarlar::AyarMesaji::VtSunucu("127.0.0.1".into()), ayarlar::AyarMesaji::VtAd("db".into()), ayarlar::AyarMesaji::VtKullanici("k".into())] {
            let _ = u.guncelle(Mesaj::Ayar(m));
        }
        let _ = u.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::Ileri));
        assert!(u.onay.as_ref().is_some_and(|o| o.baslik.contains("doğrulanmadı")));
        assert_eq!(u.sihirbaz.unwrap().adim, Adim::Veritabani);
        let _ = u.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::TestsizDevam));
        assert!(u.onay.is_none());
        assert_eq!(u.sihirbaz.unwrap().adim, Adim::Eposta);
        // Geri dönülür, geçilen adıma göstergeyle gidilir.
        let _ = u.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::Geri));
        assert_eq!(u.sihirbaz.unwrap().adim, Adim::Veritabani);
        let _ = u.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::Git(Adim::Eposta)));
        assert_eq!(u.sihirbaz.unwrap().adim, Adim::Eposta);
        // Kapatınca normal arayüze döner; ayarlar kaydedilmemiş kalır.
        let _ = u.guncelle(Mesaj::Sihirbaz(SihirbazMesaji::Kapat));
        assert!(u.sihirbaz.is_none() && u.degisti());
    }
}
