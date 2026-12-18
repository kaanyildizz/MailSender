//! SMTP gönderimi.
//!
//! İki tür sunucu desteklenir:
//! - İzinli relay: kimlik doğrulama yok; sunucu, IP adresine göre izin verir
//!   (genellikle port 25, şifrelemesiz veya STARTTLS).
//! - Kimlik doğrulamalı SMTP: kullanıcı adı ve şifre (AUTH PLAIN/LOGIN),
//!   genellikle 587 STARTTLS veya 465 SSL/TLS.
//!
//! Kurum içi sunucularda kendinden imzalı sertifika olabilir; bunun için
//! sertifika denetimi kapatılabilir.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Attachment, Mailbox, MultiPart, SinglePart, header::ContentType},
    transport::smtp::{
        authentication::{Credentials, Mechanism},
        client::{Tls, TlsParameters},
    },
};

use crate::{
    sablon::{Icerik, LOGO_CID},
    yapilandirma::{Guvenlik, Kurum, Smtp},
};

#[derive(Debug)]
pub enum GonderimHatasi {
    /// Bu mail için tekrar denemek işe yaramaz (geçersiz alıcı, 5xx ret vb.).
    Kalici(String),
    /// Sunucu bu mail için geçici ret verdi (4xx). Daha sonra tekrar denenir.
    Gecici(String),
    /// Sunucu düzeyinde sorun: ulaşılamadı, TLS, kimlik doğrulama, 421 vb.
    /// Mailin kendisiyle ilgisi yok; deneme sayılmaz, kalan mailler de bekletilir.
    Sunucu(String),
}

impl std::fmt::Display for GonderimHatasi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Kalici(m) => write!(f, "kalıcı hata: {m}"),
            Self::Gecici(m) => write!(f, "geçici hata: {m}"),
            Self::Sunucu(m) => write!(f, "SMTP sunucusu: {m}"),
        }
    }
}

/// lettre hatasını sınıflar ve kullanıcıya anlaşılır bir açıklama ekler.
fn sinifla(e: lettre::transport::smtp::Error) -> GonderimHatasi {
    let kod = e.status().map(|c| c.to_string().parse::<u16>().unwrap_or(0));
    let mut metin = e.to_string();
    // TLS hatası işletim sisteminin dilinde gelir (ör. Türkçe); türüne bakılır.
    let tls_hatasi = e.is_tls() || {
        let mut k: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(&e);
        let mut var = false;
        while let Some(x) = k {
            if x.downcast_ref::<native_tls::Error>().is_some() {
                var = true;
                break;
            }
            k = x.source();
        }
        var
    };
    if metin.contains("No compatible authentication mechanism") {
        metin = "Sunucu bu bağlantıda kimlik doğrulamayı kabul etmiyor. Güvenlik türünü STARTTLS veya SSL/TLS yapın \
                 ya da sunucu izinli relay ise kimlik doğrulamayı kapatın."
            .into();
    } else if kod == Some(535) {
        metin = format!("Kullanıcı adı veya şifre hatalı ({metin})");
    } else if kod == Some(530) {
        metin = format!("Sunucu kimlik doğrulama istiyor; kullanıcı adı ve şifre girin ({metin})");
    } else if tls_hatasi || metin.to_ascii_lowercase().contains("certificate") {
        metin = format!(
            "TLS/sertifika hatası. Kurum içi sunucuda kendinden imzalı sertifika varsa \
             'Sertifikayı doğrula' seçeneğini kapatın ({metin})"
        );
    }
    match kod {
        // Bağlantı, oturum veya kimlik doğrulama düzeyindeki yanıtlar.
        Some(421 | 454 | 530 | 534 | 535 | 538) => GonderimHatasi::Sunucu(metin),
        _ if e.is_permanent() => GonderimHatasi::Kalici(metin),
        _ if e.is_transient() => GonderimHatasi::Gecici(metin),
        // Yanıt kodu yok: bağlanamadı, zaman aşımı, TLS, istemci hatası.
        _ => GonderimHatasi::Sunucu(metin),
    }
}

