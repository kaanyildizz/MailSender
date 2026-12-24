//! Servisin ana döngüsü.
//!
//! Her turda:
//! 1. config.toml değiştiyse yeniden okunur (servisi yeniden başlatmak gerekmez).
//! 2. Her aktif mail için:
//!    - Tanımı (veri kaynağı, koşullar, gönderim ayarları, alıcılar) değiştiyse
//!      veya mail yeni aktif edildiyse hemen bir gönderim kuyruğa alınır.
//!    - Anlık gönderim açıksa koşula uyan kayıtların anahtarları okunur; önceki
//!      kontrolde olmayan (koşula yeni giren) kayıt varsa gönderim kuyruğa alınır.
//!    - Zamanlanmış gönderim açıksa ve gün/saat geldiyse gönderim kuyruğa alınır.
//!    - Koşula şu an uyan kayıt sayısı okunur (izleme ve log için).
//! 3. Kuyruk gönderilir. Her mail, gönderim anında koşula uyan kayıtların
//!    tamamını içerir; daha önce gönderilmiş olsalar da. Kayıt yoksa mail
//!    yalnızca "Koşula uyan kayıt yoksa da gönder" açıksa gider.
//!
//! Log dosyası servisin ne yaptığının tam kaydıdır: ayar değişiklikleri (hangi
//! mailde ne değişti, hemen gönderilip gönderilmeyeceği), koşula uyan kayıt
//! sayısındaki değişim, kuyruğa alınan gönderimler, gönderilen mailler (alıcı,
//! kayıt sayısı, ekler), hatalar ve her mail için düzenli "izleniyor" satırı.
//! Şifre, kayıt değerleri ve mail metni loglanmaz.

use std::{
    collections::HashMap,
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result};
use tokio::sync::watch;
use tokio_postgres::Client;

use crate::{
    ek,
    kayit::{Bekleyen, Kayit},
    mail::{self, GonderimHatasi, Gonderici},
    sablon,
    vt,
    yapilandirma::{self, IMZA_ONEKI, Kural, Yapilandirma, adresleri_bol, saat_coz},
};

const TUR_ZAMAN_ASIMI: Duration = Duration::from_secs(600);
const YENIDEN_BAGLANMA: Duration = Duration::from_secs(30);
const SATIR_ZAMAN_ASIMI: Duration = Duration::from_secs(90);
/// Bu süreden daha eski gönderim zamanı gönderilmez (servis o saatte kapalıydı).
const RAPOR_GECIKME_SINIRI: i64 = 12 * 3600;
/// SMTP sunucusu düzeyinde hata sonrası bekleme: 1 dk'dan başlar, 15 dk'ya kadar katlanır.
const SMTP_BEKLEME_ILK: Duration = Duration::from_secs(60);
const SMTP_BEKLEME_AZAMI: Duration = Duration::from_secs(900);

/// Her mail için logdaki "izleniyor" satırı bu aralıkla yazılır.
const NABIZ_ARALIGI: Duration = Duration::from_secs(600);

/// Geçici hata sonrası bekleme: 60 sn, 120, 240 ... en fazla 1 saat.
fn tekrar_bekleme(deneme: u32) -> i64 {
    let us = deneme.saturating_sub(1).min(6);
    (60_i64 << us).min(3600)
}

struct Durum {
    yap: Yapilandirma,
    yap_zamani: Option<SystemTime>,
    /// Okunamayan ayar dosyasının zamanı (aynı hata her turda loglanmasın).
    hatali_zaman: Option<SystemTime>,
    yuklendi: bool,
    gonderici: Option<Gonderici>,
    istemci: Option<Client>,
    kayit: Kayit,
    /// SMTP sunucusu hata verdiyse: bu zamana kadar gönderim denenmez; sonraki bekleme.
    smtp_bekle: Option<Instant>,
    smtp_adim: Duration,
    /// Kural -> son loglanan hata (aynı hata her turda loglanmasın).
    kural_hatalari: HashMap<String, String>,
    /// Kural -> son loglanan "koşula uyan kayıt" sayısı (değişince loglanır).
    eslesen_sayilari: HashMap<String, usize>,
    /// Kural -> (son "izleniyor" satırı, o zamandan beri kontrol sayısı).
    nabiz: HashMap<String, (Instant, usize)>,
}

/// Gönderim ayarının loglarda ve Loglar sayfasında görünen özeti, arayüzdeki
/// adlarla: "yeni kayıt gelince + her gün 08:30".
pub fn gonderim_metni(k: &Kural) -> String {
    let mut v = Vec::new();
    if k.anlik_gonder {
        v.push("yeni kayıt gelince".to_string());
    }
    if k.zamanli_gonder {
        v.push(k.zamanlama_ozeti());
    }
    if v.is_empty() {
        return "yalnızca tanım değişince".into();
    }
    v.join(" + ")
}

/// Mail tanımının loga yazılan özeti (şifre veya kayıt değeri içermez).
fn kural_ozeti(k: &Kural) -> String {
    let kime = adresleri_bol(&k.sabit_alicilar).len();
    let cc = adresleri_bol(&k.bilgi_alicilar).len();
    format!(
        "{}; gönderim: {}; kayıt yoksa: {}; alıcı: {kime} Kime, {cc} CC",
        k.secim_ozeti().trim_end_matches('.'),
        gonderim_metni(k),
        if k.bos_rapor_gonder { "yine de gönderilir" } else { "gönderilmez" }
    )
}

