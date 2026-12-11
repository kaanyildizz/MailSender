//! Veritabanı, E-posta ve Kurum sayfaları: düz ayar formları ve testleri.

use iced::{
    Alignment::Center,
    Length::{Fill, Shrink},
    Task,
    widget::{column, container, image, row, scrollable, text, text_input, toggler},
};

use super::{
    Mesaj, Uygulama, Yukleme,
    bilesen::{self, Oge, alan, etiket, kart},
    ikon,
    tema::{self, KALIN, Tur},
};
use crate::yapilandirma::{Guvenlik, Yapilandirma};

/// Ayar alanlarını değiştiren mesajlar.
#[derive(Debug, Clone)]
pub enum AyarMesaji {
    VtSunucu(String),
    VtPort(String),
    VtAd(String),
    VtKullanici(String),
    VtSifre(String),
    SmSunucu(String),
    SmPort(String),
    SmGuvenlik(Guvenlik),
    SmSertifika(bool),
    SmKimlik(bool),
    SmKullanici(String),
    SmSifre(String),
    SmGonderen(String),
    SmGonderenAd(String),
    SmTestAlici(String),
    SmAzamiMb(String),
    Bakanlik(String),
    Mudurluk(String),
    KurumAdi(String),
    UygulamaAdi(String),
    Aralik(String),
    TurAzami(String),
    Deneme(String),
}

impl AyarMesaji {
    pub fn veritabani_mi(&self) -> bool {
        matches!(self, Self::VtSunucu(_) | Self::VtPort(_) | Self::VtAd(_) | Self::VtKullanici(_) | Self::VtSifre(_))
    }

    pub fn smtp_mi(&self) -> bool {
        matches!(
            self,
            Self::SmSunucu(_)
                | Self::SmPort(_)
                | Self::SmGuvenlik(_)
                | Self::SmSertifika(_)
                | Self::SmKimlik(_)
                | Self::SmKullanici(_)
                | Self::SmSifre(_)
                | Self::SmGonderen(_)
                | Self::SmGonderenAd(_)
                | Self::SmAzamiMb(_)
        )
    }
}

/// Rakam dışını atar; sınırı aşan değer sınıra çekilir, boş 0 olur.
fn sayi(s: &str, azami: u64) -> u64 {
    let r: String = s.chars().filter(char::is_ascii_digit).take(12).collect();
    r.parse::<u64>().map(|n| n.min(azami)).unwrap_or(0)
}

/// 0 boş gösterilir (kullanıcı silip yeniden yazabilsin).
fn sayi_metni(n: impl Into<u64>) -> String {
    match n.into() {
        0 => String::new(),
        n => n.to_string(),
    }
}

/// Ayar alanlarını değiştirir (saf; test edilebilir).
pub fn ayari_duzenle(y: &mut Yapilandirma, m: AyarMesaji) {
    use AyarMesaji as M;
    match m {
        M::VtSunucu(s) => y.veritabani.sunucu = s,
        M::VtPort(s) => y.veritabani.port = sayi(&s, u16::MAX as u64) as u16,
        M::VtAd(s) => y.veritabani.veritabani = s,
        M::VtKullanici(s) => y.veritabani.kullanici = s,
        M::VtSifre(s) => y.veritabani.sifre = s,
        M::SmSunucu(s) => y.smtp.sunucu = s,
        M::SmPort(s) => y.smtp.port = sayi(&s, u16::MAX as u64) as u16,
        M::SmGuvenlik(g) => {
            // Port hâlâ önceki türün alışılmış portuysa yenisine geçer; elle girilmiş port korunur.
            if y.smtp.port == 0 || y.smtp.port == y.smtp.guvenlik.varsayilan_port() {
                y.smtp.port = g.varsayilan_port();
            }
            y.smtp.guvenlik = g;
        }
        M::SmSertifika(b) => y.smtp.sertifika_dogrula = b,
        M::SmKimlik(b) => y.smtp.kimlik_dogrulama = b,
        M::SmKullanici(s) => y.smtp.kullanici_adi = s,
        M::SmSifre(s) => y.smtp.sifre = s,
        M::SmGonderen(s) => y.smtp.gonderen_adres = s,
        M::SmGonderenAd(s) => y.smtp.gonderen_ad = s,
        M::SmTestAlici(s) => y.smtp.test_alicisi = s,
        M::SmAzamiMb(s) => y.smtp.azami_mail_mb = sayi(&s, 100) as u32,
        M::Bakanlik(s) => y.kurum.bakanlik_adi = s,
        M::Mudurluk(s) => y.kurum.mudurluk_adi = s,
        M::KurumAdi(s) => y.kurum.kurum_adi = s,
        M::UygulamaAdi(s) => y.kurum.uygulama_adi = s,
        M::Aralik(s) => y.servis.yoklama_araligi_sn = sayi(&s, 86_400),
        M::TurAzami(s) => y.servis.tur_basina_azami_mail = sayi(&s, 10_000) as u32,
        M::Deneme(s) => y.servis.azami_deneme = sayi(&s, 100) as u32,
    }
}