pub struct Logo {
    veri: Vec<u8>,
    tur: ContentType,
}

impl Logo {
    pub fn veri(&self) -> &[u8] {
        &self.veri
    }

    /// Resmin piksel boyutu (genişlik, yükseklik). Outlook resmi yalnızca
    /// HTML'deki width/height özniteliklerine göre çizer; ikisi birden
    /// verilmezse logo gerilir. PNG, JPEG ve GIF başlığından okunur.
    pub fn boyut(&self) -> Option<(u32, u32)> {
        resim_boyutu(&self.veri)
    }

    /// Testler için: verilen PNG verisiyle logo.
    #[cfg(test)]
    pub fn deneme_png(veri: Vec<u8>) -> Self {
        Self { veri, tur: ContentType::parse("image/png").expect("tür") }
    }

    /// PDF'e gömülebilen tür: "png" veya "jpeg".
    pub fn pdf_turu(&self) -> Option<&'static str> {
        if self.tur == ContentType::parse("image/png").ok()? {
            Some("png")
        } else if self.tur == ContentType::parse("image/jpeg").ok()? {
            Some("jpeg")
        } else {
            None
        }
    }
}

/// PNG, JPEG veya GIF dosyasının piksel boyutu.
pub fn resim_boyutu(v: &[u8]) -> Option<(u32, u32)> {
    let be16 = |i: usize| -> Option<u32> { Some(u16::from_be_bytes([*v.get(i)?, *v.get(i + 1)?]) as u32) };
    let boyut = |w: u32, h: u32| (w > 0 && h > 0).then_some((w, h));
    if v.starts_with(b"\x89PNG\r\n\x1a\n") {
        let w = u32::from_be_bytes(v.get(16..20)?.try_into().ok()?);
        let h = u32::from_be_bytes(v.get(20..24)?.try_into().ok()?);
        return boyut(w, h);
    }
    if v.starts_with(b"GIF8") {
        let w = u16::from_le_bytes([*v.get(6)?, *v.get(7)?]) as u32;
        let h = u16::from_le_bytes([*v.get(8)?, *v.get(9)?]) as u32;
        return boyut(w, h);
    }
    if v.starts_with(&[0xFF, 0xD8]) {
        // JPEG: SOFn işaretçisine kadar bölümleri atla.
        let mut i = 2;
        while i + 9 < v.len() {
            if v[i] != 0xFF {
                i += 1;
                continue;
            }
            let isaret = v[i + 1];
            if isaret == 0xFF {
                i += 1;
                continue;
            }
            let uzunluk = be16(i + 2)? as usize;
            if matches!(isaret, 0xC0..=0xCF) && !matches!(isaret, 0xC4 | 0xC8 | 0xCC) {
                return boyut(be16(i + 7)?, be16(i + 5)?);
            }
            i += 2 + uzunluk;
        }
    }
    None
}

/// Saklanan logonun en büyük piksel boyutu. Mailde 64 px yükseklikte
/// gösterilir; yüksek çözünürlüklü ekranlarda keskin kalsın diye 3 katı saklanır.
const LOGO_PIKSEL_YUKSEKLIK: u32 = 192;
const LOGO_PIKSEL_GENISLIK: u32 = 960;

/// Çözülmeden reddedilen resim boyutu: küçük bir dosya devasa bir resme
/// açılıp belleği tüketmesin (logo için fazlasıyla yeterli).
const LOGO_AZAMI_KENAR: u32 = 12_000;
const LOGO_AZAMI_PIKSEL: u64 = 40_000_000;
/// Logo dosyasının en büyük boyutu (arayüzde seçerken ve servis okurken).
pub const LOGO_AZAMI_BAYT: u64 = 20 * 1024 * 1024;

