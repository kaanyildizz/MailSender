//! Servis ve Loglar sayfaları.

use iced::{
    Alignment::Center,
    Length::{Fill, FillPortion},
    Task,
    widget::{checkbox, column, container, row, text},
};
use windows_service::service::ServiceState;

use super::{
    Mesaj, Onay, Uygulama, Yukleme,
    ayarlar::{AyarMesaji, Parcalar, eksik_seridi, iki_sutunlu, sayfa, servis_eksikleri},
    bilesen::{self, Oge, alan, kart},
    ikon,
    tema::{self, KALIN, Tur},
};
use crate::{kayit::GecmisSatiri, servis};

/// Loglarda en fazla bu kadar satır gösterilir.
const GECMIS_AZAMI: u32 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServisIslemi {
    Kur,
    Kaldir,
    Baslat,
    Durdur,
}

impl ServisIslemi {
    fn ad(self) -> &'static str {
        match self {
            Self::Kur => "Servis kurulumu",
            Self::Kaldir => "Servisin kaldırılması",
            Self::Baslat => "Servisin başlatılması",
            Self::Durdur => "Servisin durdurulması",
        }
    }

    fn surerken(self) -> &'static str {
        match self {
            Self::Kur => "Kuruluyor…",
            Self::Kaldir => "Kaldırılıyor…",
            Self::Baslat => "Başlatılıyor…",
            Self::Durdur => "Durduruluyor…",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GecmisFiltresi {
    #[default]
    Tumu,
    Hatali,
    Bekleyen,
    Gonderilen,
}

impl GecmisFiltresi {
    const HEPSI: [(GecmisFiltresi, &'static str); 4] = [
        (Self::Tumu, "Tümü"),
        (Self::Hatali, "Gönderilemeyen / İptal"),
        (Self::Bekleyen, "Bekleyen"),
        (Self::Gonderilen, "Gönderilen"),
    ];

    fn uyar(self, durum: &str) -> bool {
        match self {
            Self::Tumu => true,
            Self::Hatali => matches!(durum, "HATA" | "IPTAL"),
            Self::Bekleyen => matches!(durum, "GONDERILECEK" | "GONDERIMDE"),
            Self::Gonderilen => durum == "GONDERILDI",
        }
    }
}

/// Kayıt durumunun okunur adı ve rengi.
fn durum_gorunumu(durum: &str) -> (Tur, &'static str) {
    match durum {
        "GONDERILDI" => (Tur::Basari, "Gönderildi"),
        "GONDERILECEK" => (Tur::Bilgi, "Bekliyor"),
        "GONDERIMDE" => (Tur::Bilgi, "Gönderiliyor"),
        "HATA" => (Tur::Hata, "Gönderilemedi"),
        "IPTAL" => (Tur::Uyari, "İptal"),
        "ATLANDI" => (Tur::Notr, "Atlandı"),
        _ => (Tur::Notr, "Bilinmiyor"),
    }
}

/// "rapor:2026-12-11 08:30" -> "Rapor · 11.12.2026 08:30"; diğerleri kayıt anahtarı.
fn anahtar_metni(a: &str) -> String {
    match a.strip_prefix("rapor:") {
        Some(z) => {
            let (tarih, saat) = z.split_once(' ').unwrap_or((z, ""));
            let p: Vec<&str> = tarih.split('-').collect();
            match p.as_slice() {
                [y, m, d] => format!("Rapor · {d}.{m}.{y} {saat}"),
                _ => format!("Rapor · {z}"),
            }
        }
        None => format!("Kayıt: {a}"),
    }
}

fn zaman_metni(unix: i64) -> String {
    let fmt = time::macros::format_description!("[day].[month].[year] [hour]:[minute]");
    let t = time::OffsetDateTime::from_unix_timestamp(unix).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    let yerel = time::UtcOffset::current_local_offset().map(|o| t.to_offset(o)).unwrap_or(t);
    yerel.format(&fmt).unwrap_or_default()
}

fn sayi_metni(n: impl Into<u64>) -> String {
    match n.into() {
        0 => String::new(),
        n => n.to_string(),
    }
}

impl Uygulama {
    /// `onaylandi`: kaldırma onay penceresinden gelindi.
    pub(super) fn servis_islemi(&mut self, islem: ServisIslemi, onaylandi: bool) -> Task<Mesaj> {
        if self.servis_islemde.is_some() {
            return Task::none();
        }
        match islem {
            // Servis kaydedilmiş ayarlarla çalışır; kurmadan önce kaydedilir.
            ServisIslemi::Kur if self.degisti() && !self.kaydet() => return Task::none(),
            ServisIslemi::Kaldir if !onaylandi => {
                self.onay = Some(Onay {
                    baslik: "Servis kaldırılsın mı?".into(),
                    metin: "Mail gönderimi durur. Ayarlar ve gönderim kayıtları silinmez; servisi daha sonra yeniden kurabilirsiniz.".into(),
                    eylemler: vec![("Servisi kaldır".into(), Mesaj::ServisKaldirOnaylandi, true)],
                });
                return Task::none();
            }
            _ => {}
        }
        self.onay = None;
        self.servis_islemde = Some(islem);
        let f: fn() -> anyhow::Result<()> = match islem {
            ServisIslemi::Kur => servis::kur,
            ServisIslemi::Kaldir => servis::kaldir,
            ServisIslemi::Baslat => servis::baslat,
            ServisIslemi::Durdur => servis::durdur,
        };
        Task::perform(
            async move {
                match tokio::task::spawn_blocking(f).await {
                    Ok(r) => r.map_err(|e| format!("{e:#}")),
                    Err(e) => Err(format!("İşlem yarıda kaldı: {e}")),
                }
            },
            move |r| Mesaj::ServisIslemiBitti(islem, r),
        )
    }

    pub(super) fn servis_islemi_bitti(&mut self, islem: ServisIslemi, r: Result<(), String>) {
        self.servis_islemde = None;
        self.durumlari_yenile();
        match r {
            Ok(()) => self.bildir(Tur::Basari, format!("{} tamamlandı.", islem.ad())),
            Err(e) => self.bildir(Tur::Hata, format!("{} başarısız: {e}", islem.ad())),
        }
    }

    pub(super) fn gecmisi_yukle(&mut self) -> Task<Mesaj> {
        if matches!(self.gecmis, Some(Yukleme::Yukleniyor)) {
            return Task::none();
        }
        self.gecmis = Some(Yukleme::Yukleniyor);
        let atlanan = self.gecmis_atlanan;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || match crate::kayit::Kayit::varsa_ac() {
                    Ok(Some(k)) => k.gecmis(GECMIS_AZAMI, atlanan).map_err(|e| format!("{e:#}")),
                    Ok(None) => Ok(vec![]),
                    Err(e) => Err(format!("{e:#}")),
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            },
            Mesaj::GecmisGeldi,
        )
    }

    pub(super) fn tekrar_gonder(&mut self, id: i64) -> Task<Mesaj> {
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || match crate::kayit::Kayit::varsa_ac() {
                    Ok(Some(k)) => k.tekrar_kuyruga(id).map_err(|e| format!("{e:#}")),
                    Ok(None) => Ok(false),
                    Err(e) => Err(format!("{e:#}")),
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            },
            Mesaj::TekrarGeldi,
        )
    }

    pub(super) fn servis_sayfasi(&self) -> Oge<'_, Mesaj> {
        iki_sutunlu(move || self.servis_parcalari())
    }

    fn servis_parcalari(&self) -> Parcalar<'_> {
        let durum = match &self.servis {
            Some(Ok(d)) => Ok(*d),
            Some(Err(e)) => Err(e.as_str()),
            None => Err("okunuyor"),
        };
        let (renk, baslik, aciklama) = match durum {
            Ok(None) => (tema::YER_TUTUCU, "Kurulu değil", "Mailler ancak servis kurulup çalışırken gönderilir."),
            Ok(Some(ServiceState::Running)) => (
                tema::BASARI,
                "Çalışıyor",
                "Kaydettiğiniz değişiklikleri servis birkaç saniye içinde kendisi uygular; yeniden başlatmanız gerekmez.",
            ),
            Ok(Some(ServiceState::Stopped)) => (tema::HATA, "Durdu", "Servis durduğu sürece mail gönderilmez."),
            Ok(Some(d)) => (tema::UYARI, servis::durum_metni(Some(d)), ""),
            Err(_) => (tema::YER_TUTUCU, "Durum okunamadı", ""),
        };
        let kurulu = matches!(durum, Ok(Some(_)));
        let calisiyor = matches!(durum, Ok(Some(ServiceState::Running)));
        let bos = self.servis_islemde.is_none();
        let islem = |i: ServisIslemi, kosul: bool| (bos && kosul).then_some(Mesaj::Servis(i));

        let mut dugmeler = row![].spacing(10).align_y(Center);
        if let Some(i) = self.servis_islemde {
            dugmeler = dugmeler.push(bilesen::aciklama(i.surerken()));
        } else if !kurulu {
            dugmeler = dugmeler.push(bilesen::ana_dugme("Servisi kur", Some(ikon::ARTI), islem(ServisIslemi::Kur, matches!(durum, Ok(None)))));
        } else {
            dugmeler = dugmeler
                .push(if calisiyor {
                    bilesen::ikincil_dugme("Durdur", None, islem(ServisIslemi::Durdur, true))
                } else {
                    bilesen::ana_dugme("Başlat", None, islem(ServisIslemi::Baslat, matches!(durum, Ok(Some(ServiceState::Stopped)))))
                })
                .push(bilesen::tehlike_dugme("Kaldır", Some(ikon::SIL), islem(ServisIslemi::Kaldir, true)));
        }

        let mut ust = column![
            row![
                bilesen::nokta(renk),
                text(baslik).size(18).font(KALIN).color(tema::METIN),
                bilesen::yatay_bosluk(),
                dugmeler
            ]
            .spacing(10)
            .align_y(Center),
        ]
        .spacing(8);
        if !aciklama.is_empty() {
            ust = ust.push(bilesen::aciklama(aciklama));
        }
        if let Err(e) = durum
            && e != "okunuyor"
        {
            ust = ust.push(bilesen::serit(Tur::Hata, format!("Servis durumu okunamadı: {e}")));
        }
        if !kurulu && bos {
            ust = ust.push(bilesen::serit(
                Tur::Bilgi,
                "Kurulum ayarları kaydeder; servisi bilgisayar açılınca kendiliğinden başlayacak ve hata olursa yeniden başlayacak şekilde kurar. Ayar dosyası yalnızca servis ve yöneticiler tarafından okunabilecek şekilde kilitlenir.",
            ));
        }

        let s = &self.yap.servis;
        let calisma = row![
            alan(
                "Kontrol aralığı (sn)",
                Some("Veritabanı kaç saniyede bir kontrol edilir. En az 5."),
                ayar_girdi("30", &sayi_metni(s.yoklama_araligi_sn), AyarMesaji::Aralik)
            ),
            alan(
                "Bir turda en fazla mail",
                Some("Bir kontrolde gönderilecek en fazla mail. Yanlış bir koşulun binlerce mail göndermesini önleyen frendir; kalanlar sonraki turlarda gider."),
                ayar_girdi("50", &sayi_metni(s.tur_basina_azami_mail), AyarMesaji::TurAzami)
            ),
            alan(
                "En fazla deneme",
                Some("Mail sunucusu geçici hata verirse kaç kez denenir. Sonra kayıt \"Gönderilemedi\" olur ve Loglar sayfasından tekrar gönderilebilir."),
                ayar_girdi("10", &sayi_metni(s.azami_deneme), AyarMesaji::Deneme)
            ),
        ]
        .spacing(16);

        let dizin = crate::exe_dizini().map(|d| d.display().to_string()).unwrap_or_default();
        // Yol uzun olabilir: düğme altta, yol kartın tüm genişliğini kullanır.
        let dosyalar = column![
            text(dizin).size(13).font(tema::MONO).color(tema::METIN),
            bilesen::aciklama("Ayarlar: config.toml  ·  Loglar: logs\\  ·  Gönderim kayıtları: veri\\mailsender.db"),
            bilesen::ikincil_dugme("Klasörü aç", Some(ikon::KLASOR), Some(Mesaj::KlasoruAc)),
        ]
        .spacing(10);

        let aktif = self.kayitli.kurallar.iter().filter(|k| k.aktif).count();
        let nasil = column![
            bilesen::aciklama(format!(
                "Servis her {} saniyede bir veritabanını okur. Şu an {} mail tanımı var, {} tanesi aktif.",
                s.yoklama_araligi_sn,
                self.kayitli.kurallar.len(),
                aktif
            )),
            bilesen::aciklama("Koşula uyan kayıtlar her mail tanımı için tek bir mailde tablo olarak gider; kayıtların tamamı Excel ve PDF olarak eklenir."),
            bilesen::aciklama("Veritabanına yalnızca okuma yapılır. Hangi kayıt için mail gittiği programın kendi klasöründe tutulur; aynı kayıt aynı mailde ikinci kez listelenmez."),
            bilesen::aciklama("Gönderilemeyen maillerin nedeni ve ne yapılması gerektiği Loglar sayfasında yazar."),
        ]
        .spacing(10);

        Parcalar {
            ust: eksik_seridi(servis_eksikleri(&self.yap)).into_iter().collect(),
            sol: vec![
                kart("Durum", None, None, ust),
                kart("Çalışma", Some("Kaydettikten sonra servis yeni değerlerle çalışır."), None, calisma),
            ],
            sag: vec![kart("Dosyalar", None, None, dosyalar), kart("Nasıl çalışır", None, None, nasil)],
        }
    }

    pub(super) fn gecmis_sayfasi(&self) -> Oge<'_, Mesaj> {
        let mut filtreler = row![].spacing(6).align_y(Center);
        for (f, ad) in GecmisFiltresi::HEPSI {
            filtreler = filtreler.push(bilesen::cip(ad, f == self.gecmis_filtre, Mesaj::GecmisFiltre(f)));
        }
        let arac = row![
            filtreler,
            bilesen::yatay_bosluk(),
            checkbox(self.gecmis_atlanan)
                .label("Atlananları da göster")
                .size(16)
                .text_size(13)
                .on_toggle(Mesaj::GecmisAtlanan)
                .style(tema::onay_kutusu),
            bilesen::soru("Atlanan: mail ilk açıldığında zaten var olan kayıtlar. Bunlara mail gönderilmez, sadece tekrar gönderilmemeleri için not edilir."),
            bilesen::ikincil_dugme("Log dosyaları", None, Some(Mesaj::LogKlasoruAc)),
            bilesen::ikincil_dugme(
                "Yenile",
                None,
                (!matches!(self.gecmis, Some(Yukleme::Yukleniyor))).then_some(Mesaj::GecmisYenile)
            ),
        ]
        .spacing(10)
        .align_y(Center);

        let icerik: Oge<'_, Mesaj> = match &self.gecmis {
            None | Some(Yukleme::Yukleniyor) => bilesen::aciklama("Yükleniyor…"),
            Some(Yukleme::Hata(e)) => bilesen::serit(Tur::Hata, format!("Loglar okunamadı: {e}")),
            Some(Yukleme::Hazir(v)) => {
                let secili: Vec<&GecmisSatiri> = v.iter().filter(|s| self.gecmis_filtre.uyar(&s.durum)).collect();
                if secili.is_empty() {
                    container(
                        column![
                            bilesen::ikon(ikon::GECMIS, 36.0, tema::CIZGI_KOYU),
                            text(if v.is_empty() { "Henüz gönderim yok" } else { "Bu filtreye uyan kayıt yok" }).size(15).font(KALIN).color(tema::METIN),
                            bilesen::aciklama("Servis mail gönderdikçe burada listelenir."),
                        ]
                        .spacing(8)
                        .align_x(Center),
                    )
                    .padding(40)
                    .center_x(Fill)
                    .into()
                } else {
                    let mut liste = column![baslik_satiri()].spacing(0);
                    for s in &secili {
                        liste = liste.push(gecmis_satiri(s));
                    }
                    let mut c = column![container(liste).style(tema::kart).width(Fill)].spacing(8);
                    if v.len() as u32 >= GECMIS_AZAMI {
                        c = c.push(bilesen::aciklama(format!("Son {GECMIS_AZAMI} kayıt gösteriliyor.")));
                    }
                    c.into()
                }
            }
        };
        sayfa(column![self.mail_durumu_karti(), arac, icerik].spacing(16))
    }

    /// Kaydedilmiş her mail için servisin son kontrolü ve koşula uyan kayıt sayısı.
    fn mail_durumu_karti(&self) -> Oge<'_, Mesaj> {
        let mut liste = column![].spacing(0);
        for (i, k) in self.kayitli.kurallar.iter().enumerate() {
            let hata = self.kural_durumlari.get(&k.id).map(|(h, _)| h.as_str()).filter(|h| !h.is_empty());
            let izleme = self.kural_izleme.get(&k.id);
            let rapor = k.gonderim == crate::yapilandirma::GonderimTuru::Rapor;
            let (tur, durum, aciklama): (Tur, String, Option<String>) = if !k.aktif {
                (Tur::Notr, "Pasif".into(), Some("Pasif mailler kontrol edilmez ve gönderilmez.".into()))
            } else if let Some(h) = hata {
                (Tur::Hata, "Hazırlanamıyor".into(), Some(format!("Neden: {h}\nNe yapmalı: Mailler sayfasında bu maili açıp kırmızı şeritteki sorunu giderin; Veritabanı sayfasında bağlantıyı test edin.")))
            } else if let Some(&(zaman, n)) = izleme {
                let ne = if rapor { "Son raporda" } else { "Son kontrol" };
                let metin = format!("{ne} {} · koşula uyan {n} kayıt", zaman_metni(zaman));
                if n == 0 {
                    (Tur::Uyari, metin, Some(format!("Koşula uyan kayıt olmadığı için mail gönderilmiyor. {}\nNe yapmalı: Mailler sayfasında bu maili açıp \"Eşleşen kayıtları say\"a basın; hangi koşulun kayıtları elediği orada görünür.", k.secim_ozeti())))
                } else if !rapor && !k.mevcutlara_gonder {
                    (Tur::Basari, metin, Some("Mail açıldığında koşula zaten uyan kayıtlar atlanır; mail yalnızca sonradan koşula giren kayıtlara gider. Mevcut kayıtlara da gönderilmesi için Mailler sayfasında \"Koşula şu an uyan kayıtlara da gönder\"i işaretleyin.".into()))
                } else {
                    (Tur::Basari, metin, None)
                }
            } else if rapor {
                (Tur::Bilgi, format!("Rapor saati bekleniyor ({})", k.rapor_saati), None)
            } else {
                (Tur::Bilgi, "Servis henüz kontrol etmedi".into(), Some("Servis çalışıyorsa birkaç saniye içinde kontrol eder. Servis sayfasından servisin çalıştığını kontrol edin.".into()))
            };
            let mut c = column![
                row![
                    text(k.ad.as_str()).size(13).font(KALIN).color(tema::METIN).width(FillPortion(2)),
                    container(bilesen::rozet(tur, durum)).width(FillPortion(3)),
                ]
                .spacing(14)
                .align_y(Center)
            ]
            .spacing(6);
            if let Some(a) = aciklama {
                let renk = match tur {
                    Tur::Hata => tema::HATA_KOYU,
                    _ => tema::IKINCIL,
                };
                c = c.push(text(a).size(12).color(renk));
            }
            if i > 0 {
                liste = liste.push(bilesen::ayrac());
            }
            liste = liste.push(container(c).padding([10, 16]));
        }
        if self.kayitli.kurallar.is_empty() {
            liste = liste.push(container(bilesen::aciklama("Henüz mail yok. Mailler sayfasından oluşturun.")).padding([10, 16]));
        }
        kart(
            "Mail durumu",
            Some("Servisin her mail için son kontrolü. Koşula uyan kayıt yoksa veya mail hazırlanamıyorsa burada görünür."),
            None,
            liste,
        )
    }
}