pub fn vt_eksikleri(y: &Yapilandirma) -> Vec<&'static str> {
    let v = &y.veritabani;
    let mut e = vec![];
    if v.sunucu.trim().is_empty() {
        e.push("Sunucu");
    }
    if v.port == 0 {
        e.push("Port");
    }
    if v.veritabani.trim().is_empty() {
        e.push("Veritabanı adı");
    }
    if v.kullanici.trim().is_empty() {
        e.push("Kullanıcı");
    }
    e
}

pub fn smtp_eksikleri(y: &Yapilandirma) -> Vec<&'static str> {
    let s = &y.smtp;
    let mut e = vec![];
    if s.sunucu.trim().is_empty() {
        e.push("Sunucu");
    }
    if s.port == 0 {
        e.push("Port");
    }
    if s.kimlik_dogrulama && s.kullanici_adi.trim().is_empty() {
        e.push("Kullanıcı adı");
    }
    if s.gonderen_adres.trim().is_empty() {
        e.push("Gönderen adresi");
    } else if crate::mail::adres(&s.gonderen_adres).is_err() {
        e.push("Gönderen adresi geçerli bir e-posta adresi olmalı");
    }
    if s.azami_mail_mb == 0 {
        e.push("Azami mail boyutu en az 1 MB olmalı");
    }
    e
}

pub fn servis_eksikleri(y: &Yapilandirma) -> Vec<&'static str> {
    let s = &y.servis;
    let mut e = vec![];
    if s.yoklama_araligi_sn < 5 {
        e.push("Kontrol aralığı en az 5 sn olmalı");
    }
    if s.tur_basina_azami_mail == 0 {
        e.push("Bir turda en fazla mail en az 1 olmalı");
    }
    if s.azami_deneme == 0 {
        e.push("En fazla deneme en az 1 olmalı");
    }
    e
}

/// Tek satırlık giriş kutusu.
fn girdi<'a>(yer_tutucu: &'a str, deger: &str, mesaj: impl Fn(String) -> AyarMesaji + 'a) -> text_input::TextInput<'a, Mesaj> {
    text_input(yer_tutucu, deger).on_input(move |s| Mesaj::Ayar(mesaj(s))).padding([8, 10]).size(14).style(tema::girdi)
}

fn anahtar<'a>(acik: bool, acik_yazi: &'a str, kapali_yazi: &'a str, mesaj: impl Fn(bool) -> AyarMesaji + 'a) -> Oge<'a, Mesaj> {
    container(
        toggler(acik)
            .label(if acik { acik_yazi } else { kapali_yazi })
            .size(20)
            .text_size(14)
            .spacing(10)
            .on_toggle(move |b| Mesaj::Ayar(mesaj(b)))
            .style(tema::anahtar),
    )
    .height(38)
    .center_y(38)
    .into()
}

/// Test sonucunun tek satırlık gösterimi.
fn sonuc<'a, T>(d: &'a Option<Yukleme<T>>, basari: impl Fn(&'a T) -> String) -> Oge<'a, Mesaj> {
    match d {
        None => bilesen::aciklama(""),
        Some(Yukleme::Yukleniyor) => bilesen::aciklama("Deneniyor…"),
        Some(Yukleme::Hazir(v)) => row![bilesen::ikon(ikon::ONAY, 16.0, tema::BASARI_KOYU), text(basari(v)).size(13).font(KALIN).color(tema::BASARI_KOYU)]
            .spacing(6)
            .align_y(Center)
            .into(),
        Some(Yukleme::Hata(e)) => text(e.as_str()).size(13).color(tema::HATA_KOYU).into(),
    }
}

/// Sayfa gövdesi: kaydırılabilir, ortalanmamış, en fazla 900 px.
pub fn sayfa<'a>(govde: iced::widget::Column<'a, Mesaj>) -> Oge<'a, Mesaj> {
    scrollable(container(govde.spacing(16)).padding(bilesen::ic_bosluk(20.0, 28.0, 28.0, 28.0)).max_width(900))
        .height(Fill)
        .width(Fill)
        .style(tema::kaydirma)
        .into()
}