/// Logo resmini maile uygun hale getirir; (veri, MIME türü) döner.
///
/// Biçim uzantıdan değil içerikten anlaşılır: tarayıcıdan "farklı kaydet" ile
/// alınan `.png` dosyaları çoğu zaman WebP'dir ve Outlook WebP göstermez
/// ("Bağlantılı resim görüntülenemiyor"), PDF'e de gömülemez. Resim her zaman
/// baştan sona çözülür: yarıda kesilmiş veya bozuk dosya hata verir, maile
/// bozuk resim konmaz. Uygun boyuttaki sıradan (8 bit, döndürülmemiş) PNG ve
/// JPEG olduğu gibi kalır; diğer biçimler (WebP, GIF, BMP, ICO, TIFF), büyük
/// resimler, 16 bit veya CMYK resimler ve EXIF'te döndürülmüş fotoğraflar
/// (Outlook EXIF yönüne bakmaz) düzeltilip küçültülerek PNG yapılır.
pub fn logoyu_hazirla(veri: &[u8]) -> Result<(Vec<u8>, &'static str)> {
    use image::{ExtendedColorType as Renk, ImageDecoder, ImageFormat, metadata::Orientation};
    const OKUNAMADI: &str = "Resim okunamadı; PNG, JPG, WebP, GIF veya BMP dosyası seçin";
    let boyut_denetimi = |w: u32, h: u32| -> Result<()> {
        if w > LOGO_AZAMI_KENAR || h > LOGO_AZAMI_KENAR || u64::from(w) * u64::from(h) > LOGO_AZAMI_PIKSEL {
            bail!("Resim çok büyük ({w} × {h} piksel); logo için daha küçük bir resim seçin");
        }
        Ok(())
    };
    // Başlıktan okunabiliyorsa çözücü kurulmadan önce.
    if let Some((w, h)) = resim_boyutu(veri) {
        boyut_denetimi(w, h)?;
    }
    let mut okuyucu = image::ImageReader::new(std::io::Cursor::new(veri)).with_guessed_format().context(OKUNAMADI)?;
    let bicim = okuyucu.format();
    let mut sinir = image::Limits::default();
    sinir.max_alloc = Some(256 * 1024 * 1024);
    okuyucu.limits(sinir);
    let mut cozucu = okuyucu.into_decoder().context(OKUNAMADI)?;
    let (w, h) = cozucu.dimensions();
    boyut_denetimi(w, h)?;
    let yon = cozucu.orientation().unwrap_or(Orientation::NoTransforms);
    let ozgun_renk = cozucu.original_color_type();
    let mut resim = image::DynamicImage::from_decoder(cozucu).context(OKUNAMADI)?;

    let tur = match bicim {
        Some(ImageFormat::Png) => Some("image/png"),
        // Çözücü yarım JPEG'i hata vermeden açabilir; bitiş işareti yoksa yeniden kodlanır.
        Some(ImageFormat::Jpeg) if veri.trim_ascii_end().ends_with(&[0xFF, 0xD9]) => Some("image/jpeg"),
        _ => None,
    };
    let siradan = matches!(ozgun_renk, Renk::L8 | Renk::La8 | Renk::Rgb8 | Renk::Rgba8) && yon == Orientation::NoTransforms;
    if let Some(t) = tur
        && siradan
        && h <= LOGO_PIKSEL_YUKSEKLIK
        && w <= LOGO_PIKSEL_GENISLIK
        && veri.len() <= 512 * 1024
    {
        return Ok((veri.to_vec(), t));
    }
    resim.apply_orientation(yon);
    let resim = if resim.height() > LOGO_PIKSEL_YUKSEKLIK || resim.width() > LOGO_PIKSEL_GENISLIK {
        resim.resize(LOGO_PIKSEL_GENISLIK, LOGO_PIKSEL_YUKSEKLIK, image::imageops::FilterType::Lanczos3)
    } else {
        resim
    };
    // 8 bit RGB/RGBA: her mail programı ve PDF gösterir.
    let resim = if resim.color().has_alpha() {
        image::DynamicImage::ImageRgba8(resim.to_rgba8())
    } else {
        image::DynamicImage::ImageRgb8(resim.to_rgb8())
    };
    let mut cikti = std::io::Cursor::new(Vec::new());
    resim.write_to(&mut cikti, image::ImageFormat::Png).context("Logo PNG'ye dönüştürülemedi")?;
    Ok((cikti.into_inner(), "image/png"))
}