fn ayar_girdi<'a>(yer_tutucu: &'a str, deger: &str, mesaj: impl Fn(String) -> AyarMesaji + 'a) -> Oge<'a, Mesaj> {
    iced::widget::text_input(yer_tutucu, deger)
        .on_input(move |s| Mesaj::Ayar(mesaj(s)))
        .padding([8, 10])
        .size(14)
        .style(tema::girdi)
        .into()
}

fn baslik_satiri<'a>() -> Oge<'a, Mesaj> {
    let b = |s: &'a str| text(s).size(12).font(KALIN).color(tema::SOLUK);
    container(
        row![
            container(b("Zaman")).width(120),
            container(b("Mail")).width(FillPortion(3)),
            container(b("Alıcılar")).width(FillPortion(3)),
            container(b("Durum")).width(150),
        ]
        .spacing(14),
    )
    .padding([10, 16])
    .into()
}

fn gecmis_satiri<'a>(s: &'a GecmisSatiri) -> Oge<'a, Mesaj> {
    let (tur, ad) = durum_gorunumu(&s.durum);
    let mut durum = column![bilesen::rozet(tur, ad)].spacing(4);
    if s.deneme > 1 && s.durum != "ATLANDI" {
        durum = durum.push(bilesen::aciklama(format!("{} deneme", s.deneme)));
    }
    if matches!(s.durum.as_str(), "HATA" | "IPTAL") {
        durum = durum.push(bilesen::metin_dugme("Tekrar gönder", None, Some(Mesaj::TekrarGonder(s.id))));
    }
    let mut c = column![
        row![
            container(text(zaman_metni(s.zaman)).size(13).color(tema::IKINCIL)).width(120),
            column![
                text(s.kural_adi.as_str()).size(13).font(KALIN).color(tema::METIN),
                bilesen::aciklama(anahtar_metni(&s.satir_anahtari)),
            ]
            .spacing(2)
            .width(FillPortion(3)),
            container(text(s.alicilar.replace(',', ", ")).size(13).color(tema::IKINCIL)).width(FillPortion(3)),
            container(durum).width(150),
        ]
        .spacing(14),
    ]
    .spacing(6);
    if !s.son_hata.trim().is_empty() && s.durum != "GONDERILDI" {
        let neden = if s.durum == "ATLANDI" { s.son_hata.clone() } else { format!("Neden: {}", s.son_hata.trim()) };
        let alt: Oge<'a, Mesaj> = match (s.durum.as_str(), ne_yapmali(&s.son_hata)) {
            ("HATA" | "IPTAL", oneri) => {
                let tur = if s.durum == "HATA" { Tur::Hata } else { Tur::Uyari };
                let metin = match oneri {
                    Some(o) => format!("{neden}\nNe yapmalı: {o}"),
                    None => neden,
                };
                bilesen::serit(tur, metin)
            }
            ("GONDERILECEK", Some(o)) => text(format!("{neden}\nNe yapmalı: {o}")).size(12).color(tema::IKINCIL).into(),
            _ => text(neden).size(12).color(tema::SOLUK).into(),
        };
        c = c.push(container(alt).padding(bilesen::ic_bosluk(0.0, 0.0, 0.0, 134.0)));
    }
    column![bilesen::ayrac(), container(c).padding([10, 16])].into()
}