pub fn eksik_seridi<'a>(eksikler: Vec<&'static str>) -> Option<Oge<'a, Mesaj>> {
    (!eksikler.is_empty()).then(|| bilesen::serit(Tur::Uyari, format!("Tamamlanması gerekenler: {}", eksikler.join(" · "))))
}

impl Uygulama {
    pub(super) fn ayar_guncelle(&mut self, m: AyarMesaji) -> Task<Mesaj> {
        if m.veritabani_mi() {
            self.vt_testi = None;
        }
        if m.smtp_mi() {
            self.smtp_testi = None;
        }
        ayari_duzenle(&mut self.yap, m);
        Task::none()
    }

    pub(super) fn vt_test_et(&mut self) -> Task<Mesaj> {
        self.vt_testi = Some(Yukleme::Yukleniyor);
        let yap = self.yap.clone();
        Task::perform(async move { crate::motor::vt_test(&yap).await.map_err(|e| format!("{e:#}")) }, Mesaj::VtTestGeldi)
    }

    pub(super) fn smtp_test_et(&mut self) -> Task<Mesaj> {
        let alici = self.yap.smtp.test_alicisi.trim().to_string();
        if alici.is_empty() {
            self.bildir(Tur::Uyari, "Önce test maillerinin gideceği adresi yazın.");
            return Task::none();
        }
        self.smtp_testi = Some(Yukleme::Yukleniyor);
        let yap = self.yap.clone();
        Task::perform(
            async move { crate::motor::smtp_test(&yap, &alici).await.map(|()| alici).map_err(|e| format!("{e:#}")) },
            Mesaj::SmtpTestGeldi,
        )
    }

    /// Dosya seçtirir ve logoyu programın klasörüne logo.<uzantı> olarak kopyalar.
    pub(super) fn logo_sec(&mut self) -> Task<Mesaj> {
        Task::perform(
            async {
                let Some(dosya) = rfd::AsyncFileDialog::new()
                    .set_title("Logo seçin")
                    .add_filter("Resim (png, jpg)", &["png", "jpg", "jpeg"])
                    .pick_file()
                    .await
                else {
                    return None;
                };
                Some(logoyu_kopyala(dosya.path()).map_err(|e| format!("{e:#}")))
            },
            Mesaj::LogoGeldi,
        )
    }

    /// Kurum sayfasında gösterilen logo önizlemesini yeniler.
    pub(super) fn logo_onizlemesini_yenile(&mut self) {
        let ad = self.yap.kurum.logo_dosyasi.trim().to_string();
        let tutamac = (!ad.is_empty())
            .then(|| crate::exe_dizini().ok().and_then(|d| std::fs::read(d.join(&ad)).ok()))
            .flatten()
            .map(image::Handle::from_bytes);
        self.logo_onizleme = Some((ad, tutamac));
    }