/// Kurum logosunu exe dizininden okur ve maile uygun hale getirir
/// (bkz. [`logoyu_hazirla`]). Dosya yoksa veya resim okunamıyorsa None:
/// mail bozuk resimle değil logosuz gider.
pub fn logo_yukle(kurum: &Kurum) -> Option<Logo> {
    let ad = kurum.logo_dosyasi.trim();
    if ad.is_empty() {
        return None;
    }
    let yol = crate::exe_dizini().ok()?.join(ad);
    if std::fs::metadata(&yol).is_ok_and(|m| m.len() > LOGO_AZAMI_BAYT) {
        tracing::warn!("Logo dosyası çok büyük, mail logosuz gönderilecek ({}): en fazla {} MB olabilir", yol.display(), LOGO_AZAMI_BAYT / (1024 * 1024));
        return None;
    }
    let veri = match std::fs::read(&yol) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("Logo okunamadı ({}): {e}", yol.display());
            return None;
        }
    };
    match logoyu_hazirla(&veri) {
        Ok((veri, tur)) => Some(Logo { veri, tur: ContentType::parse(tur).ok()? }),
        Err(e) => {
            tracing::warn!("Logo kullanılamıyor, mail logosuz gönderilecek ({}): {e:#}", yol.display());
            None
        }
    }
}

pub struct Gonderici {
    tasiyici: AsyncSmtpTransport<Tokio1Executor>,
    gonderen: Mailbox,
}

pub fn adres(s: &str) -> Result<Mailbox> {
    s.trim().parse::<Mailbox>().map_err(|e| anyhow::anyhow!("Geçersiz e-posta adresi '{}': {e}", s.trim()))
}

impl Gonderici {
    pub fn yeni(s: &Smtp) -> Result<Self> {
        let sunucu = s.sunucu.trim();
        if sunucu.is_empty() {
            bail!("SMTP sunucusu girilmemiş");
        }
        let tls_param = || -> Result<TlsParameters> {
            TlsParameters::builder(sunucu.to_string())
                .dangerous_accept_invalid_certs(!s.sertifika_dogrula)
                .dangerous_accept_invalid_hostnames(!s.sertifika_dogrula)
                .build_native()
                .context("TLS ayarı kurulamadı")
        };
        let tls = match s.guvenlik {
            Guvenlik::Yok => Tls::None,
            Guvenlik::Starttls => Tls::Required(tls_param()?),
            Guvenlik::Tls => Tls::Wrapper(tls_param()?),
        };
        let mut kurucu = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(sunucu)
            .port(s.port)
            .tls(tls)
            .timeout(Some(Duration::from_secs(30)));
        if s.kimlik_dogrulama {
            if s.kullanici_adi.trim().is_empty() {
                bail!("Kimlik doğrulama açık ama kullanıcı adı girilmemiş");
            }
            kurucu = kurucu
                .credentials(Credentials::new(s.kullanici_adi.trim().to_string(), s.sifre.clone()))
                .authentication(vec![Mechanism::Plain, Mechanism::Login]);
        }
        let gonderen_adres = adres(&s.gonderen_adres).context("Gönderen adres")?;
        let gonderen = Mailbox::new(
            (!s.gonderen_ad.trim().is_empty()).then(|| s.gonderen_ad.trim().to_string()),
            gonderen_adres.email,
        );
        Ok(Self { tasiyici: kurucu.build(), gonderen })
    }

