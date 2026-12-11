//! Servisin ana döngüsü.
//!
//! Her turda:
//! 1. config.toml değiştiyse yeniden okunur (servisi yeniden başlatmak gerekmez).
//! 2. Kayıt izleyen kurallar (yeni kayıtlar geldikçe tek liste maili)
//!    için koşulu sağlayan kayıtlar okunur.
//!    - Kural ilk kez çalışıyorsa (veya kaynak/anahtar/koşul değiştiyse) o an
//!      koşulu sağlayan kayıtlar ATLANDI olur; mail gitmez.
//!    - Yeni kayıt, `bekleme_sn` boyunca değişmeden koşulu sağlarsa kuyruğa alınır.
//!    Rapor kurallarında zamanı gelen rapor kuyruğa alınır (veritabanı okunmaz).
//! 3. Kuyruk kural kural gönderilir; en fazla `tur_basina_azami_mail` mail.
//!    Göndermeden hemen önce kayıtlar yeniden okunur; artık koşulu
//!    sağlamayanlar IPTAL olur.
//!
//! Bir kayıt bir kural için en fazla bir kez mail alır: koşuldan çıkıp
//! yeniden girse de tekrar gönderilmez. Hiç gönderilmeden iptal olan kayıt
//! (gönderim anında koşuldan çıkmıştı) koşula yeniden uyarsa tekrar listelenir.
//!
//! Log dosyası servisin ne yaptığının tam kaydıdır: ayar değişiklikleri (hangi
//! mailde ne değişti), kural başlatma, koşula uyan kayıt sayısındaki değişim,
//! kuyruğa alınan kayıtlar, gönderilen mailler (alıcı, kayıt sayısı, ekler),
//! hatalar ve her mail için düzenli "izleniyor" satırı. Şifre, kayıt değerleri
//! ve mail içeriği loglanmaz.

use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result};
use tokio::sync::watch;
use tokio_postgres::Client;

use crate::{
    ek,
    kayit::{Baslangic, Bekleyen, Kayit},
    mail::{self, GonderimHatasi, Gonderici},
    sablon,
    vt,
    yapilandirma::{self, GonderimTuru, Kural, Yapilandirma, adresleri_bol, saat_coz},
};

const TUR_ZAMAN_ASIMI: Duration = Duration::from_secs(600);
const YENIDEN_BAGLANMA: Duration = Duration::from_secs(30);
const SATIR_ZAMAN_ASIMI: Duration = Duration::from_secs(90);
/// Tek liste mailinde en fazla bu kadar kayıt (koşulun üst sınırıyla aynı): kayıtlar bölünmez.
const LISTE_AZAMI: u32 = vt::AZAMI_SATIR as u32;
/// Bu süreden daha eski rapor zamanı gönderilmez (servis o saatte kapalıydı).
const RAPOR_GECIKME_SINIRI: i64 = 12 * 3600;
/// SMTP sunucusu düzeyinde hata sonrası bekleme: 1 dk'dan başlar, 15 dk'ya kadar katlanır.
const SMTP_BEKLEME_ILK: Duration = Duration::from_secs(60);
const SMTP_BEKLEME_AZAMI: Duration = Duration::from_secs(900);

/// Her mail için logdaki "izleniyor" satırı bu aralıkla yazılır.
const NABIZ_ARALIGI: Duration = Duration::from_secs(600);
/// Logda listelenen kayıt anahtarı sayısı (fazlası "… ve N kayıt daha").
const LOG_ANAHTAR_AZAMI: usize = 20;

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
    /// (kural, anahtar) -> (parmak izi, ilk görülme)
    izlenen: HashMap<(String, String), (String, Instant)>,
    /// SMTP sunucusu hata verdiyse: bu zamana kadar gönderim denenmez; sonraki bekleme.
    smtp_bekle: Option<Instant>,
    smtp_adim: Duration,
    /// Kural -> son loglanan hata (aynı hata her turda loglanmasın).
    kural_hatalari: HashMap<String, String>,
    /// Kural -> son loglanan "koşula uyan kayıt" sayısı (değişince loglanır).
    eslesen_sayilari: HashMap<String, usize>,
    /// Kural -> (son "izleniyor" satırı, o zamandan beri kontrol sayısı, kuyruğa alınan).
    nabiz: HashMap<String, (Instant, usize, usize)>,
}