/// Ayar dosyası yeniden okununca neyin değiştiğini anlatan log satırları.
fn degisiklikler(eski: &Yapilandirma, yeni: &Yapilandirma) -> Vec<String> {
    let mut v = Vec::new();
    if eski.veritabani != yeni.veritabani {
        v.push("Veritabanı ayarları değişti; bağlantı yenilenecek.".to_string());
    }
    if eski.smtp != yeni.smtp {
        v.push("E-posta (SMTP) ayarları değişti.".to_string());
    }
    if eski.kurum != yeni.kurum {
        v.push("Kurum bilgileri değişti; sonraki maillerde kullanılacak.".to_string());
    }
    if eski.servis != yeni.servis {
        v.push(format!(
            "Servis ayarları: kontrol aralığı {} sn, turda en fazla {} mail, en fazla {} deneme.",
            yeni.servis.yoklama_araligi_sn, yeni.servis.tur_basina_azami_mail, yeni.servis.azami_deneme
        ));
    }
    for e in &eski.kurallar {
        if !yeni.kurallar.iter().any(|y| y.id == e.id) {
            v.push(format!("Mail '{}' silindi.", e.ad));
        }
    }
    for y in &yeni.kurallar {
        let Some(e) = eski.kurallar.iter().find(|e| e.id == y.id) else {
            v.push(format!("Mail '{}' eklendi ({}). {}", y.ad, if y.aktif { "aktif" } else { "pasif" }, kural_ozeti(y)));
            continue;
        };
        if e == y {
            continue;
        }
        let mut alanlar = Vec::new();
        if e.ad != y.ad {
            alanlar.push(format!("ad ('{}' idi)", e.ad));
        }
        if e.aktif != y.aktif {
            alanlar.push(if y.aktif { "aktif edildi".into() } else { "pasife alındı".into() });
        }
        if e.kaynak != y.kaynak || e.sema != y.sema || e.tablo != y.tablo || e.sorgu != y.sorgu {
            alanlar.push("veri kaynağı".into());
        }
        if e.kosullar != y.kosullar {
            alanlar.push(format!("koşullar (önceki: {})", e.secim_ozeti().trim_end_matches('.')));
        }
        if e.anlik_gonder != y.anlik_gonder
            || e.anahtar_kolon != y.anahtar_kolon
            || e.zamanli_gonder != y.zamanli_gonder
            || e.rapor_gunleri != y.rapor_gunleri
            || e.rapor_saati != y.rapor_saati
            || e.bos_rapor_gonder != y.bos_rapor_gonder
        {
            alanlar.push("gönderim ayarları".into());
        }
        if e.sabit_alicilar != y.sabit_alicilar || e.bilgi_alicilar != y.bilgi_alicilar {
            alanlar.push("alıcılar".into());
        }
        if e.konu != y.konu || e.govde != y.govde {
            alanlar.push("konu veya mesaj".into());
        }
        if e.mail_kolonlari != y.mail_kolonlari || e.onizleme_sayisi != y.onizleme_sayisi {
            alanlar.push("maildeki kolonlar veya kayıt sayısı".into());
        }
        if alanlar.is_empty() {
            alanlar.push("diğer ayarlar".into());
        }
        let yeniden = if !y.aktif {
            ""
        } else if !e.aktif || e.tanim_imzasi() != y.tanim_imzasi() {
            " Mail hemen gönderilecek (koşula şu an uyan tüm kayıtlar)."
        } else {
            " Hemen gönderim yapılmaz (yalnızca veri kaynağı, koşul, gönderim ayarları veya alıcı değişince yapılır); değişiklik sonraki mailde kullanılır."
        };
        v.push(format!("Mail '{}' değişti: {}.{yeniden} Güncel tanım: {}", y.ad, alanlar.join(", "), kural_ozeti(y)));
    }
    v
}

fn dosya_zamani() -> Option<SystemTime> {
    yapilandirma::dosya_yolu().ok().and_then(|y| std::fs::metadata(y).ok()).and_then(|m| m.modified().ok())
}

pub async fn calistir(mut dur: watch::Receiver<bool>) -> Result<()> {
    tracing::info!("MailSender servisi başladı (sürüm {})", env!("CARGO_PKG_VERSION"));
    let kayit = Kayit::ac()?;
    let n = kayit.takilanlari_kapat()?;
    if n > 0 {
        tracing::warn!("{n} gönderim sırasında servis durmuştu; HATA yapıldı (sonuç bilinmiyor, Loglar sayfasından tekrar gönderilebilir)");
    }
    let mut d = Durum {
        yap: Yapilandirma::default(),
        yap_zamani: None,
        hatali_zaman: None,
        yuklendi: false,
        gonderici: None,
        istemci: None,
        kayit,
        smtp_bekle: None,
        smtp_adim: SMTP_BEKLEME_ILK,
        kural_hatalari: HashMap::new(),
        eslesen_sayilari: HashMap::new(),
        nabiz: HashMap::new(),
    };

    loop {
        // Tarama süre sınırlıdır; gönderim ise hiçbir zaman yarıda kesilmez
        // (kesilen gönderimin sonucu bilinemez).
        match tokio::time::timeout(TUR_ZAMAN_ASIMI, tara(&mut d)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                tracing::error!("Tarama hatası: {e:#}");
                if baglanti_koptu(&e) {
                    d.istemci = None;
                }
            }
            Err(_) => {
                tracing::error!("Tarama {} sn içinde bitmedi; veritabanı bağlantısı yenilenecek", TUR_ZAMAN_ASIMI.as_secs());
                d.istemci = None;
            }
        }
        if d.istemci.is_some()
            && !*dur.borrow()
            && let Err(e) = kuyrugu_gonder(&mut d, &dur).await
        {
            tracing::error!("Gönderim hatası: {e:#}; veritabanı bağlantısı yenilenecek");
            d.istemci = None;
        }
        // Ayarlar bu turda yüklenmiş olabilir: aralık şimdi hesaplanır.
        let aralik = Duration::from_secs(d.yap.servis.yoklama_araligi_sn.max(5));
        let bekle = if d.istemci.is_none() { YENIDEN_BAGLANMA.min(aralik) } else { aralik };
        tokio::select! {
            _ = tokio::time::sleep(bekle) => {}
            _ = dur.changed() => {}
        }
        if *dur.borrow() {
            tracing::info!("MailSender servisi durdu");
            return Ok(());
        }
    }
}

fn baglanti_koptu(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.downcast_ref::<tokio_postgres::Error>().is_some_and(|p| p.is_closed()))
}