    pub(super) fn veritabani_sayfasi(&self) -> Oge<'_, Mesaj> {
        let v = &self.yap.veritabani;
        let mut govde = column![];
        if let Some(s) = eksik_seridi(vt_eksikleri(&self.yap)) {
            govde = govde.push(s);
        }
        let baglanti = column![
            row![
                alan("Sunucu", Some("Veritabanı sunucusunun IP adresi veya adı."), girdi("Ör. 10.0.0.5", &v.sunucu, AyarMesaji::VtSunucu)),
                container(alan("Port", None, girdi("5432", &sayi_metni(v.port), AyarMesaji::VtPort))).width(140),
            ]
            .spacing(16),
            alan("Veritabanı adı", None, girdi("Ör. kurum_db", &v.veritabani, AyarMesaji::VtAd)),
            row![
                alan(
                    "Kullanıcı",
                    Some("Sadece mail üretilecek tablo ve view'lerde SELECT yetkisi olan ayrı bir kullanıcı önerilir. Uygulama bu kullanıcıyla hiçbir tabloya yazmaz."),
                    girdi("Ör. mailsender_okur", &v.kullanici, AyarMesaji::VtKullanici)
                ),
                alan(
                    "Şifre",
                    Some("Ayar dosyasında bu bilgisayara özel şifrelenmiş olarak saklanır; başka bir bilgisayarda çözülemez."),
                    girdi("", &v.sifre, AyarMesaji::VtSifre).secure(true)
                ),
            ]
            .spacing(16),
        ]
        .spacing(14);
        let deneniyor = matches!(self.vt_testi, Some(Yukleme::Yukleniyor));
        let test = row![
            bilesen::ikincil_dugme(
                if deneniyor { "Bağlanılıyor…" } else { "Bağlantıyı test et" },
                Some(ikon::VERITABANI),
                (!deneniyor).then_some(Mesaj::VtTest)
            ),
            container(sonuc(&self.vt_testi, |(kullanici, _, n)| format!("Bağlantı başarılı. Kullanıcı: {kullanici} · {n} tablo/view görülebiliyor"))).width(Fill),
        ]
        .spacing(14)
        .align_y(Center);
        let mut test_kolonu = column![test].spacing(12);
        if let Some(Yukleme::Hazir((_, true, _))) = &self.vt_testi {
            test_kolonu = test_kolonu.push(bilesen::serit(
                Tur::Uyari,
                "Bu kullanıcı süper kullanıcı (superuser). Uygulama yalnızca okuma yapsa da, sadece gerekli tablolarda SELECT yetkisi olan ayrı bir kullanıcı kullanmanız önerilir.",
            ));
        }
        govde = govde
            .push(kart("Bağlantı", Some("Kurumun PostgreSQL veritabanı."), None, baglanti))
            .push(kart("Test", None, None, test_kolonu))
            .push(bilesen::serit(
                Tur::Bilgi,
                "Uygulama bu veritabanında yalnızca okuma yapar: her sorgu salt okunur bir işlem içinde çalışır, koşul değerleri sorguya parametre olarak gönderilir. Gönderim kayıtları programın kendi klasöründe tutulur.",
            ));
        sayfa(govde)
    }

    pub(super) fn eposta_sayfasi(&self) -> Oge<'_, Mesaj> {
        let s = &self.yap.smtp;
        let mut govde = column![];
        if let Some(e) = eksik_seridi(smtp_eksikleri(&self.yap)) {
            govde = govde.push(e);
        }

        let mut sunucu = column![
            row![
                alan("Sunucu", Some("Kurumun mail (SMTP) sunucusu veya relay adresi."), girdi("Ör. mail.kurum.gov.tr", &s.sunucu, AyarMesaji::SmSunucu)),
                container(alan("Port", None, girdi("25", &sayi_metni(s.port), AyarMesaji::SmPort))).width(140),
            ]
            .spacing(16),
            column![
                etiket(
                    "Bağlantı güvenliği",
                    Some("Şifrelemesiz: genelde 25 numaralı port, iç ağdaki relay. STARTTLS: genelde 587. SSL/TLS: genelde 465. Seçince port alışılmış değerine geçer.")
                ),
                bilesen::segment(
                    &Guvenlik::HEPSI.map(|g| (g, g.etiket())),
                    s.guvenlik,
                    |g| Mesaj::Ayar(AyarMesaji::SmGuvenlik(g))
                ),
            ]
            .spacing(6),
        ]
        .spacing(14);
        if s.guvenlik != Guvenlik::Yok {
            sunucu = sunucu.push(
                column![
                    etiket(
                        "Sertifika denetimi",
                        Some("Kurum içi sunucularda kendinden imzalı sertifika kullanılıyorsa bağlantı kurulamayabilir. Bu durumda denetimi kapatabilirsiniz; bağlantı yine şifreli olur.")
                    ),
                    anahtar(s.sertifika_dogrula, "Sertifika denetleniyor", "Sertifika denetlenmiyor", AyarMesaji::SmSertifika),
                ]
                .spacing(6),
            );
        }

        let mut kimlik = column![bilesen::segment(
            &[(false, "İzinli relay (kullanıcı adı yok)"), (true, "Kullanıcı adı ve şifre")],
            s.kimlik_dogrulama,
            |b| Mesaj::Ayar(AyarMesaji::SmKimlik(b))
        )]
        .spacing(14);
        if s.kimlik_dogrulama {
            kimlik = kimlik.push(
                row![
                    alan("Kullanıcı adı", None, girdi("Ör. mailsender@kurum.gov.tr", &s.kullanici_adi, AyarMesaji::SmKullanici)),
                    alan(
                        "Şifre",
                        Some("Ayar dosyasında bu bilgisayara özel şifrelenmiş olarak saklanır."),
                        girdi("", &s.sifre, AyarMesaji::SmSifre).secure(true)
                    ),
                ]
                .spacing(16),
            );
        } else {
            kimlik = kimlik.push(bilesen::aciklama(
                "Sunucu bu bilgisayarın IP adresine gönderim izni veriyorsa kullanıcı adı ve şifre gönderilmez.",
            ));
        }

        let gonderen = column![
            row![
                alan(
                    "Gönderen adresi",
                    Some("Maillerin kimden gittiği. Relay'in bu adrese izin vermesi gerekir."),
                    girdi("Ör. bilgilendirme@kurum.gov.tr", &s.gonderen_adres, AyarMesaji::SmGonderen)
                ),
                alan("Gönderen adı", Some("Alıcının gelen kutusunda görünen ad. Boşsa sadece adres görünür."), girdi("Ör. Taşınmaz Takip", &s.gonderen_ad, AyarMesaji::SmGonderenAd)),
            ]
            .spacing(16),
            container(alan(
                "Azami mail boyutu (MB)",
                Some("Ekler dahil bir mailin en büyük boyutu. Uzun listelerin Excel ve PDF ekleri bu sınırı aşmayacak şekilde hazırlanır. Kurumun mail sunucusunun kabul ettiği sınırdan büyük olmamalı (çoğunda 10–25 MB)."),
                girdi("20", &sayi_metni(s.azami_mail_mb), AyarMesaji::SmAzamiMb)
            ))
            .width(300),
        ]
        .spacing(14);

        let deneniyor = matches!(self.smtp_testi, Some(Yukleme::Yukleniyor));
        let test = row![
            container(alan(
                "Test adresi",
                Some("Test maili ve Mailler sayfasındaki \"Örnek mail gönder\" düğmesi bu adrese gönderir."),
                girdi("Ör. adiniz@kurum.gov.tr", &s.test_alicisi, AyarMesaji::SmTestAlici)
            ))
            .width(360),
            column![
                bilesen::bosluk(19.0),
                bilesen::ikincil_dugme(
                    if deneniyor { "Gönderiliyor…" } else { "Test maili gönder" },
                    Some(ikon::GONDER),
                    (!deneniyor).then_some(Mesaj::SmtpTest)
                )
            ],
            column![bilesen::bosluk(27.0), sonuc(&self.smtp_testi, |a| format!("Test maili {a} adresine gönderildi."))].width(Fill),
        ]
        .spacing(14);

        govde = govde
            .push(kart("Sunucu", None, None, sunucu))
            .push(kart("Kimlik doğrulama", None, None, kimlik))
            .push(kart("Gönderen", None, None, gonderen))
            .push(kart("Test", Some("Kaydetmeden önce ayarları deneyebilirsiniz."), None, test));
        sayfa(govde)
    }

    pub(super) fn kurum_sayfasi(&self) -> Oge<'_, Mesaj> {
        let k = &self.yap.kurum;
        let bilgiler = column![
            alan("Bakanlık", None, girdi("Ör. Çevre, Şehircilik ve İklim Değişikliği Bakanlığı", &k.bakanlik_adi, AyarMesaji::Bakanlik)),
            alan("Müdürlük / daire", None, girdi("Ör. Bilgi İşlem Dairesi Başkanlığı", &k.mudurluk_adi, AyarMesaji::Mudurluk)),
            alan("Kurum / birim", None, girdi("Ör. Ankara İl Müdürlüğü", &k.kurum_adi, AyarMesaji::KurumAdi)),
            alan(
                "Uygulama adı",
                Some("Mailin üst bilgisinde ve alt bilgideki \"Bu e-posta … tarafından gönderilmektedir\" cümlesinde geçer. Boşsa MailSender yazılır."),
                girdi("Ör. Taşınmaz Takip", &k.uygulama_adi, AyarMesaji::UygulamaAdi)
            ),
        ]
        .spacing(14);

        let onizleme: Oge<'_, Mesaj> = match &self.logo_onizleme {
            Some((ad, Some(h))) if *ad == k.logo_dosyasi.trim() => image(h.clone()).height(72).width(Shrink).into(),
            _ if k.logo_dosyasi.trim().is_empty() => container(bilesen::ikon(ikon::KURUM, 28.0, tema::CIZGI_KOYU)).center(72).into(),
            _ => container(text("Dosya bulunamadı").size(12).color(tema::HATA_KOYU)).center_y(72).into(),
        };
        let mut dugmeler = row![bilesen::ikincil_dugme("Logo seç", Some(ikon::KLASOR), Some(Mesaj::LogoSec))].spacing(10);
        if !k.logo_dosyasi.trim().is_empty() {
            dugmeler = dugmeler.push(bilesen::metin_dugme("Kaldır", None, Some(Mesaj::LogoKaldir)));
        }
        let logo = row![
            container(onizleme).padding(8).style(tema::kart_ici),
            column![
                dugmeler,
                bilesen::aciklama(if k.logo_dosyasi.trim().is_empty() {
                    "Logo yok; mailler logosuz gönderilir. PNG veya JPG, en fazla 200 px yükseklik önerilir.".to_string()
                } else {
                    format!("{} (programın klasöründe)", k.logo_dosyasi.trim())
                }),
            ]
            .spacing(8),
        ]
        .spacing(16)
        .align_y(Center);

        let govde = column![
            kart("Kurum bilgileri", Some("Mailin üst bilgisinde, PDF ve Excel eklerinde görünür. Boş bırakılan satırlar gösterilmez."), None, bilgiler),
            kart(
                "Logo",
                None,
                Some(bilesen::soru("Seçilen dosya programın klasörüne logo.png veya logo.jpg olarak hemen kopyalanır; varsa eskisinin üzerine yazılır. Mail ve PDF'te bu kopya kullanılır.")),
                logo
            ),
        ];
        sayfa(govde)
    }
}