    pub async fn gonder(
        &self,
        kime: &[Mailbox],
        bilgi: &[Mailbox],
        icerik: &Icerik,
        logo: Option<&Logo>,
    ) -> Result<(), GonderimHatasi> {
        if kime.is_empty() && bilgi.is_empty() {
            return Err(GonderimHatasi::Kalici("alıcı yok".into()));
        }
        let mut b = Message::builder().from(self.gonderen.clone()).subject(icerik.konu.clone());
        for a in kime {
            b = b.to(a.clone());
        }
        for a in bilgi {
            b = b.cc(a.clone());
        }
        let html_kismi = match logo {
            Some(l) => MultiPart::related()
                .singlepart(SinglePart::html(icerik.html.clone()))
                .singlepart(Attachment::new_inline(LOGO_CID.to_string()).body(l.veri.clone(), l.tur.clone())),
            None => MultiPart::related().singlepart(SinglePart::html(icerik.html.clone())),
        };
        let govde = MultiPart::alternative().singlepart(SinglePart::plain(icerik.metin.clone())).multipart(html_kismi);
        let govde = if icerik.ekler.is_empty() {
            govde
        } else {
            let mut m = MultiPart::mixed().multipart(govde);
            for ek in &icerik.ekler {
                m = m.singlepart(
                    Attachment::new(ek.ad.clone()).body(ek.veri.clone(), ContentType::parse(ek.tur).expect("geçerli tür")),
                );
            }
            m
        };
        let mesaj = b.multipart(govde).map_err(|e| GonderimHatasi::Kalici(format!("mesaj oluşturulamadı: {e}")))?;
        self.tasiyici.send(mesaj).await.map(|_| ()).map_err(sinifla)
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn kodla(r: &image::DynamicImage, bicim: image::ImageFormat) -> Vec<u8> {
        let mut c = std::io::Cursor::new(Vec::new());
        r.write_to(&mut c, bicim).expect("kodlama");
        c.into_inner()
    }

    #[test]
    fn logo_maile_uygun_hale_gelir() {
        let rgba = image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(300, 120, |x, y| image::Rgba([x as u8, y as u8, 90, 255])));
        // .png uzantılı ama içi WebP olan dosya (tarayıcıdan "farklı kaydet"): PNG'ye çevrilir.
        let webp = kodla(&rgba, image::ImageFormat::WebP);
        assert!(webp.starts_with(b"RIFF"));
        let (v, tur) = logoyu_hazirla(&webp).expect("webp");
        assert_eq!(tur, "image/png");
        assert!(v.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(resim_boyutu(&v), Some((300, 120)));
        // GIF ve BMP de PNG olur.
        for b in [image::ImageFormat::Gif, image::ImageFormat::Bmp] {
            let (v, tur) = logoyu_hazirla(&kodla(&rgba, b)).expect("dönüşüm");
            assert!(tur == "image/png" && v.starts_with(b"\x89PNG"), "{b:?}");
        }
        // Uygun boyuttaki PNG ve JPEG olduğu gibi kalır.
        let png = kodla(&rgba, image::ImageFormat::Png);
        assert_eq!(logoyu_hazirla(&png).expect("png"), (png.clone(), "image/png"));
        let jpg = kodla(&image::DynamicImage::ImageRgb8(rgba.to_rgb8()), image::ImageFormat::Jpeg);
        assert_eq!(logoyu_hazirla(&jpg).expect("jpg"), (jpg.clone(), "image/jpeg"));
        // Büyük resim oranı korunarak küçültülür.
        let buyuk = image::DynamicImage::ImageRgb8(image::RgbImage::new(2000, 800));
        let (v, _) = logoyu_hazirla(&kodla(&buyuk, image::ImageFormat::Png)).expect("büyük");
        assert_eq!(resim_boyutu(&v), Some((480, 192)));
        // Resim olmayan dosya reddedilir.
        assert!(logoyu_hazirla(b"merhaba").is_err());
    }

    /// EXIF yön bilgisi (APP1) eklenmiş JPEG.
    fn exifli_jpeg(jpg: &[u8], yon: u16) -> Vec<u8> {
        let mut tiff = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        tiff.extend_from_slice(&yon.to_le_bytes());
        tiff.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE1];
        v.extend_from_slice(&((tiff.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(&tiff);
        v.extend_from_slice(&jpg[2..]);
        v
    }

    #[test]
    fn logo_bozuk_dev_ve_dondurulmus() {
        let rgb = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(300, 120, |x, y| image::Rgb([x as u8, y as u8, 90])));
        // Başlığı sağlam ama yarıda kesilmiş PNG: maile bozuk resim konmaz.
        let png = kodla(&rgb, image::ImageFormat::Png);
        assert!(logoyu_hazirla(&png[..png.len() / 2]).is_err(), "kesik PNG reddedilmeli");
        let jpg = kodla(&rgb, image::ImageFormat::Jpeg);
        let kesik = &jpg[..jpg.len() / 3];
        assert!(!logoyu_hazirla(kesik).is_ok_and(|(v, _)| v == kesik), "kesik JPEG olduğu gibi kullanılmamalı");
        // Küçük dosya, devasa piksel boyutu: çözülmeden reddedilir.
        let mut dev = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        dev.extend_from_slice(&60_000u32.to_be_bytes());
        dev.extend_from_slice(&60_000u32.to_be_bytes());
        dev.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
        let hata = format!("{:#}", logoyu_hazirla(&dev).unwrap_err());
        assert!(hata.contains("piksel"), "{hata}");
        // EXIF'te 90° döndürülmüş JPEG: Outlook EXIF'e bakmaz; resim döndürülüp kaydedilir.
        let (v, tur) = logoyu_hazirla(&exifli_jpeg(&jpg, 6)).expect("exif");
        assert_eq!((tur, resim_boyutu(&v)), ("image/png", Some((77, 192))), "döndürülür (120 × 300), sonra 192 piksel yüksekliğe iner");
        // Yön bilgisi "normal" olan JPEG olduğu gibi kalır.
        let duz = exifli_jpeg(&jpg, 1);
        assert_eq!(logoyu_hazirla(&duz).expect("düz"), (duz.clone(), "image/jpeg"));
        // 16 bit PNG 8 bite iner (her mail programı ve PDF göstersin).
        let on_alti = kodla(&image::DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(40, 20, image::Rgb([40_000u16, 100, 65_535]))), image::ImageFormat::Png);
        let (v, _) = logoyu_hazirla(&on_alti).expect("16 bit");
        assert_eq!(image::load_from_memory(&v).expect("çözülmeli").color(), image::ColorType::Rgb8);
        // Animasyonlu GIF: ilk kare PNG olur.
        let mut gif = Vec::new();
        {
            let mut e = image::codecs::gif::GifEncoder::new(&mut gif);
            for renk in [10u8, 200] {
                e.encode_frame(image::Frame::new(image::RgbaImage::from_pixel(30, 20, image::Rgba([renk, 0, 0, 255])))).expect("kare");
            }
        }
        let (v, tur) = logoyu_hazirla(&gif).expect("gif");
        assert_eq!((tur, resim_boyutu(&v)), ("image/png", Some((30, 20))));
        // Şeffaf WebP: şeffaflık korunur.
        let seffaf = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(20, 20, image::Rgba([1, 2, 3, 0])));
        let (v, _) = logoyu_hazirla(&kodla(&seffaf, image::ImageFormat::WebP)).expect("webp");
        assert!(image::load_from_memory(&v).expect("çözülmeli").color().has_alpha());
        // ICO da kabul edilir.
        let (v, tur) = logoyu_hazirla(&kodla(&seffaf, image::ImageFormat::Ico)).expect("ico");
        assert!(tur == "image/png" && v.starts_with(b"\x89PNG"));
    }
}