/// Ayarları tazeler, kuralları çalıştırır ve yeni kayıtları kuyruğa alır.
async fn tara(d: &mut Durum) -> Result<()> {
    // 1) Ayarlar
    let zaman = dosya_zamani();
    // Arayüz dosyayı yazarken okunursa boş görünebilir: sonraki turda tekrar bakılır.
    let bos = yapilandirma::dosya_yolu().ok().and_then(|y| std::fs::metadata(y).ok()).is_some_and(|m| m.len() == 0);
    if !bos && (zaman != d.yap_zamani || !d.yuklendi) {
        match Yapilandirma::yukle() {
            Ok(y) => {
                let vt_degisti = y.veritabani.sunucu != d.yap.veritabani.sunucu
                    || y.veritabani.port != d.yap.veritabani.port
                    || y.veritabani.veritabani != d.yap.veritabani.veritabani
                    || y.veritabani.kullanici != d.yap.veritabani.kullanici
                    || y.veritabani.sifre != d.yap.veritabani.sifre;
                if vt_degisti {
                    d.istemci = None;
                }
                d.gonderici = match Gonderici::yeni(&y.smtp) {
                    Ok(g) => Some(g),
                    Err(e) => {
                        tracing::warn!("SMTP ayarı kullanılamıyor: {e:#}");
                        None
                    }
                };
                // SMTP ayarı değişti: bekleme sıfırlanır, bekletilen mailler yeni ayarla hemen denenir.
                if d.yuklendi && y.smtp != d.yap.smtp {
                    d.smtp_bekle = None;
                    d.smtp_adim = SMTP_BEKLEME_ILK;
                    let n = d.kayit.bekleyenleri_one_al()?;
                    if n > 0 {
                        tracing::info!("SMTP ayarı değişti; bekleyen {n} gönderim hemen denenecek");
                    }
                }
                let aktif = y.kurallar.iter().filter(|k| k.aktif).count();
                tracing::info!("Ayarlar yüklendi: {} mail tanımı ({} aktif)", y.kurallar.len(), aktif);
                if d.yuklendi {
                    let v = degisiklikler(&d.yap, &y);
                    if v.is_empty() {
                        tracing::info!("Ayar dosyası kaydedildi; servisin kullandığı ayarlarda değişiklik yok.");
                    }
                    for m in v {
                        tracing::info!("{m}");
                    }
                } else {
                    for k in &y.kurallar {
                        tracing::info!("Mail '{}' ({}): {}", k.ad, if k.aktif { "aktif" } else { "pasif" }, kural_ozeti(k));
                    }
                }
                d.yap = y;
                d.yap_zamani = zaman;
                d.yuklendi = true;
            }
            Err(e) => {
                // yap_zamani güncellenmez: dosya o an yazılıyor olabilir, sonraki turda tekrar okunur.
                if d.hatali_zaman != zaman {
                    tracing::error!("Ayarlar okunamadı, önceki ayarlarla devam ediliyor: {e:#}");
                    d.hatali_zaman = zaman;
                }
            }
        }
    }
    // Pasif maillerin imzası silinir: yeniden aktif edilince hemen gönderilir.
    for k in d.yap.kurallar.iter().filter(|k| !k.aktif) {
        d.kayit.imza_sil(&k.id)?;
        d.kayit.anlik_sil(&k.id)?;
    }
    if !d.yap.kurallar.iter().any(|k| k.aktif) {
        return Ok(());
    }

    // 2) Veritabanı
    if d.istemci.is_none() {
        d.istemci = Some(vt::baglan(&d.yap.veritabani).await?);
        tracing::info!("Veritabanına bağlanıldı");
    }
    let c = d.istemci.as_ref().expect("bağlı");

    // 3) Mailler
    let simdi = yerel_simdi();
    let kurallar: Vec<Kural> = d.yap.kurallar.iter().filter(|k| k.aktif).cloned().collect();
    for k in &kurallar {
        let sonuc = match kontrol_et(c, &mut d.kayit, k, simdi).await {
            Ok(n) => {
                d.kayit.kural_izleme_yaz(&k.id, n)?;
                let onceki = d.eslesen_sayilari.insert(k.id.clone(), n);
                if onceki != Some(n) {
                    let degisim = onceki.map(|o| format!(" (önceki: {o})")).unwrap_or_default();
                    if n == 0 {
                        tracing::info!("Mail '{}': koşula uyan kayıt yok{degisim}. {}", k.ad, k.secim_ozeti());
                    } else {
                        tracing::info!("Mail '{}': koşula uyan kayıt sayısı {n}{degisim}", k.ad);
                    }
                }
                let nb = d.nabiz.entry(k.id.clone()).or_insert((Instant::now(), 0));
                nb.1 += 1;
                if nb.0.elapsed() >= NABIZ_ARALIGI {
                    let dk = nb.0.elapsed().as_secs() / 60;
                    tracing::info!(
                        "Mail '{}' izleniyor: son {dk} dk'da {} kontrol, koşula şu an uyan {n} kayıt; gönderim: {}; sonraki zamanlanmış gönderim: {}.",
                        k.ad,
                        nb.1,
                        gonderim_metni(k),
                        sonraki_metni(k, simdi)
                    );
                    *nb = (Instant::now(), 0);
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        let hata = match &sonuc {
            Ok(()) => String::new(),
            Err(e) => format!("{e:#}"),
        };
        if d.kural_hatalari.get(&k.id) != Some(&hata) {
            if hata.is_empty() {
                if d.kural_hatalari.contains_key(&k.id) {
                    tracing::info!("Mail '{}' yeniden sorunsuz çalışıyor", k.ad);
                }
            } else {
                tracing::error!("Mail '{}': {hata}", k.ad);
            }
            d.kayit.kural_durumu_yaz(&k.id, &hata)?;
            d.kural_hatalari.insert(k.id.clone(), hata);
        }
        if let Err(e) = sonuc
            && baglanti_koptu(&e)
        {
            return Err(e);
        }
    }
    Ok(())
}

/// Mailin tanım değişikliğini, anlık ve zamanlanmış gönderimini işler;
/// koşula uyan kayıt sayısını döner.
async fn kontrol_et(c: &Client, kayit: &mut Kayit, k: &Kural, simdi: time::OffsetDateTime) -> Result<usize> {
    if k.zamanli_gonder {
        if k.rapor_gunleri.is_empty() {
            anyhow::bail!("Zamanlanmış gönderim açık ama gün seçilmemiş");
        }
        if saat_coz(&k.rapor_saati).is_none() {
            anyhow::bail!("Gönderim saati geçersiz: '{}' (SS:DD olmalı, ör. 08:30)", k.rapor_saati);
        }
    }
    let taban_yenile = tanimi_isle(kayit, k, simdi)?;
    let plan = vt::planla(c, k).await?;
    if k.anlik_gonder {
        let anahtarlar = vt::eslesen_anahtarlar(c, &plan, &k.anahtar_kolon).await?;
        if let Some(yeni) = kayit.anahtarlari_guncelle(&k.id, &anahtarlar, taban_yenile)?
            && !yeni.is_empty()
        {
            kayit.kuyruga_al(&k.id, &k.ad, &anlik_anahtari(simdi))?;
            tracing::info!(
                "Mail '{}': koşula yeni giren {} kayıt ({}: {}); koşula uyan tüm kayıtlar hemen gönderilecek.",
                k.ad,
                yeni.len(),
                k.anahtar_kolon,
                anahtar_listesi(&yeni)
            );
        }
    } else {
        kayit.anlik_sil(&k.id)?;
    }
    Ok(usize::try_from(vt::sayi(c, &plan).await?).unwrap_or(0))
}

/// Tanım değişikliğini ve zamanlamayı işler (bkz. [`zamanla`]). Tanım değiştiyse
/// veya eski sürümden geçildiyse kayıtlı anahtar listesi hemen silinir: aynı turda
/// veritabanı okunamazsa sonraki tur eski tanımın listesiyle karşılaştırıp yeni
/// koşulun bütün kayıtlarını "koşula yeni girdi" sayar ve fazladan mail gönderirdi.
fn tanimi_isle(kayit: &Kayit, k: &Kural, simdi: time::OffsetDateTime) -> Result<bool> {
    let taban_yenile = zamanla(kayit, k, simdi)?;
    if taban_yenile {
        kayit.anlik_sil(&k.id)?;
    }
    Ok(taban_yenile)
}

/// Logda listelenen kayıt anahtarı sayısı (fazlası "… ve N kayıt daha").
const LOG_ANAHTAR_AZAMI: usize = 20;

fn anahtar_listesi(v: &[String]) -> String {
    let mut m = v.iter().take(LOG_ANAHTAR_AZAMI).cloned().collect::<Vec<_>>().join(", ");
    if v.len() > LOG_ANAHTAR_AZAMI {
        m.push_str(&format!(" … ve {} kayıt daha", v.len() - LOG_ANAHTAR_AZAMI));
    }
    m
}

fn yerel_simdi() -> time::OffsetDateTime {
    time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc())
}

/// Şu andan önceki (veya şu anki) en son gönderim zamanı. Zamanlanmış gönderim kapalıysa None.
fn son_rapor_zamani(k: &Kural, simdi: time::OffsetDateTime) -> Option<time::OffsetDateTime> {
    if !k.zamanli_gonder {
        return None;
    }
    let (sa, dk) = saat_coz(&k.rapor_saati)?;
    let saat = time::Time::from_hms(sa, dk, 0).ok()?;
    (0..8).find_map(|geri| {
        let gun = simdi.date().checked_sub(time::Duration::days(geri))?;
        let an = gun.with_time(saat).assume_offset(simdi.offset());
        (k.rapor_gunleri.contains(&gun.weekday().number_from_monday()) && an <= simdi).then_some(an)
    })
}

/// Şu andan sonraki ilk gönderim zamanı. Zamanlanmış gönderim kapalıysa None.
fn sonraki_rapor_zamani(k: &Kural, simdi: time::OffsetDateTime) -> Option<time::OffsetDateTime> {
    if !k.zamanli_gonder {
        return None;
    }
    let (sa, dk) = saat_coz(&k.rapor_saati)?;
    let saat = time::Time::from_hms(sa, dk, 0).ok()?;
    (0..8).find_map(|ileri| {
        let gun = simdi.date().checked_add(time::Duration::days(ileri))?;
        let an = gun.with_time(saat).assume_offset(simdi.offset());
        (k.rapor_gunleri.contains(&gun.weekday().number_from_monday()) && an > simdi).then_some(an)
    })
}

fn sonraki_metni(k: &Kural, simdi: time::OffsetDateTime) -> String {
    let f = time::macros::format_description!("[day].[month].[year] [hour]:[minute]");
    match sonraki_rapor_zamani(k, simdi) {
        Some(an) => an.format(&f).unwrap_or_default(),
        None => "yok (zamanlanmış gönderim kapalı)".into(),
    }
}

fn rapor_anahtari(an: time::OffsetDateTime) -> String {
    let f = time::macros::format_description!("rapor:[year]-[month]-[day] [hour]:[minute]");
    an.format(&f).unwrap_or_default()
}

fn anlik_anahtari(an: time::OffsetDateTime) -> String {
    let f = time::macros::format_description!("anlik:[year]-[month]-[day] [hour]:[minute]:[second]");
    an.format(&f).unwrap_or_default()
}

fn degisiklik_anahtari(an: time::OffsetDateTime) -> String {
    let f = time::macros::format_description!("degisiklik:[year]-[month]-[day] [hour]:[minute]:[second]");
    an.format(&f).unwrap_or_default()
}

/// Tanım değiştiyse (veya mail yeni aktif edildiyse) hemen gönderimi, zamanı
/// geldiyse zamanlanmış gönderimi kuyruğa alır. Tanım değiştiyse veya eski
/// sürümden geçildiyse true: anlık gönderimin anahtar listesi sessizce yenilenir.
fn zamanla(kayit: &Kayit, k: &Kural, simdi: time::OffsetDateTime) -> Result<bool> {
    let imza = k.tanim_imzasi();
    let son = son_rapor_zamani(k, simdi).filter(|an| (simdi - *an).whole_seconds() <= RAPOR_GECIKME_SINIRI).map(rapor_anahtari);
    match kayit.baslangic_imzasi(&k.id)? {
        Some(s) if s == imza => {
            if let Some(a) = son
                && kayit.kuyruga_al(&k.id, &k.ad, &a)?
            {
                tracing::info!("Mail '{}': {} zamanlanmış gönderimi kuyruğa alındı; koşula şu an uyan tüm kayıtlar gönderilecek.", k.ad, &a[6..]);
            }
            Ok(false)
        }
        Some(s) if !s.starts_with(IMZA_ONEKI) => {
            // Önceki sürümden güncelleme: mail gönderilmez; geçmiş zaman ve eski
            // sürümden sırada kalan kayıtlar da gönderilmez.
            let iptal = kayit.bekleyenleri_iptal(&k.id, "Yeni gönderim yapısına geçiş; eski sürümden sırada kalmıştı, gönderilmedi.")?;
            if let Some(a) = &son {
                kayit.atlandi(&k.id, &k.ad, a, "Yeni gönderim yapısına geçiş; bu zaman için gönderilmedi.")?;
            }
            kayit.imza_yaz(&k.id, &imza)?;
            let iptal = if iptal > 0 { format!(" Eski sürümden sırada kalan {iptal} kayıt iptal edildi.") } else { String::new() };
            tracing::info!(
                "Mail '{}' yeni gönderim yapısına geçirildi; geçişte mail gönderilmedi.{iptal} Bundan sonra her gönderimde koşula o an uyan tüm kayıtlar gider. Gönderim: {}; sonraki zamanlanmış gönderim: {}.",
                k.ad,
                gonderim_metni(k),
                sonraki_metni(k, simdi)
            );
            Ok(true)
        }
        onceki => {
            // Az önce geçmiş zamanlanmış gönderim ayrıca yapılmaz: değişiklik maili zaten gidiyor.
            if let Some(a) = &son {
                kayit.atlandi(&k.id, &k.ad, a, "Bu zamandan sonra mail tanımı değişti ve hemen gönderildi.")?;
            }
            kayit.kuyruga_al(&k.id, &k.ad, &degisiklik_anahtari(simdi))?;
            kayit.imza_yaz(&k.id, &imza)?;
            tracing::info!(
                "Mail '{}' {}; koşula şu an uyan tüm kayıtlar hemen gönderilecek. Gönderim: {}; sonraki zamanlanmış gönderim: {}.",
                k.ad,
                if onceki.is_none() { "aktif edildi" } else { "tanımı değişti" },
                gonderim_metni(k),
                sonraki_metni(k, simdi)
            );
            Ok(true)
        }
    }
}

/// Alıcı listesi: geçerli adresler (Kime, CC) ve kayıt için özet.
struct Alicilar {
    kime: Vec<lettre::message::Mailbox>,
    bilgi: Vec<lettre::message::Mailbox>,
    ozet: String,
    gecersiz: Vec<String>,
}

fn alicilari_coz(k: &Kural) -> Alicilar {
    let kime_metin = adresleri_bol(&k.sabit_alicilar);
    let bilgi_metin = adresleri_bol(&k.bilgi_alicilar);
    let mut gecerli = Vec::new();
    let mut a = Alicilar { kime: Vec::new(), bilgi: Vec::new(), ozet: String::new(), gecersiz: Vec::new() };
    for (adr, cc) in kime_metin.iter().map(|x| (x, false)).chain(bilgi_metin.iter().map(|x| (x, true))) {
        match mail::adres(adr) {
            Ok(m) => {
                gecerli.push(adr.clone());
                if cc { a.bilgi.push(m) } else { a.kime.push(m) }
            }
            Err(_) => a.gecersiz.push(adr.clone()),
        }
    }
    a.ozet = gecerli.join(", ");
    if !a.gecersiz.is_empty() {
        a.ozet.push_str(&format!(" (geçersiz, atlandı: {})", a.gecersiz.join(", ")));
    }
    a
}

/// Bir gönderimin (bir veya birden çok kuyruk kaydı) sonucu.
enum Sonuc {
    Devam,
    /// SMTP sunucusu kullanılamıyor: bu turda başka gönderim denenmez.
    Dur,
}

/// Maili gönderir ve sonucu kuyruk kayıtlarına yazar.
async fn gonder_ve_yaz(
    d: &mut Durum,
    k: &Kural,
    bekleyenler: &[Bekleyen],
    a: &Alicilar,
    icerik: &sablon::Icerik,
    logo: Option<&mail::Logo>,
    ne: &str,
) -> Result<Sonuc> {
    let idler: Vec<i64> = bekleyenler.iter().map(|b| b.id).collect();
    if a.kime.is_empty() && a.bilgi.is_empty() {
        let neden = if a.gecersiz.is_empty() {
            "Alıcı yok (Kime ve Bilgi alanları boş)".to_string()
        } else {
            format!("Geçerli alıcı yok: {}", a.gecersiz.join(", "))
        };
        d.kayit.toplu(|t| idler.iter().try_for_each(|&id| t.basarisiz(id, &neden, &a.ozet, None)))?;
        tracing::warn!("Mail '{}': {ne}: {neden}", k.ad);
        return Ok(Sonuc::Devam);
    }
    if !a.gecersiz.is_empty() {
        tracing::warn!("Mail '{}': {ne}: geçersiz adres atlandı: {}", k.ad, a.gecersiz.join(", "));
    }
    d.kayit.toplu(|t| idler.iter().try_for_each(|&id| t.gonderimde(id)))?;
    let gonderici = d.gonderici.as_ref().expect("gönderici var");
    let sonuc = gonderici.gonder(&a.kime, &a.bilgi, icerik, logo).await;
    let deneme = bekleyenler.iter().map(|b| b.deneme).max().unwrap_or(0);
    match sonuc {
        Ok(()) => {
            d.kayit.toplu(|t| idler.iter().try_for_each(|&id| t.gonderildi(id, &a.ozet)))?;
            d.smtp_adim = SMTP_BEKLEME_ILK;
            let ekler = if icerik.ekler.is_empty() {
                "ek yok".to_string()
            } else {
                icerik.ekler.iter().map(|e| format!("{} ({} KB)", e.ad, e.veri.len().div_ceil(1024))).collect::<Vec<_>>().join(", ")
            };
            tracing::info!("Mail '{}': {ne} gönderildi. Alıcılar: {}. Konu: {}. Ekler: {ekler}.", k.ad, a.ozet, icerik.konu);
            Ok(Sonuc::Devam)
        }
        Err(GonderimHatasi::Sunucu(m)) => {
            let sn = d.smtp_adim.as_secs() as i64;
            let neden = format!("SMTP sunucusu kullanılamadı, {sn} sn sonra tekrar denenecek: {m}");
            d.kayit.toplu(|t| idler.iter().try_for_each(|&id| t.geri_al(id, &neden, sn)))?;
            tracing::error!("{neden}");
            d.smtp_bekle = Some(Instant::now() + d.smtp_adim);
            d.smtp_adim = (d.smtp_adim * 2).min(SMTP_BEKLEME_AZAMI);
            Ok(Sonuc::Dur)
        }
        Err(GonderimHatasi::Gecici(m)) => {
            if deneme + 1 < d.yap.servis.azami_deneme {
                let sn = tekrar_bekleme(deneme + 1);
                d.kayit.toplu(|t| idler.iter().try_for_each(|&id| t.basarisiz(id, &format!("geçici hata: {m}"), &a.ozet, Some(sn))))?;
                tracing::warn!("Mail '{}': {ne}: geçici hata: {m}; {sn} sn sonra tekrar denenecek", k.ad);
            } else {
                let neden = format!("deneme hakkı bitti: {m}");
                d.kayit.toplu(|t| idler.iter().try_for_each(|&id| t.basarisiz(id, &neden, &a.ozet, None)))?;
                tracing::error!("Mail '{}': {ne}: {neden}", k.ad);
            }
            Ok(Sonuc::Devam)
        }
        Err(GonderimHatasi::Kalici(m)) => {
            d.kayit.toplu(|t| idler.iter().try_for_each(|&id| t.basarisiz(id, &format!("kalıcı hata: {m}"), &a.ozet, None)))?;
            tracing::error!("Mail '{}': {ne}: gönderilemedi: {m}", k.ad);
            Ok(Sonuc::Devam)
        }
    }
}

/// Veritabanı okumasını süre sınırıyla yapar. Bağlantı sorunu `Err`,
/// kurala özgü sorun `Ok(Err)` döner.
async fn sinirli<T>(f: impl std::future::Future<Output = Result<T>>) -> Result<Result<T, String>> {
    match tokio::time::timeout(SATIR_ZAMAN_ASIMI, f).await {
        Err(_) => anyhow::bail!("Veritabanı {} sn içinde yanıt vermedi", SATIR_ZAMAN_ASIMI.as_secs()),
        Ok(Err(e)) if baglanti_koptu(&e) => Err(e),
        Ok(Err(e)) => Ok(Err(format!("{e:#}"))),
        Ok(Ok(v)) => Ok(Ok(v)),
    }
}

fn hepsini_ertele(d: &Durum, bekleyenler: &[Bekleyen], neden: &str, sn: i64) -> Result<()> {
    d.kayit.toplu(|t| bekleyenler.iter().try_for_each(|b| t.ertele(b.id, neden, sn)))
}

/// Liste mailinin kolonları: seçilenler (başlıklarıyla) veya seçim yoksa tümü.
fn sutunlar(k: &Kural, bicimler: &HashMap<String, vt::Bicim>, tum: &[String]) -> Vec<ek::Sutun> {
    let bicim = |x: &str| bicimler.get(x).copied().unwrap_or(vt::Bicim::Metin);
    if k.mail_kolonlari.is_empty() {
        tum.iter().map(|x| ek::Sutun { kolon: x.clone(), baslik: x.clone(), bicim: bicim(x) }).collect()
    } else {
        k.mail_kolonlari
            .iter()
            .map(|m| ek::Sutun { kolon: m.kolon.clone(), baslik: m.gorunen_baslik().to_string(), bicim: bicim(&m.kolon) })
            .collect()
    }
}

/// Kuyruktaki kayıtları kural kural gönderir. SMTP sunucusu kullanılamazsa
/// kalanlar bekletilir; servis durdurulursa sıradakine geçmeden çıkılır.
async fn kuyrugu_gonder(d: &mut Durum, dur: &watch::Receiver<bool>) -> Result<()> {
    if d.smtp_bekle.is_some_and(|t| Instant::now() < t) {
        return Ok(());
    }
    let kurallar = d.kayit.bekleyen_kurallar()?;
    if kurallar.is_empty() {
        return Ok(());
    }
    if d.gonderici.is_none() {
        tracing::warn!("{} mailin bekleyen gönderimi var ama SMTP ayarı kullanılamıyor", kurallar.len());
        return Ok(());
    }
    let azami = d.yap.servis.tur_basina_azami_mail.max(1);
    let mut giden: u32 = 0;
    let logo = mail::logo_yukle(&d.yap.kurum);

    for kural_id in kurallar {
        if giden >= azami || *dur.borrow() {
            break;
        }
        let Some(k) = d.yap.kurallar.iter().find(|k| k.id == kural_id).cloned() else {
            let b = d.kayit.siradakiler(&kural_id, 100_000)?;
            d.kayit.toplu(|t| b.iter().try_for_each(|x| t.iptal(x.id, "Mail tanımı silinmiş")))?;
            continue;
        };
        let mut bekleyenler = d.kayit.siradakiler(&k.id, 100)?;
        if bekleyenler.is_empty() {
            continue;
        }
        if !k.aktif {
            // Kuyruğu tıkamasın diye ertelenir; kural açılınca gönderilir.
            hepsini_ertele(d, &bekleyenler, "Mail pasif; açılınca gönderilir", 300)?;
            continue;
        }
        let c = d.istemci.as_ref().expect("bağlı");
        let plan = match sinirli(vt::planla(c, &k)).await? {
            Ok(p) => p,
            Err(e) => {
                tracing::error!("Mail '{}' hazırlanamadı, gönderim erteleniyor: {e}", k.ad);
                hepsini_ertele(d, &bekleyenler, &format!("Mail hazırlanamadı: {e}"), 120)?;
                continue;
            }
        };
        // Sırada birden çok gönderim varsa (ör. tanım değişikliği ve zamanlanmış) tek mail gider:
        // içerik her durumda koşula şu an uyan kayıtların tamamıdır.
        let son = bekleyenler.pop().expect("boş değil");
        if !bekleyenler.is_empty() {
            d.kayit.toplu(|t| bekleyenler.iter().try_for_each(|b| t.iptal(b.id, "Aynı anda başka bir gönderim yapıldı; tek mail gönderildi")))?;
        }
        let neden = if son.satir_anahtari.starts_with("degisiklik:") {
            "tanım değişikliği"
        } else if son.satir_anahtari.starts_with("anlik:") {
            "yeni kayıt bildirimi"
        } else {
            "zamanlanmış gönderim"
        };
        let c = d.istemci.as_ref().expect("bağlı");
        let satirlar = match sinirli(vt::eslesenler(c, &plan)).await? {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("Mail '{}' hazırlanamadı, erteleniyor: {e}", k.ad);
                d.kayit.ertele(son.id, &format!("Kayıtlar okunamadı: {e}"), 300)?;
                continue;
            }
        };
        d.kayit.kural_izleme_yaz(&k.id, satirlar.len())?;
        if satirlar.is_empty() && !k.bos_rapor_gonder {
            d.kayit.iptal(son.id, &format!("Koşula uyan kayıt yok; mail gönderilmedi ({neden}). {}", k.secim_ozeti()))?;
            tracing::info!("Mail '{}' ({neden}): koşula uyan kayıt yok, mail gönderilmedi (\"Koşula uyan kayıt yoksa da gönder\" kapalı).", k.ad);
            continue;
        }
        let degerler: Vec<&sablon::Degerler> = satirlar.iter().map(|s| &s.degerler).collect();
        let a = alicilari_coz(&k);
        let sutunlar = sutunlar(&k, &plan.bicimler, &plan.kolonlar);
        if sutunlar.len() > sablon::GENIS_TABLO_KOLON && !satirlar.is_empty() {
            tracing::info!(
                "Mail '{}': tablo çok geniş ({} kolon); mailde ilk {} kolon gösterilir, PDF eklenmez, tamamı Excel dosyasındadır. Mailler sayfasında gösterilecek kolonları seçebilirsiniz.",
                k.ad,
                sutunlar.len(),
                sablon::GENIS_GORUNEN_KOLON
            );
        }
        let icerik = sablon::olustur_liste(
            &d.yap.kurum,
            &k,
            &sutunlar,
            &degerler,
            logo.as_ref(),
            d.yap.smtp.azami_bayt(),
        );
        giden += 1;
        let ne = format!("{neden} maili ({} kayıt)", satirlar.len());
        if let Sonuc::Dur = gonder_ve_yaz(d, &k, std::slice::from_ref(&son), &a, &icerik, logo.as_ref(), &ne).await? {
            return Ok(());
        }
    }
    Ok(())
}

/// Arayüz için: veritabanı bağlantısını dener.
/// Arayüz için bağlantı testi: kullanıcı adı, süper kullanıcı mı, görülebilen tablo/view sayısı.
pub async fn vt_test(yap: &Yapilandirma) -> Result<(String, bool, usize)> {
    let c = vt::baglan(&yap.veritabani).await?;
    let r = c
        .query_one("SELECT current_user::text, COALESCE((SELECT rolsuper FROM pg_roles WHERE rolname = current_user), false)", &[])
        .await?;
    Ok((r.get(0), r.get(1), vt::tablolar(&c).await?.len()))
}

/// Arayüz için: görülebilen tablo ve view'ler.
pub async fn tablo_listesi(yap: &Yapilandirma) -> Result<Vec<vt::TabloBilgisi>> {
    let c = vt::baglan(&yap.veritabani).await?;
    vt::tablolar(&c).await
}

/// Arayüz için: kaynağın kolonları (sorgu çalıştırılmaz, sadece doğrulanır)
/// ve tablo kaynağında tek kolonlu birincil anahtar.
pub async fn kaynak_bilgisi(yap: &Yapilandirma, k: &Kural) -> Result<(Vec<vt::Kolon>, Option<String>)> {
    let c = vt::baglan(&yap.veritabani).await?;
    let kolonlar = vt::kolonlar(&c, k).await?;
    let pk = match k.kaynak {
        yapilandirma::KaynakTuru::Tablo => vt::birincil_anahtar(&c, &k.sema, &k.tablo).await.ok().flatten(),
        yapilandirma::KaynakTuru::Sorgu => None,
    };
    Ok((kolonlar, pk))
}

/// Arayüz için: kuralın şu an koşulu sağlayan kayıt sayısı; 0 ise koşul koşul döküm.
pub async fn eslesen_sayisi(yap: &Yapilandirma, k: &Kural) -> Result<vt::Sayim> {
    let c = vt::baglan(&yap.veritabani).await?;
    let plan = vt::planla(&c, k).await?;
    vt::sayim(&c, &plan).await
}

/// Arayüz için: kuralın mailini koşula uyan gerçek kayıtlarla, yalnızca test
/// adresine gönderir (Kime ve CC'ye gitmez, gönderim kaydı tutulmaz).
/// Koşula uyan kayıt yoksa "[kolon]" değerleriyle gönderilir. Dönen değer:
/// maile konan gerçek kayıt sayısı (0: kayıt bulunamadı, örnek değerler kullanıldı).
pub async fn ornek_gonder(yap: &Yapilandirma, k: &Kural, alici: &str) -> Result<usize> {
    let logo = mail::logo_yukle(&yap.kurum);
    let c = vt::baglan(&yap.veritabani).await?;
    let plan = vt::planla(&c, k).await?;
    let mut k = k.clone();
    let satirlar = vt::eslesenler(&c, &plan).await?;
    let adet = satirlar.len();
    k.konu = if adet > 0 { format!("[Örnek] {}", k.konu) } else { format!("[Örnek – koşula uyan kayıt yok] {}", k.konu) };
    let sutunlar = sutunlar(&k, &plan.bicimler, &plan.kolonlar);
    let ornek = sablon::ornek_degerler(&plan.kolonlar);
    let degerler: Vec<&sablon::Degerler> = if adet > 0 { satirlar.iter().map(|s| &s.degerler).collect() } else { vec![&ornek] };
    let icerik = sablon::olustur_liste(&yap.kurum, &k, &sutunlar, &degerler, logo.as_ref(), yap.smtp.azami_bayt());
    test_adresine_gonder(yap, &icerik, logo.as_ref(), alici).await?;
    Ok(adet)
}

async fn test_adresine_gonder(yap: &Yapilandirma, icerik: &sablon::Icerik, logo: Option<&mail::Logo>, alici: &str) -> Result<()> {
    let g = Gonderici::yeni(&yap.smtp)?;
    g.gonder(&[mail::adres(alici)?], &[], icerik, logo)
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))
        .context("Test maili gönderilemedi")
}

