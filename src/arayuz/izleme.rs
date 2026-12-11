//! Servis ve Loglar sayfaları.

use iced::{
    Alignment::Center,
    Length::{Fill, FillPortion},
    Task,
    widget::{column, container, row, text},
};
use windows_service::service::ServiceState;

use super::{
    Mesaj, Onay, Uygulama,
    ayarlar::{AyarMesaji, Parcalar, eksik_seridi, iki_sutunlu, sayfa, servis_eksikleri},
    bilesen::{self, Oge, alan, kart},
    ikon,
    tema::{self, KALIN, Tur},
};
use crate::servis;

/// Loglar sayfasında gösterilen son log satırı sayısı.
const SON_LOG_SAYISI: usize = 5;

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

/// Servis log dosyasının bir satırı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSatiri {
    /// "15:20:41" (bugün) veya "10.12.2026 15:20:41".
    pub zaman: String,
    pub seviye: Tur,
    pub metin: String,
}

/// Log satırını ayrıştırır:
/// `2026-12-11T15:20:41.6061094+03:00  INFO MailSender::motor: ileti`.
fn log_satiri_coz(satir: &str, bugun: &str) -> Option<LogSatiri> {
    let (zaman, kalan) = satir.split_once(' ')?;
    let (tarih, saat) = zaman.split_once('T')?;
    if tarih.len() != 10 || !tarih.as_bytes()[0].is_ascii_digit() {
        return None;
    }
    let kalan = kalan.trim_start();
    let (seviye, kalan) = kalan.split_once(' ')?;
    let seviye = match seviye {
        "ERROR" => Tur::Hata,
        "WARN" => Tur::Uyari,
        _ => Tur::Bilgi,
    };
    // "MailSender::motor: ileti" -> "ileti"
    let kalan = kalan.trim_start();
    let metin = match kalan.split_once(": ") {
        Some((hedef, m)) if hedef.contains("::") || hedef.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => m,
        _ => kalan,
    };
    let saat = saat.get(..8).unwrap_or(saat);
    let zaman = if tarih == bugun {
        saat.to_string()
    } else {
        let p: Vec<&str> = tarih.split('-').collect();
        match p.as_slice() {
            [y, m, d] => format!("{d}.{m}.{y} {saat}"),
            _ => format!("{tarih} {saat}"),
        }
    };
    Some(LogSatiri { zaman, seviye, metin: metin.trim_end().to_string() })
}

/// Bir log dosyasının son satırları (dosyanın sonundan en fazla 64 KB okunur).
fn dosya_sonu(yol: &std::path::Path) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    const OKUMA: u64 = 64 * 1024;
    let Ok(mut f) = std::fs::File::open(yol) else { return Vec::new() };
    let boy = f.metadata().map(|m| m.len()).unwrap_or(0);
    let bas = boy.saturating_sub(OKUMA);
    if f.seek(SeekFrom::Start(bas)).is_err() {
        return Vec::new();
    }
    let mut v = Vec::new();
    let _ = f.read_to_end(&mut v);
    let metin = String::from_utf8_lossy(&v);
    let mut satirlar: Vec<String> = metin.lines().map(str::to_string).collect();
    if bas > 0 && !satirlar.is_empty() {
        satirlar.remove(0); // yarım kalan ilk satır
    }
    satirlar
}