/// Bilinen nedenler için kullanıcıya ne yapması gerektiğini söyler.
fn ne_yapmali(neden: &str) -> Option<&'static str> {
    let n = neden.to_lowercase();
    let var = |a: &[&str]| a.iter().any(|x| n.contains(x));
    Some(if var(&["koşula uyan kayıt yok"]) {
        "Mailler sayfasında bu maili açıp \"Eşleşen kayıtları say\"a basın. 0 çıkıyorsa koşulları (özellikle tarih ve metin değerlerini) kontrol edin. Kayıt olmasa da rapor gitsin istiyorsanız \"Koşula uyan kayıt yoksa da gönder\"i işaretleyin."
    } else if var(&["artık koşulu sağlamıyor"]) {
        "Kayıt, mail gönderilmeden hemen önce değişti ve koşuldan çıktı. Değişiklik bilerek yapıldıysa bir şey yapmanız gerekmez."
    } else if var(&["daha yeni bir rapor"]) {
        "Servis kapalıyken birden fazla rapor saati geçmiş; yalnızca en yenisi gönderildi. Bir şey yapmanız gerekmez."
    } else if var(&["mail tanımı silinmiş"]) {
        "Bu mail Mailler sayfasından silindiği için gönderilmedi."
    } else if var(&["mail pasif"]) {
        "Mailler sayfasında maili Aktif yapıp kaydedin."
    } else if var(&["servis durdu"]) {
        "Mailin alıcıya ulaşıp ulaşmadığını kontrol edin; ulaşmadıysa \"Tekrar gönder\"e basın."
    } else if var(&["alıcı yok"]) {
        "Mailler sayfasında Kime veya Bilgi (CC) alanına geçerli bir adres yazın."
    } else if var(&["5.7.57", "kimlik doğrulama istiyor"]) {
        "E-posta sayfasında Kimlik doğrulama olarak \"Kullanıcı adı ve şifre\"yi seçin; kullanıcı adı genellikle gönderen mail adresidir."
    } else if var(&["5.7.139", "535", "authentication"]) {
        "E-posta sayfasında kullanıcı adı ve şifreyi kontrol edin. Microsoft 365'te bu hesap için SMTP gönderiminin (SMTP AUTH) BT tarafından açılmış olması gerekir."
    } else if var(&["5.7.60", "sendas", "send as"]) {
        "Gönderen adresi, oturum açılan hesapla aynı olmalı veya bu hesaba o adres adına gönderme yetkisi verilmeli."
    } else if var(&["5.1.1", "5.1.10", "recipient", "mailbox unavailable"]) {
        "Alıcı adresini kontrol edin; mail sunucusu bu adresi tanımıyor."
    } else if var(&["5.3.4", "552", "too large"]) {
        "Mail, sunucunun kabul ettiği boyutu aşıyor. E-posta sayfasında \"Azami mail boyutu\"nu düşürün veya mailde gösterilecek kayıt sayısını azaltın."
    } else if var(&["sertifika", "certificate"]) {
        "E-posta sayfasında sunucu adının sertifikadaki adla aynı olduğunu kontrol edin. Kurum içi sunucuysa \"Sertifika denetimi\"ni kapatmayı BT ile değerlendirin."
    } else if var(&["smtp sunucusu kullanılamadı", "bağlanılamadı", "zaman aşımı", "timed out", "connection"]) {
        "E-posta sayfasındaki sunucu adı, port ve bağlantı güvenliğini kontrol edip \"Test maili gönder\" ile deneyin. Ayarlar doğruysa güvenlik duvarını BT ile kontrol edin."
    } else if var(&["hazırlanamadı", "okunamadı", "sorgusu çalışmadı"]) {
        "Veritabanı sayfasında bağlantıyı test edin. Mailler sayfasında bu mailin üstünde kırmızı şerit varsa orada yazan sorunu (silinen tablo veya kolon, yetki) giderin."
    } else if var(&["deneme hakkı bitti", "geçici hata"]) {
        "Mail sunucusu geçici hata verdi. Sorun sürerse hata metniyle BT'ye başvurun; düzelince \"Tekrar gönder\"e basın."
    } else {
        return None;
    })
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn gecmis_yardimcilari() {
        assert_eq!(anahtar_metni("rapor:2026-12-11 08:30"), "Rapor · 11.12.2026 08:30");
        assert_eq!(anahtar_metni("4512"), "Kayıt: 4512");
        assert!(GecmisFiltresi::Hatali.uyar("IPTAL"));
        assert!(!GecmisFiltresi::Hatali.uyar("GONDERILDI"));
        assert!(GecmisFiltresi::Bekleyen.uyar("GONDERIMDE"));
        assert_eq!(durum_gorunumu("HATA").1, "Gönderilemedi");
        assert!(ne_yapmali("Koşula uyan kayıt yok; rapor gönderilmedi").unwrap().contains("Eşleşen kayıtları say"));
        assert!(ne_yapmali("kalıcı hata: Sunucu kimlik doğrulama istiyor; kullanıcı adı ve şifre girin (permanent error (530): 5.7.57)").unwrap().contains("Kullanıcı adı ve şifre"));
        assert!(ne_yapmali("bambaşka bir şey").is_none());
    }
}