/// Arayüz için: SMTP ayarını basit bir test mailiyle dener (veritabanına bağlanmaz).
pub async fn smtp_test(yap: &Yapilandirma, alici: &str) -> Result<()> {
    let k = Kural {
        konu: "MailSender test maili".into(),
        govde: "Bu bir test mailidir. SMTP ayarları doğru çalışıyor.".into(),
        ..Kural::default()
    };
    let logo = mail::logo_yukle(&yap.kurum);
    let icerik = sablon::olustur_kayit(&yap.kurum, &k, &sablon::Degerler::new(), logo.as_ref());
    test_adresine_gonder(yap, &icerik, logo.as_ref(), alici).await
}

#[cfg(test)]
mod testler {
    /// Elle deneme: MS_DENEME_AYAR=<config.toml> ile her mail için sayım ve örnek mail.
    #[test]
    #[ignore]
    fn deneme_ayari() {
        let yol = std::env::var("MS_DENEME_AYAR").expect("MS_DENEME_AYAR gerekli");
        let yap = Yapilandirma::metinden(&std::fs::read_to_string(yol).unwrap()).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for k in &yap.kurallar {
            println!("SAYIM {}: {:?}", k.ad, rt.block_on(eslesen_sayisi(&yap, k)));
            println!("ORNEK {}: {:?}", k.ad, rt.block_on(ornek_gonder(&yap, k, "test@test.local")));
        }
    }