/// Servis log dosyaları (mailsender.YYYY-MM-DD.log), en yenisi önce.
pub fn log_dosyalari() -> Vec<std::path::PathBuf> {
    let Ok(dizin) = crate::exe_dizini().map(|d| d.join("logs")) else { return Vec::new() };
    let mut v: Vec<std::path::PathBuf> = std::fs::read_dir(&dizin)
        .map(|it| {
            it.flatten()
                .map(|e| e.path())
                .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("mailsender.") && n.ends_with(".log")))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

/// Servis loglarının son `n` satırı, en yenisi önce.
pub fn son_loglar(n: usize) -> Vec<LogSatiri> {
    let bugun = {
        let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
        let f = time::macros::format_description!("[year]-[month]-[day]");
        t.format(&f).unwrap_or_default()
    };
    let mut sonuc: Vec<LogSatiri> = Vec::new();
    for dosya in log_dosyalari().into_iter().take(2) {
        // Zaman damgasız satırlar (çok satırlı iletiler) bir önceki satıra eklenir.
        let mut satirlar: Vec<LogSatiri> = Vec::new();
        for s in dosya_sonu(&dosya) {
            match log_satiri_coz(&s, &bugun) {
                Some(l) => satirlar.push(l),
                None => {
                    if let Some(son) = satirlar.last_mut()
                        && !s.trim().is_empty()
                    {
                        son.metin.push(' ');
                        son.metin.push_str(s.trim());
                    }
                }
            }
        }
        sonuc.extend(satirlar.into_iter().rev().take(n - sonuc.len()));
        if sonuc.len() >= n {
            break;
        }
    }
    sonuc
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

    /// Loglar sayfası: son log satırları ve gönderilemeyen kayıtlar.
    pub(super) fn loglari_yenile(&mut self) {
        self.son_loglar = son_loglar(SON_LOG_SAYISI);
        if let Ok(Some(k)) = crate::kayit::Kayit::varsa_ac()
            && let Ok(g) = k.gonderilemeyenler()
        {
            self.gonderilemeyen = g;
        }
    }

    pub(super) fn tekrar_gonder(&mut self, kural_id: String) -> Task<Mesaj> {
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || match crate::kayit::Kayit::varsa_ac() {
                    Ok(Some(k)) => k.gonderilemeyenleri_tekrarla(&kural_id).map_err(|e| format!("{e:#}")),
                    Ok(None) => Ok(0),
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
        let mut liste = column![].spacing(0);
        if self.son_loglar.is_empty() {
            liste = liste.push(
                container(bilesen::aciklama("Henüz log yok. Servis kurulup çalıştığında burada son kayıtlar görünür.")).padding([10, 16]),
            );
        }
        for (i, l) in self.son_loglar.iter().enumerate() {
            if i > 0 {
                liste = liste.push(bilesen::ayrac());
            }
            let ad = match l.seviye {
                Tur::Hata => "Hata",
                Tur::Uyari => "Uyarı",
                _ => "Bilgi",
            };
            let renk = match l.seviye {
                Tur::Hata => tema::HATA_KOYU,
                _ => tema::METIN,
            };
            liste = liste.push(
                container(
                    row![
                        container(text(l.zaman.as_str()).size(12).font(tema::MONO).color(tema::IKINCIL)).width(150),
                        container(bilesen::rozet(l.seviye, ad)).width(70),
                        text(l.metin.as_str()).size(13).color(renk).width(Fill),
                    ]
                    .spacing(12),
                )
                .padding([9, 16]),
            );
        }
        let dugmeler = row![
            bilesen::ikincil_dugme("Log dosyasını aç", None, Some(Mesaj::LogDosyasiAc)),
            bilesen::ikincil_dugme("Log klasörü", Some(ikon::KLASOR), Some(Mesaj::LogKlasoruAc)),
        ]
        .spacing(10);
        let son = kart(
            "Son loglar",
            Some("Servisin log dosyasındaki son 5 satır; birkaç saniyede bir yenilenir. Ayar değişiklikleri, kontroller, gönderilen mailler ve hataların tamamı logs klasöründeki günlük dosyalardadır (30 gün saklanır)."),
            None,
            column![container(liste).style(tema::kart).width(Fill), dugmeler].spacing(12),
        );
        sayfa(column![self.mail_durumu_karti(), son].spacing(16))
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
            if let Some((n, neden)) = self.gonderilemeyen.get(&k.id) {
                let mut m = format!("{n} kayıt gönderilemedi. Neden: {}", neden.trim());
                if let Some(o) = ne_yapmali(neden) {
                    m.push_str(&format!("\nNe yapmalı: {o}"));
                }
                c = c.push(bilesen::serit(Tur::Hata, m));
                c = c.push(bilesen::metin_dugme("Tekrar gönder", Some(ikon::GONDER), Some(Mesaj::TekrarGonder(k.id.clone()))));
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
            Some("Servisin her mail için son kontrolü (birkaç saniyede bir yenilenir). Koşula uyan kayıt yoksa, mail hazırlanamıyorsa veya gönderilemediyse burada görünür."),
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
    fn log_satiri() {
        let l = log_satiri_coz("2026-12-11T15:20:41.6061094+03:00  INFO MailSender::motor: Mail 'A': koşula uyan kayıt sayısı 7", "2026-12-11").unwrap();
        assert_eq!(l, LogSatiri { zaman: "15:20:41".into(), seviye: Tur::Bilgi, metin: "Mail 'A': koşula uyan kayıt sayısı 7".into() });
        let l = log_satiri_coz("2026-12-10T08:30:00.1+03:00 ERROR MailSender::motor: Mail 'B': x: y", "2026-12-11").unwrap();
        assert_eq!((l.zaman.as_str(), l.seviye, l.metin.as_str()), ("10.12.2026 08:30:00", Tur::Hata, "Mail 'B': x: y"));
        assert!(log_satiri_coz("   devam eden satır", "2026-12-11").is_none());
    }

    #[test]
    fn ne_yapmali_onerileri() {
        assert!(ne_yapmali("Koşula uyan kayıt yok; rapor gönderilmedi").unwrap().contains("Eşleşen kayıtları say"));
        assert!(ne_yapmali("kalıcı hata: Sunucu kimlik doğrulama istiyor; kullanıcı adı ve şifre girin (permanent error (530): 5.7.57)").unwrap().contains("Kullanıcı adı ve şifre"));
        assert!(ne_yapmali("bambaşka bir şey").is_none());
    }
}