/// Anahtar listesini loga sığacak kadar yazar.
fn anahtar_listesi(v: &[String]) -> String {
    let mut m = v.iter().take(LOG_ANAHTAR_AZAMI).cloned().collect::<Vec<_>>().join(", ");
    if v.len() > LOG_ANAHTAR_AZAMI {
        m.push_str(&format!(" … ve {} kayıt daha", v.len() - LOG_ANAHTAR_AZAMI));
    }
    m
}

fn tur_adi(k: &Kural) -> &'static str {
    match k.gonderim {
        GonderimTuru::Rapor => "zamanlanmış rapor",
        _ => "yeni kayıtlar geldikçe",
    }
}

/// Mail tanımının loga yazılan özeti (şifre veya kayıt değeri içermez).
fn kural_ozeti(k: &Kural) -> String {
    let mut m = format!("{}; tür: {}", k.secim_ozeti().trim_end_matches('.'), tur_adi(k));
    match k.gonderim {
        GonderimTuru::Rapor => m.push_str(&format!(" (günler {:?}, saat {})", k.rapor_gunleri, k.rapor_saati.trim())),
        _ => {
            m.push_str(&format!("; anahtar kolon: {}", k.anahtar_kolon));
            m.push_str(if k.mevcutlara_gonder { "; mevcut kayıtlara da gönder: açık" } else { "; mevcut kayıtlara da gönder: kapalı" });
        }
    }
    let kime = adresleri_bol(&k.sabit_alicilar).len();
    let cc = adresleri_bol(&k.bilgi_alicilar).len();
    m.push_str(&format!("; alıcı: {kime} Kime, {cc} CC"));
    m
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
        if e.gonderim != y.gonderim || e.rapor_gunleri != y.rapor_gunleri || e.rapor_saati != y.rapor_saati || e.bos_rapor_gonder != y.bos_rapor_gonder {
            alanlar.push("gönderim türü veya rapor zamanı".into());
        }
        if e.anahtar_kolon != y.anahtar_kolon || e.bekleme_sn != y.bekleme_sn {
            alanlar.push("anahtar kolon veya bekleme süresi".into());
        }
        if e.mevcutlara_gonder != y.mevcutlara_gonder {
            alanlar.push(format!("mevcut kayıtlara da gönder ({})", if y.mevcutlara_gonder { "açıldı" } else { "kapatıldı" }));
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
        let yeniden = if e.secim_imzasi() != y.secim_imzasi() && y.aktif {
            if y.gonderim == GonderimTuru::Rapor {
                " Seçim değiştiği için mail yeniden başlatılacak; ilk rapor bir sonraki rapor saatinde."
            } else if y.mevcutlara_gonder {
                " Seçim değiştiği için mail yeniden başlatılacak; koşula şu an uyan ve daha önce gönderilmemiş kayıtlar gönderilecek."
            } else {
                " Seçim değiştiği için mail yeniden başlatılacak; koşula şu an uyan kayıtlar atlanacak, yalnızca bundan sonra koşula girenler gönderilecek."
            }
        } else {
            ""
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
        tracing::warn!("{n} kayıt gönderim sırasında kalmıştı; HATA yapıldı (sonuç bilinmiyor)");
    }
    let mut d = Durum {
        yap: Yapilandirma::default(),
        yap_zamani: None,
        hatali_zaman: None,
        yuklendi: false,
        gonderici: None,
        istemci: None,
        kayit,
        izlenen: HashMap::new(),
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
                        tracing::info!("SMTP ayarı değişti; bekleyen {n} kayıt hemen denenecek");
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
    if !d.yap.kurallar.iter().any(|k| k.aktif) {
        return Ok(());
    }

    // 2) Veritabanı
    if d.istemci.is_none() {
        d.istemci = Some(vt::baglan(&d.yap.veritabani).await?);
        tracing::info!("Veritabanına bağlanıldı");
    }
    let c = d.istemci.as_ref().expect("bağlı");

    // 3) Kurallar
    let mut gorulen = HashSet::new();
    let kurallar: Vec<Kural> = d.yap.kurallar.iter().filter(|k| k.aktif).cloned().collect();
    for k in &kurallar {
        let sonuc = if k.gonderim == GonderimTuru::Rapor {
            rapor_zamani(&mut d.kayit, k)
        } else {
            match kurali_isle(c, &mut d.kayit, &mut d.izlenen, &mut gorulen, k).await {
                Ok((n, alinan)) => {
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
                    let nb = d.nabiz.entry(k.id.clone()).or_insert((Instant::now(), 0, 0));
                    nb.1 += 1;
                    nb.2 += alinan;
                    if nb.0.elapsed() >= NABIZ_ARALIGI {
                        let dk = nb.0.elapsed().as_secs() / 60;
                        let ne = if nb.2 == 0 {
                            "yeni kayıt yok; koşula uyan kayıtların hepsi daha önce listelendi veya atlandı".to_string()
                        } else {
                            format!("{} kayıt kuyruğa alındı", nb.2)
                        };
                        tracing::info!("Mail '{}' izleniyor: son {dk} dk'da {} kontrol, koşula uyan {n} kayıt, {ne}.", k.ad, nb.1);
                        *nb = (Instant::now(), 0, 0);
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            }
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
    d.izlenen.retain(|anahtar, _| gorulen.contains(anahtar));
    Ok(())
}

fn yerel_simdi() -> time::OffsetDateTime {
    time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc())
}

/// Şu andan önceki (veya şu anki) en son rapor zamanı. Gün listesi boşsa None.
fn son_rapor_zamani(k: &Kural, simdi: time::OffsetDateTime) -> Option<time::OffsetDateTime> {
    let (sa, dk) = saat_coz(&k.rapor_saati)?;
    let saat = time::Time::from_hms(sa, dk, 0).ok()?;
    (0..8).find_map(|geri| {
        let gun = simdi.date().checked_sub(time::Duration::days(geri))?;
        let an = gun.with_time(saat).assume_offset(simdi.offset());
        (k.rapor_gunleri.contains(&gun.weekday().number_from_monday()) && an <= simdi).then_some(an)
    })
}

fn rapor_anahtari(an: time::OffsetDateTime) -> String {
    let f = time::macros::format_description!("rapor:[year]-[month]-[day] [hour]:[minute]");
    an.format(&f).unwrap_or_default()
}

/// Rapor kuralı: zamanı gelmiş raporu kuyruğa alır.
fn rapor_zamani(kayit: &mut Kayit, k: &Kural) -> Result<()> {
    if saat_coz(&k.rapor_saati).is_none() {
        anyhow::bail!("Rapor saati geçersiz: '{}' (SS:DD olmalı, ör. 08:30)", k.rapor_saati);
    }
    let simdi = yerel_simdi();
    let son = son_rapor_zamani(k, simdi).filter(|an| (simdi - *an).whole_seconds() <= RAPOR_GECIKME_SINIRI);
    let imza = k.secim_imzasi();
    if kayit.baslangic_imzasi(&k.id)?.as_deref() != Some(imza.as_str()) {
        // Kural yeni açıldı veya değişti: zamanı geçmiş rapor hemen gönderilmez.
        let anahtarlar: Vec<String> = son.map(rapor_anahtari).into_iter().collect();
        kayit.baslat(&k.id, &k.ad, &imza, &anahtarlar, false, "Mail bu rapor saatinden sonra açıldı veya değişti; rapor bir sonraki saatte gönderilir.")?;
        tracing::info!("Rapor '{}' başlatıldı; ilk rapor bir sonraki rapor saatinde. {}", k.ad, kural_ozeti(k));
        return Ok(());
    }
    if let Some(an) = son {
        let anahtar = rapor_anahtari(an);
        if kayit.kuyruga_al(&k.id, &k.ad, &anahtar)? {
            tracing::info!("Rapor '{}': {} raporu kuyruğa alındı", k.ad, &anahtar[6..]);
        }
    }
    Ok(())
}

async fn kurali_isle(
    c: &Client,
    kayit: &mut Kayit,
    izlenen: &mut HashMap<(String, String), (String, Instant)>,
    gorulen: &mut HashSet<(String, String)>,
    k: &Kural,
) -> Result<(usize, usize)> {
    let plan = vt::planla(c, k).await?;
    let imza = k.secim_imzasi();

    if kayit.baslangic_imzasi(&k.id)?.as_deref() != Some(imza.as_str()) {
        let anahtarlar = vt::eslesen_anahtarlar(c, &plan, &k.anahtar_kolon).await?;
        let gonder = k.mevcutlara_gonder;
        let b = kayit.baslat(&k.id, &k.ad, &imza, &anahtarlar, gonder, "Mail açıldığında veya koşulu değiştiğinde kayıt zaten koşulu sağlıyordu; gönderilmedi.")?;
        tracing::info!("Mail '{}' başlatıldı: {}", k.ad, baslangic_metni(anahtarlar.len(), &b));
        return Ok((anahtarlar.len(), b.kuyruga));
    }

    let bilinen = kayit.bilinen_anahtarlar(&k.id)?;
    let mut alinan: Vec<String> = Vec::new();
    if k.bekleme_sn == 0 {
        let anahtarlar = vt::eslesen_anahtarlar(c, &plan, &k.anahtar_kolon).await?;
        for a in anahtarlar.iter().filter(|a| !bilinen.contains(*a)) {
            if kayit.kayit_kuyruga_al(&k.id, &k.ad, a)? {
                alinan.push(a.clone());
            }
        }
        kuyruk_logu(k, &alinan);
        return Ok((anahtarlar.len(), alinan.len()));
    }

    // Bekleme süresi: kayıt bu süre boyunca değişmeden koşulu sağlamalı.
    let bekleme = Duration::from_secs(k.bekleme_sn);
    let satirlar = vt::eslesenler(c, &plan).await?;
    let eslesen: HashSet<&str> = satirlar.iter().map(|s| s.anahtar.as_str()).collect();
    let eslesen = eslesen.len();
    let mut izler: HashMap<&str, Vec<String>> = HashMap::new();
    for s in satirlar.iter().filter(|s| !bilinen.contains(&s.anahtar)) {
        izler.entry(&s.anahtar).or_default().push(s.parmak_izi(&plan.kolonlar));
    }
    for (a, mut parcalar) in izler {
        // Aynı anahtarlı birden çok satır (join) varsa izler sıralanıp birleştirilir:
        // sorgu sırası her seferinde aynı olmayabilir.
        parcalar.sort();
        let iz = parcalar.join("\u{1e}");
        let anahtar = (k.id.clone(), a.to_string());
        gorulen.insert(anahtar.clone());
        let giris = izlenen.entry(anahtar).or_insert_with(|| (iz.clone(), Instant::now()));
        if giris.0 != iz {
            *giris = (iz, Instant::now());
        }
        if giris.1.elapsed() >= bekleme && kayit.kayit_kuyruga_al(&k.id, &k.ad, a)? {
            alinan.push(a.to_string());
        }
    }
    kuyruk_logu(k, &alinan);
    Ok((eslesen, alinan.len()))
}

fn kuyruk_logu(k: &Kural, alinan: &[String]) {
    if !alinan.is_empty() {
        tracing::info!("Mail '{}': koşula yeni uyan {} kayıt kuyruğa alındı: {}", k.ad, alinan.len(), anahtar_listesi(alinan));
    }
}

/// Kural başlatılınca loga yazılan açıklama.
fn baslangic_metni(eslesen: usize, b: &Baslangic) -> String {
    let mut m = format!("koşulu şu an sağlayan {eslesen} kayıt var");
    if b.kuyruga > 0 {
        m.push_str(&format!("; {} tanesi kuyruğa alındı, ilk kontrolde tek mailde gönderilecek", b.kuyruga));
    }
    if b.atlanan > 0 {
        m.push_str(&format!(
            "; {} tanesi ATLANDI (\"Koşula şu an uyan kayıtlara da gönder\" kapalı; bunlara mail gitmez, yalnızca bundan sonra koşula girenler gönderilir)",
            b.atlanan
        ));
    }
    if b.onceden > 0 {
        m.push_str(&format!("; {} tanesi bu mailde daha önce listelendiği için tekrar gönderilmeyecek", b.onceden));
    }
    m.push('.');
    m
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
            let anahtarlar: Vec<String> = bekleyenler.iter().map(|b| b.satir_anahtari.clone()).collect();
            tracing::info!(
                "Mail '{}': {ne} gönderildi. Alıcılar: {}. Konu: {}. Ekler: {ekler}. Kayıtlar: {}",
                k.ad,
                a.ozet,
                icerik.konu,
                anahtar_listesi(&anahtarlar)
            );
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
        tracing::warn!("{} kuralın bekleyen maili var ama SMTP ayarı kullanılamıyor", kurallar.len());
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
        let limit = match k.gonderim {
            GonderimTuru::YeniKayitlar => LISTE_AZAMI,
            GonderimTuru::Rapor => 100,
        };
        let bekleyenler = d.kayit.siradakiler(&k.id, limit)?;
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

        match k.gonderim {
            GonderimTuru::YeniKayitlar => {
                let anahtarlar: Vec<String> = bekleyenler.iter().map(|b| b.satir_anahtari.clone()).collect();
                let c = d.istemci.as_ref().expect("bağlı");
                let satirlar = match sinirli(vt::anahtarlarla(c, &plan, &k.anahtar_kolon, &anahtarlar)).await? {
                    Ok(s) => s,
                    Err(e) => {
                        tracing::error!("Mail '{}': kayıtlar okunamadı, erteleniyor: {e}", k.ad);
                        hepsini_ertele(d, &bekleyenler, &format!("Kayıtlar okunamadı: {e}"), 300)?;
                        continue;
                    }
                };
                let bulunan: HashSet<&str> = satirlar.iter().map(|s| s.anahtar.as_str()).collect();
                let (kalan, dusen): (Vec<Bekleyen>, Vec<Bekleyen>) =
                    bekleyenler.into_iter().partition(|b| bulunan.contains(b.satir_anahtari.as_str()));
                if !dusen.is_empty() {
                    d.kayit.toplu(|t| dusen.iter().try_for_each(|b| t.iptal(b.id, "Gönderim anında kayıt artık koşulu sağlamıyor")))?;
                    tracing::info!("Mail '{}': {} kayıt artık koşulu sağlamıyor, IPTAL", k.ad, dusen.len());
                }
                if kalan.is_empty() {
                    continue;
                }
                // Sorgunun kendi sırasıyla (ORDER BY varsa); aynı anahtarlı satırların hepsi listede.
                let degerler: Vec<&sablon::Degerler> = satirlar.iter().map(|s| &s.degerler).collect();
                let a = alicilari_coz(&k);
                let icerik = sablon::olustur_liste(
                    &d.yap.kurum,
                    &k,
                    &sutunlar(&k, &plan.bicimler, &plan.kolonlar),
                    &degerler,
                    logo.as_ref(),
                    d.yap.smtp.azami_bayt(),
                );
                giden += 1;
                let ne = format!("{} yeni kayıt listesi", kalan.len());
                if let Sonuc::Dur = gonder_ve_yaz(d, &k, &kalan, &a, &icerik, logo.as_ref(), &ne).await? {
                    return Ok(());
                }
            }
            GonderimTuru::Rapor => {
                // Birden çok rapor birikmişse sadece en yenisi gönderilir.
                let mut bekleyenler = bekleyenler;
                bekleyenler.sort_by(|x, y| x.satir_anahtari.cmp(&y.satir_anahtari));
                let son = bekleyenler.pop().expect("boş değil");
                if !bekleyenler.is_empty() {
                    d.kayit.toplu(|t| bekleyenler.iter().try_for_each(|b| t.iptal(b.id, "Daha yeni bir rapor gönderildi")))?;
                }
                let c = d.istemci.as_ref().expect("bağlı");
                let satirlar = match sinirli(vt::eslesenler(c, &plan)).await? {
                    Ok(s) => s,
                    Err(e) => {
                        tracing::error!("Rapor '{}' hazırlanamadı, erteleniyor: {e}", k.ad);
                        d.kayit.ertele(son.id, &format!("Rapor sorgusu çalışmadı: {e}"), 300)?;
                        continue;
                    }
                };
                d.kayit.kural_izleme_yaz(&k.id, satirlar.len())?;
                if satirlar.is_empty() && !k.bos_rapor_gonder {
                    d.kayit.iptal(son.id, &format!("Koşula uyan kayıt yok; rapor gönderilmedi. Rapor saatinde veritabanında bu koşula uyan 0 kayıt bulundu. {}", k.secim_ozeti()))?;
                    tracing::info!("Rapor '{}': koşula uyan kayıt yok, gönderilmedi", k.ad);
                    continue;
                }
                let degerler: Vec<&sablon::Degerler> = satirlar.iter().map(|s| &s.degerler).collect();
                let a = alicilari_coz(&k);
                let icerik = sablon::olustur_liste(
                    &d.yap.kurum,
                    &k,
                    &sutunlar(&k, &plan.bicimler, &plan.kolonlar),
                    &degerler,
                    logo.as_ref(),
                    d.yap.smtp.azami_bayt(),
                );
                giden += 1;
                let ne = format!("rapor ({} kayıt)", satirlar.len());
                if let Sonuc::Dur = gonder_ve_yaz(d, &k, std::slice::from_ref(&son), &a, &icerik, logo.as_ref(), &ne).await? {
                    return Ok(());
                }
            }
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
    let icerik = sablon::olustur_kayit(&yap.kurum, &k, &sablon::Degerler::new(), logo.is_some());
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
        let k = Kural { rapor_gunleri: vec![1, 2, 3, 4, 5], rapor_saati: "08:30".into(), ..Kural::default() };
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
    fn bekleme() {
        assert_eq!(tekrar_bekleme(1), 60);
        assert_eq!(tekrar_bekleme(2), 120);
        assert_eq!(tekrar_bekleme(7), 3600);
        assert_eq!(tekrar_bekleme(30), 3600);
    }
}