    use super::*;

    #[test]
    fn rapor_zamani_hesabi() {
        use time::macros::datetime;
        let k = Kural { zamanli_gonder: true, rapor_gunleri: vec![1, 2, 3, 4, 5], rapor_saati: "08:30".into(), ..Kural::default() };
        // 2026-12-10 Perşembe
        let an = |t: time::PrimitiveDateTime| t.assume_offset(time::macros::offset!(+3));
        assert_eq!(son_rapor_zamani(&k, an(datetime!(2026-12-10 08:29))), Some(an(datetime!(2026-12-09 08:30))));
        assert_eq!(son_rapor_zamani(&k, an(datetime!(2026-12-10 08:30))), Some(an(datetime!(2026-12-10 08:30))));
        // Pazartesi sabahı: son rapor cuma
        assert_eq!(son_rapor_zamani(&k, an(datetime!(2026-12-14 07:00))), Some(an(datetime!(2026-12-11 08:30))));
        assert_eq!(rapor_anahtari(an(datetime!(2026-12-11 08:30))), "rapor:2026-12-11 08:30");
        let bos = Kural { rapor_gunleri: vec![], ..k.clone() };
        assert_eq!(son_rapor_zamani(&bos, an(datetime!(2026-12-10 09:00))), None);
        assert!(saat_coz("24:00").is_none() && saat_coz("8:05") == Some((8, 5)));
    }