/// Logoyu programın klasörüne kopyalar; dosya adını döner.
fn logoyu_kopyala(kaynak: &std::path::Path) -> anyhow::Result<String> {
    use anyhow::Context;
    let uzanti = kaynak
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| ["png", "jpg", "jpeg"].contains(&e.as_str()))
        .context("Logo PNG veya JPG olmalı")?;
    let boyut = std::fs::metadata(kaynak).context("Dosya okunamadı")?.len();
    anyhow::ensure!(boyut <= 2 * 1024 * 1024, "Logo dosyası 2 MB'tan küçük olmalı (her maile eklenir)");
    let ad = if uzanti == "png" { "logo.png" } else { "logo.jpg" };
    let hedef = crate::exe_dizini()?.join(ad);
    if kaynak != hedef {
        std::fs::copy(kaynak, &hedef).with_context(|| format!("Logo kopyalanamadı: {}", hedef.display()))?;
    }
    Ok(ad.to_string())
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn ayar_duzenleme() {
        let mut y = Yapilandirma::default();
        ayari_duzenle(&mut y, AyarMesaji::VtPort("99999".into()));
        assert_eq!(y.veritabani.port, 65535);
        ayari_duzenle(&mut y, AyarMesaji::VtPort("54a32".into()));
        assert_eq!(y.veritabani.port, 5432);
        ayari_duzenle(&mut y, AyarMesaji::VtPort(String::new()));
        assert_eq!(y.veritabani.port, 0);
        assert_eq!(sayi_metni(y.veritabani.port), "");

        // Alışılmış port türle birlikte değişir, elle girilen korunur.
        assert_eq!(y.smtp.port, 25);
        ayari_duzenle(&mut y, AyarMesaji::SmGuvenlik(Guvenlik::Starttls));
        assert_eq!(y.smtp.port, 587);
        ayari_duzenle(&mut y, AyarMesaji::SmPort("2525".into()));
        ayari_duzenle(&mut y, AyarMesaji::SmGuvenlik(Guvenlik::Tls));
        assert_eq!((y.smtp.port, y.smtp.guvenlik), (2525, Guvenlik::Tls));

        ayari_duzenle(&mut y, AyarMesaji::SmAzamiMb("500".into()));
        assert_eq!(y.smtp.azami_mail_mb, 100);
        ayari_duzenle(&mut y, AyarMesaji::SmAzamiMb("0".into()));
        assert!(smtp_eksikleri(&y).iter().any(|e| e.contains("1 MB")));

        ayari_duzenle(&mut y, AyarMesaji::SmKimlik(true));
        assert!(smtp_eksikleri(&y).contains(&"Kullanıcı adı"));
        ayari_duzenle(&mut y, AyarMesaji::SmGonderen("yanlis adres".into()));
        assert!(smtp_eksikleri(&y).iter().any(|e| e.contains("geçerli")));

        assert!(servis_eksikleri(&y).is_empty());
        ayari_duzenle(&mut y, AyarMesaji::Aralik("3".into()));
        ayari_duzenle(&mut y, AyarMesaji::Deneme(String::new()));
        assert_eq!(servis_eksikleri(&y).len(), 2);

        assert!(AyarMesaji::VtSifre(String::new()).veritabani_mi());
        assert!(!AyarMesaji::SmTestAlici(String::new()).smtp_mi());
    }
}