    #[test]
    fn sonraki_zaman() {
        use time::macros::datetime;
        let an = |t: time::PrimitiveDateTime| t.assume_offset(time::macros::offset!(+3));
        let k = Kural { zamanli_gonder: true, rapor_gunleri: vec![1, 2, 3, 4, 5], rapor_saati: "08:30".into(), ..Kural::default() };
        // Cuma 09:00 -> Pazartesi 08:30
        assert_eq!(sonraki_rapor_zamani(&k, an(datetime!(2026-12-11 09:00))), Some(an(datetime!(2026-12-14 08:30))));
        assert_eq!(sonraki_rapor_zamani(&k, an(datetime!(2026-12-11 08:29))), Some(an(datetime!(2026-12-11 08:30))));
        assert_eq!(sonraki_metni(&Kural { zamanli_gonder: false, ..k }, an(datetime!(2026-12-11 08:29))), "yok (zamanlanmış gönderim kapalı)");
    }

    /// Aktif etme ve tanım değişikliği hemen gönderir; değişmeyen tanım,
    /// konu değişikliği ve servis yeniden başlatma göndermez; zamanı gelen
    /// gönderim bir kez alınır; eski sürümün imzası sessizce yenilenir.
    #[test]
    fn zamanlama_ve_degisiklik() {
        use time::macros::datetime;
        let an = |t: time::PrimitiveDateTime| t.assume_offset(time::macros::offset!(+3));
        let kayit = Kayit::bellekte();
        let mut k = Kural { id: "r".into(), ad: "R".into(), aktif: true, tablo: "t".into(), sabit_alicilar: "a@b.c".into(), zamanli_gonder: true, rapor_gunleri: vec![1, 2, 3, 4, 5, 6, 7], rapor_saati: "08:00".into(), ..Kural::default() };
        let durum = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();

        // İlk aktif etme (10:00): hemen gönderim; sabahki 08:00 ayrıca gönderilmez.
        zamanla(&kayit, &k, an(datetime!(2026-12-11 10:00))).unwrap();
        assert_eq!(kayit.durumlar(), durum(&[("degisiklik:2026-12-11 10:00:00", "GONDERILECEK"), ("rapor:2026-12-11 08:00", "ATLANDI")]));
        // Değişiklik yok, konu değişti: yeni gönderim yok.
        k.konu = "yeni konu".into();
        zamanla(&kayit, &k, an(datetime!(2026-12-11 10:01))).unwrap();
        assert_eq!(kayit.durumlar().len(), 2);
        // Alıcı değişti: hemen gönderim.
        k.sabit_alicilar = "a@b.c, d@e.f".into();
        zamanla(&kayit, &k, an(datetime!(2026-12-11 10:02))).unwrap();
        assert_eq!(kayit.durumlar().len(), 3);
        // Ertesi gün 08:00: zamanlanmış gönderim bir kez.
        zamanla(&kayit, &k, an(datetime!(2026-12-12 08:00))).unwrap();
        zamanla(&kayit, &k, an(datetime!(2026-12-12 08:01))).unwrap();
        assert_eq!(kayit.durumlar().iter().filter(|(a, _)| a == "rapor:2026-12-12 08:00").count(), 1);
        assert_eq!(kayit.durumlar().len(), 4);

        // Eski sürümden kalan imza: gönderim yok, geçmiş zaman atlanır.
        let eski = Kayit::bellekte();
        eski.imza_yaz("r", "tablo\u{1f}public\u{1f}t\u{1e}YeniKayitlar\u{1f}id\u{1e}").unwrap();
        eski.kuyruga_al("r", "R", "4512").unwrap();
        zamanla(&eski, &k, an(datetime!(2026-12-11 15:50))).unwrap();
        assert_eq!(eski.durumlar(), durum(&[("4512", "IPTAL"), ("rapor:2026-12-11 08:00", "ATLANDI")]));
        assert_eq!(eski.baslangic_imzasi("r").unwrap(), Some(k.tanim_imzasi()));
        zamanla(&eski, &k, an(datetime!(2026-12-11 15:51))).unwrap();
        assert_eq!(eski.durumlar().len(), 2, "geçişten sonra değişiklik yoksa gönderim yok");
    }

    /// Tanım değiştiği (veya sürüm geçişi yapıldığı) turda veritabanı okunamazsa
    /// sonraki turda eski anahtar listesiyle karşılaştırma yapılmamalı: yoksa
    /// yeni koşulun bütün kayıtları "yeni girdi" sayılır ve fazladan mail gider.
    #[test]
    fn tanim_degisince_anahtar_tabani_sifirlanir() {
        use time::macros::datetime;
        let an = |t: time::PrimitiveDateTime| t.assume_offset(time::macros::offset!(+3));
        let anahtarlar = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let mut k = Kural { id: "r".into(), ad: "R".into(), aktif: true, tablo: "t".into(), anahtar_kolon: "id".into(), sabit_alicilar: "a@b.c".into(), ..Kural::default() };
        let mut kayit = Kayit::bellekte();
        assert!(tanimi_isle(&kayit, &k, an(datetime!(2026-12-11 10:00))).unwrap());
        assert_eq!(kayit.anahtarlari_guncelle("r", &anahtarlar(&["1", "2"]), true).unwrap(), None);
        assert_eq!(kayit.anahtarlari_guncelle("r", &anahtarlar(&["1", "2"]), false).unwrap(), Some(vec![]));
        // Koşul değişti; bu turda veritabanı okunamadı (anahtarlar güncellenemedi).
        k.kosullar.push(yapilandirma::Kosul { kolon: "durum".into(), islem: yapilandirma::Islem::Esit, deger: "ONAY".into(), birim: None });
        assert!(tanimi_isle(&kayit, &k, an(datetime!(2026-12-11 10:05))).unwrap());
        // Sonraki tur: tanım aynı, veritabanı okundu. Yeni koşulun kayıtları "yeni" sayılmamalı.
        assert!(!tanimi_isle(&kayit, &k, an(datetime!(2026-12-11 10:06))).unwrap());
        assert_eq!(kayit.anahtarlari_guncelle("r", &anahtarlar(&["7", "8", "9"]), false).unwrap(), None, "fazladan mail gitmemeli");
        // Bundan sonra gerçekten yeni giren kayıt tanınır.
        assert_eq!(kayit.anahtarlari_guncelle("r", &anahtarlar(&["7", "8", "9", "10"]), false).unwrap(), Some(anahtarlar(&["10"])));

        // Sürüm geçişi de aynı: eski imza sessizce benimsenir, taban da sıfırlanır.
        let mut eski = Kayit::bellekte();
        eski.imza_yaz("r", "tablo\u{1f}public\u{1f}t\u{1e}YeniKayitlar\u{1f}id\u{1e}").unwrap();
        assert_eq!(eski.anahtarlari_guncelle("r", &anahtarlar(&["1"]), true).unwrap(), None);
        assert!(tanimi_isle(&eski, &k, an(datetime!(2026-12-11 15:50))).unwrap());
        assert!(!tanimi_isle(&eski, &k, an(datetime!(2026-12-11 15:51))).unwrap());
        assert_eq!(eski.anahtarlari_guncelle("r", &anahtarlar(&["1", "2", "3"]), false).unwrap(), None, "geçişte mail gitmemeli");
        assert!(eski.durumlar().iter().all(|(a, _)| !a.starts_with("degisiklik:") && !a.starts_with("anlik:")));
    }

    #[test]
    fn bekleme() {
        assert_eq!(tekrar_bekleme(1), 60);
        assert_eq!(tekrar_bekleme(2), 120);
        assert_eq!(tekrar_bekleme(7), 3600);
        assert_eq!(tekrar_bekleme(30), 3600);
    }
}
