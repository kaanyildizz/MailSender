//! Kurallar sayfası: soldaki kural listesi ve seçili kuralın düzenleyicisi.

use iced::{
    Alignment::Center,
    Length::{Fill, Shrink},
    Task,
    widget::{button, checkbox, column, combo_box, container, pick_list, row, scrollable, text, text_editor, text_input, toggler},
};

use super::{
    Mesaj, Uygulama, Yukleme,
    bilesen::{self, Oge, alan, etiket, kart},
    ikon,
    tema::{self, KALIN, MONO, Tur},
};
use crate::{
    vt::{Bicim, Kolon},
    yapilandirma::{Islem, KaynakTuru, Kosul, Kural, MailKolonu, SURE_AZAMI, SureBirimi, adresleri_bol, saat_coz},
};

const GUNLER: [(u8, &str); 7] = [(1, "Pzt"), (2, "Sal"), (3, "Çar"), (4, "Per"), (5, "Cum"), (6, "Cmt"), (7, "Paz")];
const GUN_TAM_ADLARI: [&str; 7] = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];

/// Koşul değişince kayıt sayısı bu kadar bekledikten sonra kendiliğinden yenilenir.
const SAYIM_BEKLEME: std::time::Duration = std::time::Duration::from_millis(700);
/// Sayım sorgusu bu sürede bitmezse beklemek bırakılır.
const SAYIM_SURE_SINIRI: std::time::Duration = std::time::Duration::from_secs(90);

/// Mail listesinde kaynak adının yanına sığan en uzun gönderim özeti (karakter).
const LISTE_ROZET_AZAMI: usize = 20;

/// "Mail ne zaman gitsin?" sorusunun cevabı (anlık ve zamanlanmış gönderimin birleşimi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GonderimZamani {
    YeniKayit,
    GunSaat,
    Ikisi,
}

impl GonderimZamani {
    /// Kuralın şimdiki ayarı; ikisi de kapalıysa (eski ayar) None.
    fn kuraldan(k: &Kural) -> Option<Self> {
        match (k.anlik_gonder, k.zamanli_gonder) {
            (true, false) => Some(Self::YeniKayit),
            (false, true) => Some(Self::GunSaat),
            (true, true) => Some(Self::Ikisi),
            (false, false) => None,
        }
    }
}

/// Koşuldaki kolonun türü: işlem listesi, değer kutusu ve özet buna göre değişir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KolonTuru {
    Tarih,
    Sayi,
    Metin,
    Mantik,
    /// Kolon seçilmedi veya kolonlar henüz okunmadı.
    Bilinmiyor,
}

impl KolonTuru {
    fn bul(kolonlar: &[Kolon], ad: &str) -> Self {
        match kolonlar.iter().find(|c| c.ad == ad) {
            None => Self::Bilinmiyor,
            Some(c) if c.mantiksal() => Self::Mantik,
            Some(c) => match c.bicim() {
                Bicim::Tarih | Bicim::TarihSaat => Self::Tarih,
                Bicim::Sayi | Bicim::Ondalik => Self::Sayi,
                Bicim::Metin => Self::Metin,
            },
        }
    }

    /// Bu türde anlamlı işlemler, listede görünecekleri sırayla.
    fn islemler(self) -> &'static [Islem] {
        use Islem::*;
        match self {
            Self::Tarih => &[Buyuk, BuyukEsit, Kucuk, KucukEsit, Esit, EsitDegil, KalanSure, Bos, Dolu],
            Self::Sayi => &[Esit, EsitDegil, Buyuk, BuyukEsit, Kucuk, KucukEsit, Bos, Dolu],
            Self::Metin => &[Esit, EsitDegil, Icerir, IleBaslar, Bos, Dolu, BosMetin],
            Self::Mantik => &[Esit, EsitDegil, Bos, Dolu],
            Self::Bilinmiyor => &Islem::HEPSI,
        }
    }

    /// İşlemin bu türdeki adı (tarihlerde "önce/sonra").
    fn etiket(self, i: Islem) -> &'static str {
        use Islem::*;
        match (self, i) {
            (_, Bos) => "boş",
            (_, Dolu) => "dolu",
            (Self::Tarih, Buyuk) => "bu tarihten sonra",
            (Self::Tarih, BuyukEsit) => "bu tarih veya sonrası",
            (Self::Tarih, Kucuk) => "bu tarihten önce",
            (Self::Tarih, KucukEsit) => "bu tarih veya öncesi",
            (Self::Tarih, Esit) => "bu tarihte",
            (Self::Tarih, EsitDegil) => "bu tarih dışında",
            (_, KalanSure) => "kalan süre: önümüzdeki",
            (Self::Sayi, BuyukEsit) => "büyük veya eşit (>=)",
            (Self::Sayi, KucukEsit) => "küçük veya eşit (<=)",
            _ => i.etiket(),
        }
    }
}

/// İşlem listesindeki bir seçenek (türe göre adıyla).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IslemSecenegi {
    islem: Islem,
    etiket: &'static str,
}

impl std::fmt::Display for IslemSecenegi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.etiket)
    }
}

/// Saklanan tarihin (YYYY-AA-GG) ekranda gösterilen hali (GG.AA.YYYY).
/// Tarih değilse (yazılmakta olan bir değer) olduğu gibi döner.
pub fn tarih_tr(deger: &str) -> String {
    let d = deger.trim();
    let (gun, saat) = d.split_once(' ').map_or((d, None), |(a, b)| (a, Some(b)));
    let p: Vec<&str> = gun.split('-').collect();
    // Eski ayarlarda ay ve gün tek haneli olabilir (2025-1-1).
    let kisa = |x: &str| (1..=2).contains(&x.len());
    if p.len() == 3 && p[0].len() == 4 && kisa(p[1]) && kisa(p[2]) && p.iter().all(|x| x.bytes().all(|b| b.is_ascii_digit())) {
        return match saat {
            Some(s) => format!("{:0>2}.{:0>2}.{} {s}", p[2], p[1], p[0]),
            None => format!("{:0>2}.{:0>2}.{}", p[2], p[1], p[0]),
        };
    }
    deger.to_string()
}

/// Kullanıcının yazdığı tarihi (GG.AA.YYYY veya YYYY-AA-GG, isteğe bağlı
/// " SS:DD" veya " SS:DD:SS") saklanacak biçime (YYYY-AA-GG) çevirir; geçerli değilse None.
/// Veritabanına hep bu biçimde gider: PostgreSQL "01.02.2025"i ayarına göre
/// 2 Ocak sanabilir.
pub fn tarih_iso(girdi: &str) -> Option<String> {
    let g = girdi.trim();
    let (gun, saat) = g.split_once(' ').map_or((g, None), |(a, b)| (a, Some(b.trim())));
    let (y, a, d): (i32, u32, u32) = if let [d, a, y] = gun.split(['.', '/']).collect::<Vec<_>>()[..] {
        (y.parse().ok()?, a.parse().ok()?, d.parse().ok()?)
    } else if let [y, a, d] = gun.split('-').collect::<Vec<_>>()[..] {
        (y.parse().ok()?, a.parse().ok()?, d.parse().ok()?)
    } else {
        return None;
    };
    let artik = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let ay_gunu = match a {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if artik => 29,
        2 => 28,
        _ => return None,
    };
    if !(1000..=9999).contains(&y) || d == 0 || d > ay_gunu {
        return None;
    }
    let mut o = format!("{y:04}-{a:02}-{d:02}");
    if let Some(s) = saat {
        // Saniye yazılmışsa korunur (eski ayarlardaki "00:00:00" aynı kalsın).
        let (sd, sn) = match s.split(':').collect::<Vec<_>>()[..] {
            [h, m] => (format!("{h}:{m}"), None),
            [h, m, sn] => (format!("{h}:{m}"), Some(sn.parse::<u8>().ok().filter(|x| *x < 60)?)),
            _ => return None,
        };
        let (h, m) = saat_coz(&sd)?;
        o.push_str(&format!(" {h:02}:{m:02}"));
        if let Some(sn) = sn {
            o.push_str(&format!(":{sn:02}"));
        }
    }
    Some(o)
}

/// Değer yıl-ay-gün sırasında mı yazılmış (PostgreSQL'de tek anlamlı)?
fn yil_once(deger: &str) -> bool {
    deger.trim().split(' ').next().is_some_and(|gun| gun.contains('-'))
}

/// Maile girecek kolon sayısı okunaklı bir tablo için çok fazlaysa uyarı.
fn genis_tablo_uyarisi(k: &Kural, kolonlar: &[Kolon]) -> Option<String> {
    use crate::sablon::{GENIS_GORUNEN_KOLON, GENIS_TABLO_KOLON};
    let secim = k.mail_kolonlari.len();
    let n = if secim > 0 { secim } else { kolonlar.iter().filter(|c| c.varsayilan).count() };
    (n > GENIS_TABLO_KOLON).then(|| {
        let ne = if secim > 0 { format!("{n} kolon seçili") } else { format!("Kolon seçilmedi ve kaynakta {n} kolon var") };
        format!("{ne}: mailde yalnızca ilk {GENIS_GORUNEN_KOLON} kolon görünür ve PDF eklenmez (tamamı Excel'dedir). Okunaklı bir mail için gerekli kolonları seçin.")
    })
}

/// Koşul satırındaki sorun (türüne göre); yoksa None.
fn kosul_sorunu(tur: KolonTuru, x: &Kosul) -> Option<&'static str> {
    if x.kolon.is_empty() || !x.islem.deger_ister() {
        return None;
    }
    if x.islem == Islem::KalanSure {
        return (tur != KolonTuru::Tarih && tur != KolonTuru::Bilinmiyor).then_some("Kalan süre yalnızca tarih kolonlarında kullanılabilir");
    }
    let d = x.deger.trim();
    match tur {
        KolonTuru::Tarih if d.is_empty() => Some("Tarih girilmedi"),
        KolonTuru::Tarih if tarih_iso(d).is_none() => Some("Geçerli bir tarih yazın, GG.AA.YYYY biçiminde (ör. 01.01.2025)"),
        // Eski ayardan veya elle yazılmış noktalı değer: veritabanı ayarına göre
        // gün ile ay yer değiştirebilir. Değer kendiliğinden değiştirilmez (mail
        // gönderimini tetiklerdi); kullanıcı kutuya yeniden yazınca düzelir.
        KolonTuru::Tarih if !yil_once(d) => Some("Tarihi kutuya yeniden yazın (GG.AA.YYYY); kayıtlı değer veritabanında gün ve ayı karıştırabilir"),
        KolonTuru::Sayi if d.is_empty() => Some("Sayı girilmedi"),
        KolonTuru::Sayi if !d.parse::<f64>().is_ok_and(f64::is_finite) => Some("Sayıyı binlik ayraç olmadan yazın (ör. 1500 veya 12.5)"),
        KolonTuru::Mantik if !["true", "false"].contains(&d.to_lowercase().as_str()) => Some("true veya false yazın"),
        _ => None,
    }
}

/// Koşulun düz Türkçe hali (kolon adı hariç), ör. "01.01.2025 tarihinden sonra".
fn kosul_ifadesi(tur: KolonTuru, x: &Kosul) -> String {
    use Islem::*;
    let v = x.deger.trim();
    match (tur, x.islem) {
        (_, Bos) => "boş".into(),
        (_, Dolu) => "dolu".into(),
        (_, KalanSure) => format!("bugün ile {} {} sonrası arasında (geçmiş tarihler hariç)", v, x.birim.unwrap_or_default().etiket()),
        (KolonTuru::Tarih, i) => {
            let t = tarih_tr(v);
            match i {
                Buyuk => format!("{t} tarihinden sonra"),
                BuyukEsit => format!("{t} veya sonrası"),
                Kucuk => format!("{t} tarihinden önce"),
                KucukEsit => format!("{t} veya öncesi"),
                Esit => format!("{t} tarihinde"),
                EsitDegil => format!("{t} dışında"),
                _ => format!("{} {t}", i.etiket()),
            }
        }
        (KolonTuru::Sayi | KolonTuru::Mantik, Esit) => v.to_string(),
        (KolonTuru::Sayi | KolonTuru::Mantik, EsitDegil) => format!("{v} dışında"),
        (KolonTuru::Sayi, Buyuk) => format!("{v} değerinden büyük"),
        (KolonTuru::Sayi, BuyukEsit) => format!("{v} veya daha büyük"),
        (KolonTuru::Sayi, Kucuk) => format!("{v} değerinden küçük"),
        (KolonTuru::Sayi, KucukEsit) => format!("{v} veya daha küçük"),
        (KolonTuru::Metin, Esit) => format!("tam olarak \"{v}\""),
        (KolonTuru::Metin, EsitDegil) => format!("\"{v}\" dışında"),
        (_, Icerir) => format!("içinde \"{v}\" geçen"),
        (_, IleBaslar) => format!("\"{v}\" ile başlayan"),
        (_, BosMetin) => "boş metin ('')".into(),
        (_, i) => format!("{} {v}", i.etiket()),
    }
}

/// Saatten sonra gelen bulunma eki: "08:00'de", "09:30'da", "12:45'te".
/// Okunan son sayıya göre (dakika sıfırsa saat).
fn saat_eki(saat: &str) -> Option<&'static str> {
    let (h, m) = saat_coz(saat)?;
    let n = if m != 0 { m } else { h };
    Some(match (n % 10, n) {
        (_, 0) => "da",
        (1 | 2 | 7 | 8, _) => "de",
        (3 | 4 | 5, _) => "te",
        (6 | 9, _) => "da",
        (_, 20 | 50) => "de",
        (_, 40) => "ta",
        _ => "da", // on, otuz
    })
}

/// Zamanlanmış gönderimin düz Türkçe hali, ör. "hafta içi her gün saat 08:00'de".
fn zaman_ifadesi(k: &Kural) -> String {
    let mut g = k.rapor_gunleri.clone();
    g.sort_unstable();
    g.dedup();
    let gunler = match g.as_slice() {
        [1, 2, 3, 4, 5, 6, 7] => "her gün".to_string(),
        [1, 2, 3, 4, 5] => "hafta içi her gün".to_string(),
        [6, 7] => "hafta sonu her gün".to_string(),
        [] => "seçilen günlerde".to_string(),
        v => {
            let adlar: Vec<&str> = v.iter().filter_map(|x| GUN_TAM_ADLARI.get(usize::from(*x).wrapping_sub(1)).copied()).collect();
            let son = adlar.len().saturating_sub(1);
            let bas = adlar[..son].join(", ");
            if bas.is_empty() { format!("her {} günü", adlar.join("")) } else { format!("{bas} ve {} günleri", adlar[son]) }
        }
    };
    match saat_eki(&k.rapor_saati) {
        Some(ek) => format!("{gunler} saat {}'{ek}", k.rapor_saati.trim()),
        None => gunler,
    }
}

/// Gönderim ayarının düz Türkçe özeti (Gönderim bölümünün altında).
pub fn gonderim_cumlesi(k: &Kural, eslesen: Option<i64>) -> String {
    let mut v = vec![match (k.anlik_gonder, k.zamanli_gonder) {
        (true, true) => format!("Mail aktif edildiğinde hemen bir kez, sonra koşula yeni kayıt girdikçe ve {} gider.", zaman_ifadesi(k)),
        (true, false) => "Mail aktif edildiğinde hemen bir kez, sonra koşula yeni kayıt girdikçe gider.".to_string(),
        (false, true) => format!("Mail aktif edildiğinde hemen bir kez, sonra {} gider.", zaman_ifadesi(k)),
        (false, false) => "Mail yalnızca aktif edildiğinde ve tanımı değiştiğinde gider.".to_string(),
    }];
    v.push(match eslesen {
        Some(n) => format!("Her mailde o an koşula uyan tüm kayıtlar yer alır (şu an {}).", crate::ek::binlik(n.max(0) as usize)),
        None => "Her mailde o an koşula uyan tüm kayıtlar yer alır.".to_string(),
    });
    if k.zamanli_gonder || k.bos_rapor_gonder {
        v.push(if k.bos_rapor_gonder { "Koşula uyan kayıt yoksa da \"0 kayıt\" maili gider." } else { "Koşula uyan kayıt yoksa mail gitmez." }.to_string());
    }
    v.join(" ")
}

/// Yeni mail akışının adımları. Var olan mailler tek sayfada düzenlenir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum YeniAdim {
    Kaynak,
    Kosullar,
    Gonderim,
    Icerik,
    Dene,
}

impl YeniAdim {
    pub const HEPSI: [YeniAdim; 5] = [YeniAdim::Kaynak, YeniAdim::Kosullar, YeniAdim::Gonderim, YeniAdim::Icerik, YeniAdim::Dene];

    fn ad(self) -> &'static str {
        match self {
            YeniAdim::Kaynak => "Veri kaynağı",
            YeniAdim::Kosullar => "Koşullar",
            YeniAdim::Gonderim => "Gönderim ve alıcılar",
            YeniAdim::Icerik => "İçerik",
            YeniAdim::Dene => "Dene ve aktif et",
        }
    }

    fn sira(self) -> usize {
        Self::HEPSI.iter().position(|a| *a == self).unwrap_or(0)
    }

    fn sonraki(self) -> Option<Self> {
        Self::HEPSI.get(self.sira() + 1).copied()
    }

    fn onceki(self) -> Option<Self> {
        self.sira().checked_sub(1).map(|i| Self::HEPSI[i])
    }
}

/// Seçili kuralın düzenleyici durumu.
#[derive(Default)]
pub struct Durum {
    pub secili: Option<usize>,
    sorgu: text_editor::Content,
    govde: text_editor::Content,
    kolon_ara: String,
    pub(super) sayi: Option<Yukleme<crate::vt::Sayim>>,
    /// Her sayım isteğinde artar; eski isteğin geç gelen sonucu yok sayılır.
    sayim_nesli: u64,
    /// Veritabanında süren bir sayım var mı; varken yeni istek gelirse bitince bir kez daha sayılır.
    sayim_suruyor: bool,
    sayim_kirli: bool,
    /// Tarih kutularına yazılan metin (koşul sırası -> metin). Saklanan değer
    /// YYYY-AA-GG'dir; kutu yazılanı gösterir ki yazarken metin değişmesin.
    tarih_yazi: std::collections::HashMap<usize, String>,
    ornek: Option<Yukleme<usize>>,
    /// Yeni mail akışındaysa: (bulunulan adım, ulaşılan en ileri adım).
    pub(super) yeni: Option<(YeniAdim, YeniAdim)>,
}

impl Durum {
    pub fn sec(&mut self, yap: &crate::yapilandirma::Yapilandirma, i: usize) {
        let Some(k) = yap.kurallar.get(i) else {
            self.secili = None;
            return;
        };
        self.secili = Some(i);
        self.sorgu = text_editor::Content::with_text(&k.sorgu);
        self.govde = text_editor::Content::with_text(&k.govde);
        self.kolon_ara.clear();
        self.tarih_yazi.clear();
        self.sayi = None;
        self.ornek = None;
        self.yeni = None;
    }
}

#[derive(Debug, Clone)]
pub enum KuralMesaji {
    Sec(usize),
    Yeni,
    SilOnayi,
    Sil,
    Ad(String),
    Aktif(bool),
    Kaynak(KaynakTuru),
    Tablo(super::TabloSecenegi),
    TablolariYenile,
    Sorgu(text_editor::Action),
    SorguyuDogrula,
    KosulEkle,
    KosulKolon(usize, String),
    KosulIslem(usize, Islem),
    KosulDeger(usize, String),
    KosulBirim(usize, SureBirimi),
    KosulSil(usize),
    KosulTarih(usize, String),
    Anahtar(String),
    Zaman(GonderimZamani),
    Gun(u8),
    Saat(String),
    BosRapor(bool),
    Kime(String),
    Bilgi(String),
    Konu(String),
    Govde(text_editor::Action),
    AlanEkle(String),
    KolonSec(String, bool),
    KolonBaslik(String, String),
    KolonTasi(String, bool),
    KolonAra(String),
    Onizleme(String),
    Say,
    SayimZamani(u64),
    SayiGeldi(u64, Result<crate::vt::Sayim, String>),
    OrnekGonder,
    OrnekGeldi(Result<usize, String>),
    YeniIleri,
    YeniGeri,
    YeniGit(YeniAdim),
    YeniVazgec,
    YeniVazgecOnaylandi,
    YeniBitir,
}

/// Kaydetmeden önce kullanıcıya gösterilen eksikler.
pub fn sorunlar(k: &Kural) -> Vec<String> {
    YeniAdim::HEPSI.iter().flat_map(|a| adim_sorunlari(k, *a)).collect()
}

/// Bir adımdaki eksikler (yeni mail akışında o adımı geçmek için gerekir).
pub fn adim_sorunlari(k: &Kural, adim: YeniAdim) -> Vec<String> {
    let mut v = Vec::new();
    match adim {
        YeniAdim::Kaynak => {
            if k.ad.trim().is_empty() {
                v.push("Mail adı boş".to_string());
            }
            match k.kaynak {
                KaynakTuru::Tablo if k.tablo.trim().is_empty() => v.push("Tablo seçilmedi".to_string()),
                KaynakTuru::Sorgu if k.sorgu.trim().is_empty() => v.push("SQL sorgusu boş".to_string()),
                _ => {}
            }
        }
        YeniAdim::Kosullar => {
            for (i, x) in k.kosullar.iter().enumerate() {
                if x.kolon.is_empty() {
                    v.push(format!("{}. koşulda kolon seçilmedi", i + 1));
                }
                if x.islem == Islem::KalanSure && x.sure().is_none() {
                    v.push(format!("{}. koşulda kalan süre 1 ile {SURE_AZAMI} arasında bir sayı olmalı", i + 1));
                }
            }
        }
        YeniAdim::Gonderim => {
            if k.anlik_gonder && k.anahtar_kolon.trim().is_empty() {
                v.push("Yeni kayıtları tanımak için \"Kayıtları ayırt eden kolon\" seçilmedi".into());
            }
            if k.zamanli_gonder {
                if k.rapor_gunleri.is_empty() {
                    v.push("Zamanlanmış gönderim için gün seçilmedi".into());
                }
                if saat_coz(&k.rapor_saati).is_none() {
                    v.push("Gönderim saati SS:DD biçiminde olmalı (ör. 08:30)".into());
                }
            }
            if adresleri_bol(&k.sabit_alicilar).is_empty() && adresleri_bol(&k.bilgi_alicilar).is_empty() {
                v.push("Alıcı yok".into());
            }
            for a in adresleri_bol(&k.sabit_alicilar).iter().chain(adresleri_bol(&k.bilgi_alicilar).iter()) {
                if crate::mail::adres(a).is_err() {
                    v.push(format!("Geçersiz adres: {a}"));
                }
            }
        }
        YeniAdim::Icerik => {
            if k.konu.trim().is_empty() {
                v.push("Konu boş".into());
            }
            if k.onizleme_sayisi == 0 {
                v.push("Mailde gösterilecek kayıt sayısı en az 1 olmalı".into());
            }
        }
        YeniAdim::Dene => {}
    }
    v
}

fn gonderim_kisa(k: &Kural) -> String {
    let mut v = Vec::new();
    if k.anlik_gonder {
        v.push("Yeni kayıt gelince".to_string());
    }
    if k.zamanli_gonder {
        let ozet = k.zamanlama_ozeti();
        let mut c = ozet.chars();
        v.push(c.next().map(|b| b.to_uppercase().chain(c).collect()).unwrap_or(ozet));
    }
    if v.is_empty() {
        return "Yalnızca değişince".into();
    }
    v.join(" + ")
}

impl Uygulama {
    fn secili_kural(&self) -> Option<&Kural> {
        self.kural.secili.and_then(|i| self.yap.kurallar.get(i))
    }

    fn secili_kural_mut(&mut self) -> Option<&mut Kural> {
        self.kural.secili.and_then(|i| self.yap.kurallar.get_mut(i))
    }

    /// Kaynağın (tablo veya sorgu) imzası; kolonlar bu imzaya göre önbelleklenir.
    pub(super) fn kaynak_imzasi(&self, k: &Kural) -> String {
        let kaynak = match k.kaynak {
            KaynakTuru::Tablo => format!("t\u{1f}{}\u{1f}{}", k.sema, k.tablo),
            KaynakTuru::Sorgu => format!("s\u{1f}{}", k.sorgu.trim()),
        };
        format!("{}\u{1e}{kaynak}", self.vt_imzasi())
    }

    fn kaynak_durumu(&self, k: &Kural) -> Option<&Yukleme<(Vec<Kolon>, Option<String>)>> {
        self.kaynaklar.get(&self.kaynak_imzasi(k))
    }

    /// Seçili kuralın bilinen kolonları (son başarılı okuma).
    fn kolonlar(&self, k: &Kural) -> &[Kolon] {
        match self.kaynak_durumu(k) {
            Some(Yukleme::Hazir((v, _))) => v,
            _ => self.son_kolonlar.get(&k.id).map(Vec::as_slice).unwrap_or(&[]),
        }
    }

    /// Seçili kuralın kaynağının kolonlarını (henüz okunmadıysa) okur.
    /// `zorla`: hata almış olsa da yeniden dene.
    pub(super) fn kaynagi_yukle(&mut self, zorla: bool) -> Task<Mesaj> {
        let Some(k) = self.secili_kural().cloned() else { return Task::none() };
        let bos = match k.kaynak {
            KaynakTuru::Tablo => k.tablo.trim().is_empty(),
            KaynakTuru::Sorgu => k.sorgu.trim().is_empty(),
        };
        if bos || !self.vt_ayarli() {
            return Task::none();
        }
        let imza = self.kaynak_imzasi(&k);
        match self.kaynaklar.get(&imza) {
            Some(Yukleme::Hazir(_) | Yukleme::Yukleniyor) => return Task::none(),
            Some(Yukleme::Hata(_)) if !zorla => return Task::none(),
            _ => {}
        }
        self.kaynaklar.insert(imza.clone(), Yukleme::Yukleniyor);
        let yap = self.yap.clone();
        let id = k.id.clone();
        Task::perform(
            async move { crate::motor::kaynak_bilgisi(&yap, &k).await.map_err(|e| format!("{e:#}")) },
            move |r| Mesaj::KaynakGeldi(imza.clone(), id.clone(), r),
        )
    }

    pub(super) fn kural_guncelle(&mut self, m: KuralMesaji) -> Task<Mesaj> {
        use KuralMesaji as M;
        match m {
            M::Sec(i) => return self.kural_sec(i),
            M::Yeni => {
                let mut k = Kural::default();
                let n = self.yap.kurallar.len() + 1;
                k.ad = format!("Yeni mail {n}");
                self.yap.kurallar.push(k);
                let gorev = self.kural_sec(self.yap.kurallar.len() - 1);
                // Yeni mail adım adım hazırlanır (sec durumu sıfırladığı için sonra).
                self.kural.yeni = Some((YeniAdim::Kaynak, YeniAdim::Kaynak));
                return gorev;
            }
            M::YeniIleri => {
                let Some((a, en)) = self.kural.yeni else { return Task::none() };
                let Some(k) = self.secili_kural() else { return Task::none() };
                if self.yeni_adim_engeli(k, a).is_some() {
                    return Task::none();
                }
                if let Some(s) = a.sonraki() {
                    self.kural.yeni = Some((s, en.max(s)));
                    self.icerigi_oner(s);
                }
            }
            M::YeniGeri => {
                if let Some((a, en)) = self.kural.yeni
                    && let Some(o) = a.onceki()
                {
                    self.kural.yeni = Some((o, en));
                }
            }
            M::YeniGit(h) => {
                if let Some((_, en)) = self.kural.yeni
                    && h <= en
                {
                    self.kural.yeni = Some((h, en));
                    self.icerigi_oner(h);
                }
            }
            M::YeniVazgec => {
                self.onay = Some(super::Onay {
                    baslik: "Yeni mail iptal edilsin mi?".into(),
                    metin: "Bu mail için girdiğiniz bilgiler silinir.".into(),
                    eylemler: vec![("Maili iptal et".into(), Mesaj::Kural(M::YeniVazgecOnaylandi), true)],
                });
            }
            M::YeniVazgecOnaylandi => {
                self.kural.yeni = None;
                return self.kural_guncelle(M::Sil);
            }
            M::YeniBitir => {
                let Some(k) = self.secili_kural() else { return Task::none() };
                let eksik = self.tum_sorunlar(k);
                if k.aktif && !eksik.is_empty() {
                    self.bildir(Tur::Uyari, format!("Aktif etmeden önce tamamlayın: {}", eksik.join(" · ")));
                    return Task::none();
                }
                let aktif = k.aktif;
                if self.kaydet() {
                    self.kural.yeni = None;
                    self.bildir(
                        Tur::Basari,
                        if aktif {
                            "Mail kaydedildi ve aktif edildi. Koşula uyan kayıtlar birkaç saniye içinde gönderilir."
                        } else {
                            "Mail pasif olarak kaydedildi. Hazır olduğunuzda Durum'u Aktif yapıp kaydedin."
                        },
                    );
                }
            }
            M::SilOnayi => {
                if let Some(k) = self.secili_kural() {
                    self.onay = Some(super::Onay {
                        baslik: "Mail silinsin mi?".into(),
                        metin: format!(
                            "\"{}\" silinecek. Kaydettiğinizde servis bu mailin gönderimini bırakır; sıradaki gönderimleri iptal edilir.",
                            k.ad
                        ),
                        eylemler: vec![("Maili sil".into(), Mesaj::Kural(M::Sil), true)],
                    });
                }
            }
            M::Sil => {
                self.onay = None;
                if let Some(i) = self.kural.secili {
                    self.yap.kurallar.remove(i);
                    if self.yap.kurallar.is_empty() {
                        self.kural.secili = None;
                    } else {
                        return self.kural_sec(i.min(self.yap.kurallar.len() - 1));
                    }
                }
            }
            M::TablolariYenile => {
                self.tablolar = None;
                return self.tablolari_yukle();
            }
            M::SorguyuDogrula => return self.kaynagi_yukle(true),
            M::Sorgu(a) => {
                let duzenleme = a.is_edit();
                self.kural.sorgu.perform(a);
                if duzenleme {
                    let metin = self.kural.sorgu.text();
                    if let Some(k) = self.secili_kural_mut() {
                        k.sorgu = metin;
                    }
                    // Sorgu değişti: eski sayı bu sorgunun değil; doğrulanınca yeniden sayılır.
                    return self.sayimi_planla();
                }
            }
            M::Govde(a) => {
                let duzenleme = a.is_edit();
                self.kural.govde.perform(a);
                if duzenleme {
                    let metin = self.kural.govde.text();
                    if let Some(k) = self.secili_kural_mut() {
                        k.govde = metin;
                    }
                }
            }
            M::AlanEkle(ad) => {
                self.kural
                    .govde
                    .perform(text_editor::Action::Edit(text_editor::Edit::Paste(std::sync::Arc::new(format!("{{{{{ad}}}}}")))));
                let metin = self.kural.govde.text();
                if let Some(k) = self.secili_kural_mut() {
                    k.govde = metin;
                }
            }
            M::KolonAra(s) => self.kural.kolon_ara = s,
            M::Say => {
                // Kurum veritabanında aynı anda tek sayım sorgusu çalışır.
                if self.kural.sayim_suruyor {
                    self.kural.sayim_kirli = true;
                    self.kural.sayi = Some(Yukleme::Yukleniyor);
                    return Task::none();
                }
                let Some(mut k) = self.secili_kural().cloned() else { return Task::none() };
                // Sayım gönderim ayarından bağımsızdır (anahtar kolon henüz seçilmemiş olabilir).
                k.anlik_gonder = false;
                self.kural.sayim_nesli += 1;
                let n = self.kural.sayim_nesli;
                self.kural.sayi = Some(Yukleme::Yukleniyor);
                self.kural.sayim_suruyor = true;
                let yap = self.yap.clone();
                return Task::perform(
                    async move {
                        // Sunucu 60 sn'de sorguyu keser; ağ takılırsa "Sayılıyor…" kalmasın.
                        match tokio::time::timeout(SAYIM_SURE_SINIRI, crate::motor::eslesen_sayisi(&yap, &k)).await {
                            Ok(r) => r.map_err(|e| format!("{e:#}")),
                            Err(_) => Err(format!("Veritabanı {} sn içinde yanıt vermedi", SAYIM_SURE_SINIRI.as_secs())),
                        }
                    },
                    move |r| Mesaj::Kural(M::SayiGeldi(n, r)),
                );
            }
            M::SayimZamani(n) => {
                if n == self.kural.sayim_nesli {
                    return self.kural_guncelle(M::Say);
                }
            }
            M::SayiGeldi(n, r) => {
                self.kural.sayim_suruyor = false;
                if std::mem::take(&mut self.kural.sayim_kirli) {
                    return self.kural_guncelle(M::Say);
                }
                if n == self.kural.sayim_nesli {
                    self.kural.sayi = Some(match r {
                        Ok(n) => Yukleme::Hazir(n),
                        Err(e) => Yukleme::Hata(e),
                    })
                }
            }
            M::OrnekGonder => {
                let Some(k) = self.secili_kural().cloned() else { return Task::none() };
                let alici = self.yap.smtp.test_alicisi.trim().to_string();
                if alici.is_empty() {
                    self.bildir(Tur::Uyari, "Önce E-posta sayfasında test maillerinin gideceği adresi girin.");
                    return Task::none();
                }
                self.kural.ornek = Some(Yukleme::Yukleniyor);
                let yap = self.yap.clone();
                return Task::perform(
                    async move { crate::motor::ornek_gonder(&yap, &k, &alici).await.map_err(|e| format!("{e:#}")) },
                    |r| Mesaj::Kural(M::OrnekGeldi(r)),
                );
            }
            M::OrnekGeldi(r) => match r {
                Ok(n) => {
                    self.kural.ornek = Some(Yukleme::Hazir(n));
                    let a = self.yap.smtp.test_alicisi.trim().to_string();
                    if n == 0 {
                        self.bildir(
                            Tur::Uyari,
                            format!("Koşula uyan kayıt bulunamadı; mail kolon adlarıyla ([kolon]) örnek olarak {a} adresine gönderildi. \"Eşleşen kayıtları say\" ile hangi koşulun kayıtları elediğini görün."),
                        );
                    } else {
                        let ne = if n == 1 { "koşula uyan 1 kayıtla".to_string() } else { format!("koşula uyan {} kayıtla", crate::ek::binlik(n)) };
                        self.bildir(Tur::Basari, format!("Örnek mail, {ne} {a} adresine gönderildi."));
                    }
                }
                Err(e) => {
                    self.kural.ornek = Some(Yukleme::Hata(e.clone()));
                    self.bildir(Tur::Hata, e);
                }
            },
            alan_mesaji => {
                let kaynak_degisti = matches!(alan_mesaji, M::Kaynak(_) | M::Tablo(_));
                let kosul_degisti = matches!(
                    alan_mesaji,
                    M::KosulEkle | M::KosulKolon(..) | M::KosulIslem(..) | M::KosulDeger(..) | M::KosulTarih(..) | M::KosulBirim(..) | M::KosulSil(_)
                );
                let anlik_acildi = matches!(alan_mesaji, M::Zaman(GonderimZamani::YeniKayit | GonderimZamani::Ikisi));
                let kolon_secildi = match &alan_mesaji {
                    M::KosulKolon(i, _) => Some(*i),
                    _ => None,
                };
                match &alan_mesaji {
                    M::KosulTarih(i, s) => {
                        self.kural.tarih_yazi.insert(*i, s.clone());
                    }
                    // Sıralar kayar; kutular saklanan değerden gösterilir.
                    M::KosulSil(_) => self.kural.tarih_yazi.clear(),
                    _ => {}
                }
                let Some(k) = self.secili_kural_mut() else { return Task::none() };
                kurali_duzenle(k, alan_mesaji);
                // Kolon değişince işlem o kolonun türüne uymuyorsa (ör. metin kolonunda
                // "kalan süre") veya koşul henüz boşsa türün ilk işlemine geçer
                // (tarihte "bu tarihten sonra").
                if let Some(i) = kolon_secildi
                    && let Some(k) = self.secili_kural()
                    && let Some(x) = k.kosullar.get(i)
                {
                    let tur = KolonTuru::bul(self.kolonlar(k), &x.kolon);
                    let bos = x.islem == Islem::default() && x.deger.trim().is_empty();
                    if !tur.islemler().contains(&x.islem) || bos {
                        let ilk = tur.islemler()[0];
                        if let Some(k) = self.secili_kural_mut() {
                            kurali_duzenle(k, M::KosulIslem(i, ilk));
                        }
                    }
                }
                // "Yeni kayıt gelince" açılınca veya kolonları zaten okunmuş bir tabloya
                // geçilince anahtar boşsa birincil anahtar önerilir.
                if (anlik_acildi || kaynak_degisti)
                    && let Some(k) = self.secili_kural()
                    && k.anlik_gonder
                    && k.anahtar_kolon.is_empty()
                {
                    let pk = match self.kaynak_durumu(k) {
                        Some(Yukleme::Hazir((_, Some(p)))) => Some(p.clone()),
                        _ => None,
                    };
                    if let (Some(p), Some(k)) = (pk, self.secili_kural_mut()) {
                        k.anahtar_kolon = p;
                    }
                }
                if kaynak_degisti {
                    self.kural.sayi = None;
                    return Task::batch([self.kaynagi_yukle(false), self.sayimi_planla()]);
                }
                if kosul_degisti {
                    return self.sayimi_planla();
                }
            }
        }
        Task::none()
    }

    /// Koşulların türe göre sorunları (kolonlar okunduysa), "1. koşulda …" biçiminde.
    fn kosul_tur_sorunlari(&self, k: &Kural) -> Vec<String> {
        let kolonlar = self.kolonlar(k);
        let okundu = self.kaynak_okundu(k);
        k.kosullar
            .iter()
            .enumerate()
            .filter_map(|(i, x)| {
                // Kaynak okunduysa ve kolon listede yoksa: silinmiş veya adı değişmiş.
                if okundu && !x.kolon.is_empty() && !kolonlar.iter().any(|c| c.ad == x.kolon) {
                    return Some(format!("{}. koşul: \"{}\" kolonu veri kaynağında yok", i + 1, x.kolon));
                }
                kosul_sorunu(KolonTuru::bul(kolonlar, &x.kolon), x).map(|s| format!("{}. koşul: {s}", i + 1))
            })
            .collect()
    }

    /// Kaynağın kolonları şu anki tanım için okundu mu (liste güncel mi)?
    fn kaynak_okundu(&self, k: &Kural) -> bool {
        matches!(self.kaynak_durumu(k), Some(Yukleme::Hazir(_)))
    }

    /// Kaynak okunduysa: orada olmayan anahtar ve mail kolonları (servis bu maili hazırlayamaz).
    fn kolon_sorunlari(&self, k: &Kural) -> Vec<String> {
        if !self.kaynak_okundu(k) {
            return Vec::new();
        }
        let kolonlar = self.kolonlar(k);
        let yok = |ad: &str| !kolonlar.iter().any(|c| c.ad == ad);
        let mut v = Vec::new();
        if k.anlik_gonder && !k.anahtar_kolon.trim().is_empty() && yok(&k.anahtar_kolon) {
            v.push(format!("Kayıtları ayırt eden kolon (\"{}\") veri kaynağında yok", k.anahtar_kolon));
        }
        for m in k.mail_kolonlari.iter().filter(|m| yok(&m.kolon)) {
            v.push(format!("Mailde gösterilecek \"{}\" kolonu veri kaynağında yok", m.kolon));
        }
        v
    }

    /// Tarih kutusunda gösterilecek metin: kullanıcının yazdığı (saklanan değer
    /// ondan türediyse), yoksa saklanan değerin GG.AA.YYYY hali.
    fn tarih_kutusu(&self, i: usize, x: &Kosul) -> String {
        match self.kural.tarih_yazi.get(&i) {
            Some(y) if tarih_iso(y).as_deref().unwrap_or(y) == x.deger => y.clone(),
            _ => tarih_tr(&x.deger),
        }
    }

    /// Kaydetmeden önceki tüm eksikler (koşul değerlerinin türe göre denetimi dahil).
    pub(super) fn tum_sorunlar(&self, k: &Kural) -> Vec<String> {
        let mut v = sorunlar(k);
        v.extend(self.kosul_tur_sorunlari(k));
        v.extend(self.kolon_sorunlari(k));
        v
    }

    /// Koşulları değişen mailin kayıt sayısını kısa bir beklemeden sonra
    /// kendiliğinden yeniler (yalnızca COUNT sorgusu). Kaynak okunmadıysa veya
    /// koşullar eksikse sayılmaz.
    pub(super) fn sayimi_planla(&mut self) -> Task<Mesaj> {
        let Some(k) = self.secili_kural() else { return Task::none() };
        let hazir = matches!(self.kaynak_durumu(k), Some(Yukleme::Hazir(_)));
        let eksik = !adim_sorunlari(k, YeniAdim::Kosullar).is_empty() || !self.kosul_tur_sorunlari(k).is_empty();
        self.kural.sayim_nesli += 1;
        // Süren bir sayımın ardından beklenen "yeniden say" isteği eski tanıma aitti;
        // gerekiyorsa aşağıdaki bekleme bitince yeniden istenir.
        self.kural.sayim_kirli = false;
        if !hazir || eksik {
            self.kural.sayi = None;
            return Task::none();
        }
        let n = self.kural.sayim_nesli;
        self.kural.sayi = Some(Yukleme::Yukleniyor);
        Task::perform(
            async move {
                tokio::time::sleep(SAYIM_BEKLEME).await;
                n
            },
            |n| Mesaj::Kural(KuralMesaji::SayimZamani(n)),
        )
    }

    pub(super) fn kurallar_sayfasi(&self) -> Oge<'_, Mesaj> {
        let liste = self.kural_listesi();
        let duzenleyici: Oge<'_, Mesaj> = match self.secili_kural() {
            Some(k) => self.duzenleyici(k),
            None => container(
                column![
                    bilesen::ikon(ikon::KURALLAR, 40.0, tema::CIZGI_KOYU),
                    text("Henüz mail yok").size(16).font(KALIN).color(tema::METIN),
                    bilesen::aciklama("Burada hangi kayıtlar için, kime ve hangi içerikle mail gideceğini tanımlarsınız."),
                    bilesen::bosluk(4.0),
                    bilesen::ana_dugme("Yeni mail", Some(ikon::ARTI), Some(Mesaj::Kural(KuralMesaji::Yeni))),
                ]
                .spacing(8)
                .align_x(Center),
            )
            .center(Fill)
            .into(),
        };
        if self.yap.kurallar.is_empty() {
            return duzenleyici;
        }
        row![liste, duzenleyici].height(Fill).into()
    }

    fn kural_listesi(&self) -> Oge<'_, Mesaj> {
        let mut liste = column![].spacing(8);
        for (i, k) in self.yap.kurallar.iter().enumerate() {
            let hata = self.kural_durumlari.get(&k.id).is_some_and(|(h, _)| !h.is_empty());
            let eksik = !self.tum_sorunlar(k).is_empty();
            let renk = if !k.aktif {
                tema::YER_TUTUCU
            } else if hata || eksik {
                tema::HATA
            } else {
                tema::BASARI
            };
            let kaynak = match k.kaynak {
                KaynakTuru::Tablo if k.tablo.is_empty() => "Kaynak seçilmedi".to_string(),
                KaynakTuru::Tablo => k.tablo.clone(),
                KaynakTuru::Sorgu => "SQL sorgusu".to_string(),
            };
            let rozet_metni = if k.aktif { gonderim_kisa(k) } else { "Pasif".to_string() };
            // Uzun gönderim özeti ("Yeni kayıt gelince + Hafta içi her gün 08:00") dar
            // listede kaynak adının üstüne taşar: kendi satırına alınır.
            let uzun = rozet_metni.chars().count() > LISTE_ROZET_AZAMI;
            let rozet = bilesen::rozet(if k.aktif { Tur::Bilgi } else { Tur::Notr }, rozet_metni);
            let kaynak = text(kaynak).size(12).color(tema::SOLUK).width(Fill);
            let alt: Oge<'_, Mesaj> = if uzun { column![kaynak, rozet].spacing(6).into() } else { row![kaynak, rozet].spacing(8).align_y(Center).into() };
            liste = liste.push(
                button(
                    column![
                        row![bilesen::nokta(renk), text(&k.ad).size(14).font(KALIN).color(tema::METIN).width(Fill)]
                            .spacing(8)
                            .align_y(Center),
                        alt,
                    ]
                    .spacing(6),
                )
                .width(Fill)
                .padding([11, 13])
                .style(tema::liste_satiri(self.kural.secili == Some(i)))
                .on_press(Mesaj::Kural(KuralMesaji::Sec(i))),
            );
        }
        let ust = row![
            text(format!("{} mail", self.yap.kurallar.len())).size(13).font(KALIN).color(tema::IKINCIL).width(Fill),
            bilesen::metin_dugme("Yeni mail", Some(ikon::ARTI), Some(Mesaj::Kural(KuralMesaji::Yeni))),
        ]
        .align_y(Center);
        container(column![ust, scrollable(liste).spacing(6).height(Fill).style(tema::kaydirma)].spacing(10))
            .padding(bilesen::ic_bosluk(20.0, 14.0, 20.0, 24.0))
            .width(310)
            .height(Fill)
            .into()
    }

    fn duzenleyici<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        if let Some(y) = self.kural.yeni {
            return self.yeni_mail_duzenleyici(k, y);
        }
        let mut govde = column![].spacing(16);

        // Servisin bildirdiği hata ve eksikler
        if let Some((hata, _)) = self.kural_durumlari.get(&k.id)
            && !hata.is_empty()
            && k.aktif
        {
            govde = govde.push(bilesen::serit(Tur::Hata, format!("Servis bu maili hazırlayamıyor: {hata}")));
        }
        let eksikler = self.tum_sorunlar(k);
        if !eksikler.is_empty() {
            let tur = if k.aktif { Tur::Uyari } else { Tur::Notr };
            govde = govde.push(bilesen::serit(tur, format!("Tamamlanması gerekenler: {}", eksikler.join(" · "))));
        }

        govde = govde
            .push(self.genel_karti(k))
            .push(self.kaynak_karti(k))
            .push(self.kosul_karti(k))
            .push(self.gonderim_karti(k))
            .push(self.alici_karti(k))
            .push(self.icerik_karti(k))
            .push(self.deneme_karti(k));

        scrollable(container(govde).padding(bilesen::ic_bosluk(20.0, 28.0, 28.0, 8.0)).max_width(980))
            .height(Fill)
            .width(Fill)
            .style(tema::kaydirma)
            .into()
    }

    /// Yeni mailde İçerik adımına gelince konu ve mesaj boşsa kullanılabilir
    /// bir öneriyle doldurulur (kutudaki gri örnek metin dolu sanılmasın).
    fn icerigi_oner(&mut self, a: YeniAdim) {
        if a != YeniAdim::Icerik {
            return;
        }
        let Some(k) = self.secili_kural_mut() else { return };
        if k.konu.trim().is_empty() {
            k.konu = format!("{} - {{{{kayit_sayisi}}}} kayıt ({{{{tarih}}}})", k.ad.trim());
        }
        if k.govde.trim().is_empty() {
            k.govde = "Sayın Yetkili,\n\n{{tarih}} itibarıyla koşula uyan {{kayit_sayisi}} kayıt aşağıda listelenmiştir. Kayıtların tamamı ekteki dosyalardadır.\n\n{{tablo}}\n\nBilgilerinize sunulur.".into();
            let metin = k.govde.clone();
            self.kural.govde = text_editor::Content::with_text(&metin);
        }
    }

    /// Yeni mail akışında İleri'yi engelleyen durum (yoksa None).
    fn yeni_adim_engeli(&self, k: &Kural, a: YeniAdim) -> Option<String> {
        let mut eksik = adim_sorunlari(k, a);
        if a == YeniAdim::Kosullar {
            eksik.extend(self.kosul_tur_sorunlari(k));
        }
        if !eksik.is_empty() {
            return Some(eksik.join(" · "));
        }
        if a == YeniAdim::Kaynak {
            // Sonraki adımlar kolonlara ihtiyaç duyar.
            return match self.kaynak_durumu(k) {
                Some(Yukleme::Hazir(_)) => None,
                Some(Yukleme::Yukleniyor) => Some("Kolonlar okunuyor…".into()),
                Some(Yukleme::Hata(_)) => Some("Veri kaynağı okunamadı; hatayı giderin".into()),
                None if !self.vt_ayarli() => Some("Önce Veritabanı sayfasında bağlantı bilgilerini girin".into()),
                None if k.kaynak == KaynakTuru::Sorgu => Some("\"Sorguyu doğrula\"ya basın".into()),
                None => Some("Kolonlar okunuyor…".into()),
            };
        }
        None
    }

    fn yeni_mail_duzenleyici<'a>(&'a self, k: &'a Kural, (adim, en_ileri): (YeniAdim, YeniAdim)) -> Oge<'a, Mesaj> {
        let ust = column![
            row![
                column![
                    text("Yeni mail").size(18).font(KALIN).color(tema::METIN),
                    text(format!("Adım {} / {} · {}", adim.sira() + 1, YeniAdim::HEPSI.len(), adim.ad())).size(12).color(tema::SOLUK),
                ]
                .spacing(0)
                .width(Fill),
                bilesen::metin_dugme("Vazgeç", Some(ikon::KAPAT), Some(Mesaj::Kural(KuralMesaji::YeniVazgec))),
            ]
            .align_y(Center),
            bilesen::adimlar(&YeniAdim::HEPSI.map(YeniAdim::ad), adim.sira(), en_ileri.sira(), |i| {
                Mesaj::Kural(KuralMesaji::YeniGit(YeniAdim::HEPSI[i]))
            }),
        ]
        .spacing(14);

        let mut govde = column![].spacing(16);
        match adim {
            YeniAdim::Kaynak => {
                govde = govde
                    .push(bilesen::serit(
                        Tur::Bilgi,
                        "Mailin hangi verilerden hazırlanacağını seçin: bir tablo veya view ya da kendi yazacağınız bir SELECT sorgusu. Mail adı bu programda ve eklerin dosya adında görünür.",
                    ))
                    .push(kart("Mail adı", None, None, girdi("Ör. Tahsisi bitecek taşınmazlar", &k.ad, KuralMesaji::Ad)))
                    .push(self.kaynak_karti(k));
            }
            YeniAdim::Kosullar => {
                govde = govde
                    .push(bilesen::serit(
                        Tur::Bilgi,
                        "Maile hangi kayıtların gireceğini belirleyin. Koşul eklemezseniz kaynaktaki tüm kayıtlar gönderilir. Kaç kaydın uyduğu kartın altında kendiliğinden güncellenir.",
                    ))
                    .push(self.kosul_karti(k));
            }
            YeniAdim::Gonderim => {
                govde = govde
                    .push(bilesen::serit(
                        Tur::Bilgi,
                        "Mailin ne zaman ve kime gideceğini seçin. Kartın altındaki özet, seçiminize göre mailin ne zaman gideceğini anlatır.",
                    ))
                    .push(self.gonderim_karti(k))
                    .push(self.alici_karti(k));
            }
            YeniAdim::Icerik => {
                govde = govde
                    .push(bilesen::serit(Tur::Bilgi, "Mailin konusunu, mesajını ve tabloda görünecek kolonları belirleyin."))
                    .push(self.icerik_karti(k));
            }
            YeniAdim::Dene => {
                govde = govde
                    .push(bilesen::serit(
                        Tur::Bilgi,
                        "\"Örnek mail gönder\" ile maili kendi test adresinize gönderip görünümünü kontrol edin. Hazırsa maili aktif edip kaydedin.",
                    ))
                    .push(self.deneme_karti(k))
                    .push(self.aktif_karti(k));
            }
        }

        let engel = self.yeni_adim_engeli(k, adim);
        let geri: Oge<'a, Mesaj> = match adim.onceki() {
            Some(_) => bilesen::ikincil_dugme("Geri", None, Some(Mesaj::Kural(KuralMesaji::YeniGeri))),
            None => bilesen::bosluk(0.0),
        };
        let bilgi: Oge<'a, Mesaj> = match (&engel, adim) {
            (_, YeniAdim::Dene) => bilesen::bosluk(0.0),
            (Some(e), _) => text(format!("Devam etmek için: {e}")).size(13).color(tema::UYARI_KOYU).into(),
            (None, _) => bilesen::bosluk(0.0),
        };
        let ileri = if adim == YeniAdim::Dene {
            let tamam = !k.aktif || self.tum_sorunlar(k).is_empty();
            bilesen::ana_dugme(if k.aktif { "Aktif et ve kaydet" } else { "Pasif olarak kaydet" }, None, tamam.then_some(Mesaj::Kural(KuralMesaji::YeniBitir)))
        } else {
            bilesen::ana_dugme("İleri", None, engel.is_none().then_some(Mesaj::Kural(KuralMesaji::YeniIleri)))
        };
        let alt = container(row![geri, container(bilgi).width(Fill).center_x(Fill), ileri].spacing(16).align_y(Center))
            .padding([14, 28])
            .width(Fill)
            .style(tema::alt_serit);

        column![
            scrollable(container(column![ust, govde].spacing(18)).padding(bilesen::ic_bosluk(20.0, 28.0, 28.0, 8.0)).max_width(980))
                .height(Fill)
                .width(Fill)
                .style(tema::kaydirma),
            alt,
        ]
        .width(Fill)
        .height(Fill)
        .into()
    }

    /// Son adım: aktif etme ve gönderim uyarısı.
    fn aktif_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let mut c = column![
            container(
                toggler(k.aktif)
                    .label(if k.aktif { "Aktif: kaydedince gönderime başlar" } else { "Pasif: kaydedilir ama gönderilmez" })
                    .size(20)
                    .text_size(14)
                    .spacing(10)
                    .on_toggle(|b| Mesaj::Kural(KuralMesaji::Aktif(b)))
                    .style(tema::anahtar),
            )
            .height(38)
            .center_y(38),
        ]
        .spacing(12);
        if k.aktif {
            let eksik = self.tum_sorunlar(k);
            c = c.push(if eksik.is_empty() {
                bilesen::serit(
                    Tur::Uyari,
                    "Kaydettiğinizde bu mail, koşula şu an uyan tüm kayıtlarla hemen bir kez gönderilir. Sonra seçtiğiniz gönderim ayarlarına göre gider.",
                )
            } else {
                bilesen::serit(Tur::Uyari, format!("Aktif etmeden önce tamamlayın: {}", eksik.join(" · ")))
            });
        } else {
            c = c.push(bilesen::aciklama("Maili pasif kaydedip daha sonra Mailler sayfasında Durum'u Aktif yaparak gönderime başlatabilirsiniz."));
        }
        if !matches!(self.servis, Some(Ok(Some(windows_service::service::ServiceState::Running)))) {
            c = c.push(bilesen::serit(Tur::Uyari, "Servis çalışmıyor; mailler ancak servis çalışırken gönderilir. Servis sayfasından kurup başlatabilirsiniz."));
        }
        kart("Durum", None, None, c)
    }

    fn genel_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let ad = alan("Mail adı", None, girdi("Ör. Tahsisi bitecek taşınmazlar", &k.ad, |s| KuralMesaji::Ad(s)));
        let durum = column![
            etiket("Durum", Some("Pasif mailler gönderilmez. Maili hazırlarken pasif tutup, \"Örnek mail gönder\" ile denedikten sonra açabilirsiniz.")),
            container(
                toggler(k.aktif)
                    .label(if k.aktif { "Aktif" } else { "Pasif" })
                    .size(20)
                    .text_size(14)
                    .spacing(10)
                    .on_toggle(|b| Mesaj::Kural(KuralMesaji::Aktif(b)))
                    .style(tema::anahtar),
            )
            .height(38)
            .center_y(38),
        ]
        .spacing(6)
        .width(Shrink);
        kart(
            "Genel",
            None,
            Some(bilesen::tehlike_dugme("Maili sil", Some(ikon::SIL), Some(Mesaj::Kural(KuralMesaji::SilOnayi)))),
            row![ad, durum].spacing(24),
        )
    }

    fn kaynak_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let secici = bilesen::segment(
            &[(KaynakTuru::Tablo, "Tablo veya view"), (KaynakTuru::Sorgu, "SQL sorgusu")],
            k.kaynak,
            |t| Mesaj::Kural(KuralMesaji::Kaynak(t)),
        );
        let mut icerik = column![container(secici).width(360)].spacing(14);

        if !self.vt_ayarli() {
            icerik = icerik.push(bilesen::serit(Tur::Uyari, "Önce Veritabanı sayfasında bağlantı bilgilerini girin."));
            return kart("Veri kaynağı", None, None, icerik);
        }

        match k.kaynak {
            KaynakTuru::Tablo => {
                let secim: Oge<'a, Mesaj> = match self.tablolar.as_ref().map(|(_, d)| d) {
                    Some(Yukleme::Hazir(v)) => {
                        let secili = v.iter().find(|t| t.sema == k.sema && t.ad == k.tablo);
                        column![
                            combo_box(&self.tablo_kutusu, "Tablo adı yazarak arayın", secili, |t| Mesaj::Kural(KuralMesaji::Tablo(t)))
                                .width(Fill)
                                .padding([8, 10])
                                .size(14)
                                .input_style(tema::girdi),
                            bilesen::aciklama(format!("{} tablo ve view arasında arayın. Adın bir kısmını yazmanız yeterli (ör. temin).", v.len())),
                        ]
                        .spacing(6)
                        .into()
                    }
                    Some(Yukleme::Hata(e)) => column![
                        bilesen::serit(Tur::Hata, format!("Tablo listesi alınamadı: {e}")),
                        bilesen::ikincil_dugme("Tekrar dene", None, Some(Mesaj::Kural(KuralMesaji::TablolariYenile))),
                    ]
                    .spacing(8)
                    .into(),
                    _ => bilesen::aciklama("Tablolar yükleniyor…"),
                };
                icerik = icerik.push(alan(
                    "Tablo / view",
                    Some("Veritabanı kullanıcısının okuyabildiği tablo ve view'ler listelenir. Join gereken durumlarda \"SQL sorgusu\"nu seçin veya veritabanında bir view hazırlayın."),
                    secim,
                ));
            }
            KaynakTuru::Sorgu => {
                let editor = text_editor(&self.kural.sorgu)
                    .placeholder("SELECT t.objectid, t.ada, t.parsel, i.adi AS il_adi\nFROM tablo t\n  LEFT JOIN iller i ON i.objectid = t.il_id\nWHERE …")
                    .on_action(|a| Mesaj::Kural(KuralMesaji::Sorgu(a)))
                    .font(MONO)
                    .size(13)
                    .height(190)
                    .padding(12)
                    .style(tema::editor);
                icerik = icerik.push(alan(
                    "SELECT sorgusu",
                    Some("Join içeren sorgular dahil her SELECT yazılabilir. Sorgu her zaman salt okunur bir işlem içinde çalışır: veritabanında ekleme, güncelleme veya silme yapamaz. Aynı adlı kolonlara AS ile farklı ad verin (ör. iller.adi AS il_adi). Sondaki noktalı virgül önemli değildir."),
                    editor,
                ));
                let durum: Oge<'a, Mesaj> = match self.kaynak_durumu(k) {
                    Some(Yukleme::Yukleniyor) => bilesen::aciklama("Doğrulanıyor…"),
                    Some(Yukleme::Hazir((v, _))) => row![
                        bilesen::ikon(ikon::ONAY, 16.0, tema::BASARI_KOYU),
                        text(format!("Sorgu geçerli, {} kolon", v.len())).size(13).color(tema::BASARI_KOYU)
                    ]
                    .spacing(6)
                    .align_y(Center)
                    .into(),
                    Some(Yukleme::Hata(_)) | None if k.sorgu.trim().is_empty() => bilesen::aciklama(""),
                    Some(Yukleme::Hata(_)) => bilesen::aciklama(""),
                    None => bilesen::aciklama("Sorgu değişti; kolonları güncellemek için doğrulayın."),
                };
                icerik = icerik.push(
                    row![
                        bilesen::ikincil_dugme(
                            "Sorguyu doğrula",
                            Some(ikon::ONAY),
                            (!k.sorgu.trim().is_empty()).then_some(Mesaj::Kural(KuralMesaji::SorguyuDogrula))
                        ),
                        durum
                    ]
                    .spacing(14)
                    .align_y(Center),
                );
            }
        }
        if let Some(Yukleme::Hata(e)) = self.kaynak_durumu(k) {
            icerik = icerik.push(bilesen::serit(Tur::Hata, e.as_str()));
        }
        kart("Veri kaynağı", None, None, icerik)
    }

    fn kosul_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let kolonlar = self.kolonlar(k);
        let adlar: Vec<String> = kolonlar.iter().map(|c| c.ad.clone()).collect();
        let mut liste = column![].spacing(10);
        for (i, x) in k.kosullar.iter().enumerate() {
            let tur = KolonTuru::bul(kolonlar, &x.kolon);
            // Eski bir ayarda türe uymayan işlem varsa listede yine görünür.
            let mut secenekler: Vec<IslemSecenegi> = tur.islemler().iter().map(|&islem| IslemSecenegi { islem, etiket: tur.etiket(islem) }).collect();
            if !tur.islemler().contains(&x.islem) {
                secenekler.push(IslemSecenegi { islem: x.islem, etiket: tur.etiket(x.islem) });
            }
            let mut satir = row![
                pick_list(adlar.clone(), (!x.kolon.is_empty()).then(|| x.kolon.clone()), move |s| Mesaj::Kural(KuralMesaji::KosulKolon(i, s)))
                    .placeholder("Kolon")
                    .width(230)
                    .padding([8, 10])
                    .text_size(14)
                    .style(tema::secim),
                pick_list(secenekler, Some(IslemSecenegi { islem: x.islem, etiket: tur.etiket(x.islem) }), move |s| {
                    Mesaj::Kural(KuralMesaji::KosulIslem(i, s.islem))
                })
                .width(210)
                .padding([8, 10])
                .text_size(14)
                .style(tema::secim),
            ]
            .spacing(10)
            .align_y(Center);
            if x.islem == Islem::KalanSure {
                satir = satir.push(
                    row![
                        container(girdi("30", &x.deger, move |s| KuralMesaji::KosulDeger(i, s))).width(80),
                        pick_list(&SureBirimi::HEPSI[..], Some(x.birim.unwrap_or_default()), move |b| Mesaj::Kural(KuralMesaji::KosulBirim(i, b)))
                            .width(Fill)
                            .padding([8, 10])
                            .text_size(14)
                            .style(tema::secim),
                    ]
                    .spacing(8)
                    .align_y(Center)
                    .width(Fill),
                );
            } else if x.islem.deger_ister() {
                satir = satir.push(match tur {
                    KolonTuru::Tarih => girdi("GG.AA.YYYY", &self.tarih_kutusu(i, x), move |s| KuralMesaji::KosulTarih(i, s)),
                    KolonTuru::Sayi => girdi("Sayı, ör. 1500", &x.deger, move |s| KuralMesaji::KosulDeger(i, s)),
                    KolonTuru::Mantik => girdi("true veya false", &x.deger, move |s| KuralMesaji::KosulDeger(i, s)),
                    _ => girdi("Değer", &x.deger, move |s| KuralMesaji::KosulDeger(i, s)),
                });
            } else {
                satir = satir.push(bilesen::yatay_bosluk());
            }
            satir = satir.push(bilesen::ikon_dugme(ikon::KAPAT, "Koşulu kaldır", Some(Mesaj::Kural(KuralMesaji::KosulSil(i)))));
            liste = liste.push(satir);
            if let Some(s) = kosul_sorunu(tur, x) {
                liste = liste.push(text(s).size(12).color(tema::HATA_KOYU));
            }
        }
        if adlar.is_empty() && !k.kosullar.is_empty() {
            liste = liste.push(bilesen::aciklama("Kolonları listelemek için önce veri kaynağını seçin veya sorguyu doğrulayın."));
        }
        liste = liste.push(bilesen::metin_dugme("Koşul ekle", Some(ikon::ARTI), Some(Mesaj::Kural(KuralMesaji::KosulEkle))));
        liste = liste.push(bilesen::ayrac());
        liste = liste.push(self.kosul_ozeti(k));
        kart(
            "Koşullar",
            None,
            Some(bilesen::soru(
                "Mailde yalnızca bu koşulların hepsini sağlayan kayıtlar listelenir. İşlemler kolonun türüne göre listelenir: tarih kolonlarında \"bu tarihten sonra\", \"önce\" ve \"kalan süre\" (bugünden itibaren seçilen süre içinde dolanlar; tarihi geçmişler hariç, her gün yeniden hesaplanır). Tarihleri GG.AA.YYYY biçiminde yazın. Metinlerde \"eşittir\" büyük/küçük harfe duyarlıdır, \"içerir\" değildir. SQL sorgusu kullanıyorsanız koşullar sorgunun sonucuna ayrıca uygulanır.",
            )),
            liste,
        )
    }

    /// Koşulların düz Türkçe özeti ve şu an uyan kayıt sayısı (kendiliğinden güncellenir).
    fn kosul_ozeti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let kolonlar = self.kolonlar(k);
        let mut c = column![text("Maile girecek kayıtlar").size(13).font(KALIN).color(tema::METIN)].spacing(4);
        let tam: Vec<&Kosul> = k.kosullar.iter().filter(|x| !x.kolon.is_empty()).collect();
        if tam.is_empty() {
            c = c.push(text("Kaynaktaki tüm kayıtlar (koşul yok).").size(13).color(tema::IKINCIL));
        }
        for x in &tam {
            let ad = k.mail_kolonlari.iter().find(|m| m.kolon == x.kolon && !m.baslik.trim().is_empty()).map_or(x.kolon.as_str(), |m| m.baslik.trim());
            let ifade = kosul_ifadesi(KolonTuru::bul(kolonlar, &x.kolon), x);
            c = c.push(text(format!("•  {ad}: {ifade}")).size(13).color(tema::IKINCIL));
        }
        if tam.len() > 1 {
            c = c.push(bilesen::aciklama("Kayıt bu koşulların hepsini birlikte sağlamalıdır."));
        }
        c = c.push(bilesen::bosluk(4.0));
        c = c.push(match &self.kural.sayi {
            None => bilesen::aciklama("Koşullar tamamlanınca kaç kaydın uyduğu burada görünür."),
            Some(Yukleme::Yukleniyor) => bilesen::aciklama("Sayılıyor…"),
            Some(Yukleme::Hazir(s)) => sayim_gorunumu(s),
            Some(Yukleme::Hata(e)) => text(e.as_str()).size(13).color(tema::HATA_KOYU).into(),
        });
        c.into()
    }

    fn gonderim_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let mut icerik = column![].spacing(16);
        let zaman = GonderimZamani::kuraldan(k);
        icerik = icerik.push(alan(
            "Mail ne zaman gitsin?",
            None,
            container(bilesen::segment(
                &[
                    (Some(GonderimZamani::YeniKayit), "Yeni kayıt gelince"),
                    (Some(GonderimZamani::GunSaat), "Belirli gün ve saatte"),
                    (Some(GonderimZamani::Ikisi), "İkisi de"),
                ],
                zaman,
                |z| Mesaj::Kural(KuralMesaji::Zaman(z.unwrap_or(GonderimZamani::YeniKayit))),
            ))
            .width(Fill)
            .max_width(620),
        ));
        if k.anlik_gonder {
            let pk = match self.kaynak_durumu(k) {
                Some(Yukleme::Hazir((_, Some(p)))) => Some(p.as_str()),
                _ => None,
            };
            icerik = icerik.push(bilesen::aciklama(
                "Servis veritabanına kısa aralıklarla bakar (varsayılan 30 sn). Koşula daha önce olmayan bir kayıt girince mail hemen gider; koşuldan kayıt çıkması mail göndermez.",
            ));
            if pk.is_some_and(|p| p == k.anahtar_kolon) {
                icerik = icerik.push(
                    row![
                        bilesen::ikon(ikon::ONAY, 15.0, tema::BASARI_KOYU),
                        text(format!("Yeni kayıtlar \"{}\" kolonuyla tanınır (tablonun birincil anahtarı).", k.anahtar_kolon)).size(13).color(tema::IKINCIL),
                    ]
                    .spacing(6)
                    .align_y(Center),
                );
            } else {
                let adlar: Vec<String> = self.kolonlar(k).iter().map(|c| c.ad.clone()).collect();
                icerik = icerik.push(
                    container(alan(
                        "Kayıtları ayırt eden kolon",
                        Some("Her kaydı tekil tanımlayan kolon (genellikle id veya objectid). Koşula yeni giren kayıt bununla tanınır. Tablonun birincil anahtarı varsa kendiliğinden seçilir; SQL sorgusunda siz seçersiniz."),
                        pick_list(adlar, (!k.anahtar_kolon.is_empty()).then(|| k.anahtar_kolon.clone()), |s| Mesaj::Kural(KuralMesaji::Anahtar(s)))
                            .placeholder("Kolon seçin")
                            .width(Fill)
                            .padding([8, 10])
                            .text_size(14)
                            .style(tema::secim),
                    ))
                    .width(360),
                );
            }
        }
        if k.zamanli_gonder {
            let mut gunler = row![].spacing(6);
            for (g, ad) in GUNLER {
                gunler = gunler.push(bilesen::cip(ad, k.rapor_gunleri.contains(&g), Mesaj::Kural(KuralMesaji::Gun(g))));
            }
            icerik = icerik.push(
                row![
                    alan("Günler", None, gunler),
                    container(alan("Saat", Some("24 saat biçiminde, ör. 08:30. Servis o saatte çalışmıyorsa mail, en geç 12 saat içinde açıldığında gönderilir."), girdi("08:00", &k.rapor_saati, KuralMesaji::Saat))).width(150),
                ]
                .spacing(24),
            );
        }
        if zaman.is_none() {
            icerik = icerik.push(bilesen::serit(Tur::Uyari, "Bir seçenek seçin. Seçilmezse mail yalnızca aktif edildiğinde veya tanımı değiştiğinde gider."));
        }
        // "Kayıt yoksa da gönder" yalnızca zamanlanmış gönderimde anlamlıdır (anlık gönderim
        // yeni kayıt olmadan tetiklenmez); eski ayarda açıksa kapatılabilsin diye görünür.
        if k.zamanli_gonder || k.bos_rapor_gonder {
            icerik = icerik.push(
                row![
                    checkbox(k.bos_rapor_gonder)
                        .label("Koşula uyan kayıt yoksa da gönder")
                        .size(16)
                        .text_size(14)
                        .on_toggle(|b| Mesaj::Kural(KuralMesaji::BosRapor(b)))
                        .style(tema::onay_kutusu),
                    bilesen::soru("İşaretlenirse gönderim anında (seçilen gün ve saatte veya mail aktif edildiğinde) koşula uyan kayıt olmasa da \"0 kayıt\" maili gider. İşaretlenmezse kayıt yokken mail gitmez."),
                ]
                .spacing(6)
                .align_y(Center),
            );
        }
        let eslesen = match &self.kural.sayi {
            Some(Yukleme::Hazir(s)) => Some(s.eslesen),
            _ => None,
        };
        icerik = icerik.push(bilesen::serit(Tur::Bilgi, gonderim_cumlesi(k, eslesen)));
        // Kaydedilmiş tanıma göre gönderimi tetikleyen bir değişiklik varsa uyarılır.
        let kayitli = self.kayitli.kurallar.iter().find(|x| x.id == k.id);
        let tetikler = k.aktif && kayitli.is_none_or(|x| !x.aktif || x.tanim_imzasi() != k.tanim_imzasi());
        if tetikler {
            icerik = icerik.push(bilesen::serit(
                Tur::Uyari,
                "Kaydettiğinizde bu mail, koşula şu an uyan tüm kayıtlarla hemen bir kez gönderilir (mail aktif edildi veya veri kaynağı, koşul, gönderim ayarı ya da alıcı değişti).",
            ));
        }
        kart(
            "Gönderim",
            None,
            Some(bilesen::soru(
                "Her mail, o an koşula uyan tüm kayıtları tek mailde tablo olarak gönderir; tamamı ayrıca Excel ve PDF olarak eklenir. Aynı kayıt her mailde yer alır. Mail aktif edildiğinde veya veri kaynağı, koşullar, gönderim ayarları ya da alıcılar değişip kaydedildiğinde de hemen bir kez gönderilir. Konu, mesaj ve maildeki kolonlardaki değişiklikler hemen gönderim yapmaz; sonraki mailde kullanılır.",
            )),
            icerik,
        )
    }

    fn alici_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let mut icerik = column![].spacing(14);
        icerik = icerik.push(
            row![
                alan(
                    "Kime",
                    Some("Her mailin gideceği sabit adresler. Birden fazla adresi virgülle ayırın."),
                    girdi("ornek@kurum.gov.tr, ekip@kurum.gov.tr", &k.sabit_alicilar, KuralMesaji::Kime)
                ),
                alan("Bilgi (CC)", Some("Mailin bilgi olarak gideceği adresler. Virgülle ayırın."), girdi("", &k.bilgi_alicilar, KuralMesaji::Bilgi)),
            ]
            .spacing(20),
        );
        kart("Alıcılar", None, None, icerik)
    }

    fn icerik_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let kolonlar = self.kolonlar(k);
        let konu_ipucu = "{{kayit_sayisi}} listedeki kayıt sayısıyla, {{tarih}} bugünün tarihiyle değiştirilir.";
        let mesaj_ipucu = "{{kayit_sayisi}} listedeki kayıt sayısıyla, {{tarih}} bugünün tarihiyle değiştirilir. Kayıt tablosu {{tablo}} yazdığınız yere gelir (ayrı bir satıra yazın); {{tablo}} yoksa mesajın altına gelir. Kayıtların tamamı ekteki Excel ve PDF dosyalarındadır.";
        let mut icerik = column![
            alan("Konu", Some(konu_ipucu), girdi("{{kayit_sayisi}} kayıt - {{tarih}}", &k.konu, KuralMesaji::Konu)),
            alan(
                "Mesaj",
                Some(mesaj_ipucu),
                text_editor(&self.kural.govde)
                    .placeholder("Sayın yetkili,\n\naşağıdaki kayıtlar bilginize sunulur.")
                    .on_action(|a| Mesaj::Kural(KuralMesaji::Govde(a)))
                    .size(14)
                    .height(130)
                    .padding(12)
                    .style(tema::editor),
            ),
        ]
        .spacing(14);

        // Bu türde karşılığı olmayan alanlar mailde boş kalır: önceden uyar.
        let tablo = crate::sablon::TABLO;
        let mut gecersiz: Vec<String> = Vec::new();
        for (a, govdede) in crate::sablon::yer_tutucular(&k.konu)
            .into_iter()
            .map(|a| (a, false))
            .chain(crate::sablon::yer_tutucular(&k.govde).into_iter().map(|a| (a, true)))
        {
            let var = a == "kayit_sayisi" || a == "tarih" || (govdede && a == tablo);
            if !var && !gecersiz.contains(&a) {
                gecersiz.push(a);
            }
        }
        if !gecersiz.is_empty() {
            let adlar = gecersiz.iter().map(|a| format!("{{{{{a}}}}}")).collect::<Vec<_>>().join(", ");
            let metin = format!("{adlar} mailde boş kalır. Konu ve mesajda yalnızca {{{{kayit_sayisi}}}} ve {{{{tarih}}}}, mesajda ayrıca tablonun yeri için {{{{tablo}}}} kullanılabilir; kayıtların bilgileri maildeki tabloda ve ekteki Excel ve PDF dosyalarında yer alır. Gösterilecek kolonları aşağıdan seçin.");
            icerik = icerik.push(bilesen::serit(Tur::Uyari, metin));
        }
        if crate::sablon::yer_tutucular(&k.govde).iter().filter(|a| *a == tablo).count() > 1 {
            icerik = icerik.push(bilesen::serit(Tur::Uyari, "Mesajda birden çok {{tablo}} var; tablo yalnızca ilkinin yerine gelir, diğerleri boş kalır."));
        }

        // Eklenebilir alanlar (mesaja imlecin olduğu yere eklenir)
        let alanlar: Vec<String> = vec!["kayit_sayisi".into(), "tarih".into(), tablo.into()];
        {
            let mut cipler = row![text("Ekle:").size(12).color(tema::SOLUK)].spacing(6).align_y(Center);
            for a in alanlar {
                cipler = cipler.push(bilesen::cip(format!("{{{{{a}}}}}"), false, Mesaj::Kural(KuralMesaji::AlanEkle(a))));
            }
            icerik = icerik.push(cipler.wrap().vertical_spacing(6));
        }

        icerik = icerik.push(
            container(alan(
                "Mailde gösterilecek kayıt sayısı",
                Some("Mailin içindeki tabloda en fazla bu kadar kayıt gösterilir (1–200). Gmail 100 KB'tan büyük mailleri kestiği için çok kolonlu tablolarda bu sayıdan az kayıt gösterilebilir (9 kolonda yaklaşık 30). Daha fazla kayıt varsa tablonun altında \"Tabloda … kaydın ilk … tanesi gösterilmektedir\" notu yer alır. Kayıtların tamamı Excel ve PDF dosyası olarak eklenir (30'dan fazla kolonda yalnızca Excel); ekler E-posta sayfasındaki mail boyutu sınırını aşmayacak şekilde hazırlanır."),
                girdi("20", &if k.onizleme_sayisi == 0 { String::new() } else { k.onizleme_sayisi.to_string() }, KuralMesaji::Onizleme),
            ))
            .width(300),
        );
        icerik = icerik.push(bilesen::ayrac()).push(self.kolon_secici(k, kolonlar));

        kart("Mail içeriği", None, None, icerik)
    }

    fn kolon_secici<'a>(&'a self, k: &'a Kural, kolonlar: &'a [Kolon]) -> Oge<'a, Mesaj> {
        let ipucu = "Seçilen kolonlar mail içindeki tabloda bu sırayla yer alır; başlıklarını değiştirebilirsiniz. Hiçbiri seçilmezse tüm kolonlar gösterilir (geometri ve ikili veri kolonları hariç). Excel ve PDF eklerinde de aynı kolonlar yer alır. 30'dan fazla kolon varsa mailde ilk 12 kolon görünür ve PDF eklenmez; kolonların tamamı Excel'dedir.";
        let secili_sayi = k.mail_kolonlari.len();
        let genis = genis_tablo_uyarisi(k, kolonlar);
        let mut ust = row![etiket("Mailde gösterilecek kolonlar", Some(ipucu)), bilesen::yatay_bosluk()].spacing(10).align_y(Center);
        if kolonlar.len() > 8 {
            ust = ust.push(
                container(
                    text_input("Kolon ara", &self.kural.kolon_ara)
                        .on_input(|s| Mesaj::Kural(KuralMesaji::KolonAra(s)))
                        .padding([6, 10])
                        .size(13)
                        .style(tema::girdi),
                )
                .width(220),
            );
        }
        let ozet = if secili_sayi == 0 && genis.is_some() {
            "Seçim yok".to_string()
        } else if secili_sayi == 0 {
            "Seçim yok: tüm kolonlar gösterilir".to_string()
        } else {
            format!("{secili_sayi} kolon seçili")
        };
        ust = ust.push(bilesen::aciklama(ozet));

        if kolonlar.is_empty() && k.mail_kolonlari.is_empty() {
            return column![ust, bilesen::aciklama("Kolonları listelemek için önce veri kaynağını seçin veya sorguyu doğrulayın.")].spacing(10).into();
        }

        let mut liste = column![].spacing(2);
        let n = k.mail_kolonlari.len();
        for (i, m) in k.mail_kolonlari.iter().enumerate() {
            let tur = kolonlar.iter().find(|c| c.ad == m.kolon).map(|c| c.tur_adi.as_str()).unwrap_or("kaynakta yok");
            liste = liste.push(
                container(
                    row![
                        checkbox(true).on_toggle(|b| Mesaj::Kural(KuralMesaji::KolonSec(m.kolon.clone(), b))).size(16).style(tema::onay_kutusu),
                        column![text(&m.kolon).size(13).font(KALIN).color(tema::METIN), text(tur).size(11).color(tema::SOLUK)].width(210),
                        text_input(&m.kolon, &m.baslik)
                            .on_input(|s| Mesaj::Kural(KuralMesaji::KolonBaslik(m.kolon.clone(), s)))
                            .padding([6, 10])
                            .size(13)
                            .style(tema::girdi),
                        bilesen::ikon_dugme(ikon::YUKARI, "Yukarı taşı", (i > 0).then(|| Mesaj::Kural(KuralMesaji::KolonTasi(m.kolon.clone(), true)))),
                        bilesen::ikon_dugme(ikon::ASAGI, "Aşağı taşı", (i + 1 < n).then(|| Mesaj::Kural(KuralMesaji::KolonTasi(m.kolon.clone(), false)))),
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
                .padding([6, 10])
                .style(|_| container::Style { background: Some(tema::ANA_ACIK.into()), border: iced::Border { radius: 8.0.into(), ..Default::default() }, ..Default::default() }),
            );
        }
        let ara = self.kural.kolon_ara.to_lowercase();
        let mut secilmemis = 0;
        for c in kolonlar.iter().filter(|c| !k.mail_kolonlari.iter().any(|m| m.kolon == c.ad)) {
            if !ara.is_empty() && !c.ad.to_lowercase().contains(&ara) {
                continue;
            }
            secilmemis += 1;
            liste = liste.push(
                container(
                    row![
                        checkbox(false).on_toggle(|b| Mesaj::Kural(KuralMesaji::KolonSec(c.ad.clone(), b))).size(16).style(tema::onay_kutusu),
                        text(&c.ad).size(13).color(tema::IKINCIL).width(210),
                        text(&c.tur_adi).size(11).color(tema::SOLUK).width(Fill),
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
                .padding([7, 10]),
            );
        }
        let yukseklik = (n as f32 * 46.0 + secilmemis as f32 * 33.0 + 10.0).min(340.0);
        let kutu = container(scrollable(liste).spacing(6).height(yukseklik).style(tema::kaydirma))
            .width(Fill)
            .padding(4)
            .style(|_| container::Style { border: iced::Border { color: tema::CIZGI, width: 1.0, radius: 10.0.into() }, ..Default::default() });
        let mut icerik = column![ust].spacing(10);
        if let Some(u) = genis {
            icerik = icerik.push(bilesen::serit(Tur::Uyari, u));
        }
        icerik.push(kutu).into()
    }

    fn deneme_karti<'a>(&'a self, _k: &'a Kural) -> Oge<'a, Mesaj> {
        let sayi: Oge<'a, Mesaj> = match &self.kural.sayi {
            None => bilesen::aciklama("\"Eşleşen kayıtları say\": koşula şu an kaç kayıt uyduğunu gösterir; hiç uymuyorsa hangi koşulun kayıtları elediğini de gösterir."),
            Some(Yukleme::Yukleniyor) => bilesen::aciklama("Sayılıyor…"),
            Some(Yukleme::Hazir(s)) => sayim_gorunumu(s),
            Some(Yukleme::Hata(e)) => text(e.as_str()).size(13).color(tema::HATA_KOYU).into(),
        };
        let gonderiliyor = matches!(self.kural.ornek, Some(Yukleme::Yukleniyor));
        let sag = row![
            bilesen::ikincil_dugme(
                if gonderiliyor { "Gönderiliyor…" } else { "Örnek mail gönder" },
                Some(ikon::GONDER),
                (!gonderiliyor).then_some(Mesaj::Kural(KuralMesaji::OrnekGonder))
            ),
            bilesen::soru("Mail, koşula şu an uyan gerçek kayıtlarla doldurulup yalnızca E-posta sayfasındaki test adresine gönderilir (Kime ve CC'ye gitmez, Loglar'a yazılmaz). Koşula uyan tüm kayıtlar, Excel ve PDF ekleriyle birlikte gerçek maildeki gibi kullanılır. Uyan kayıt yoksa kolon adlarıyla gönderilir. Kaydetmeniz gerekmez."),
        ]
        .spacing(6)
        .align_y(Center);
        kart(
            "Dene",
            None,
            None,
            column![
                row![
                    bilesen::ikincil_dugme("Eşleşen kayıtları say", Some(ikon::ARA), Some(Mesaj::Kural(KuralMesaji::Say))),
                    bilesen::yatay_bosluk(),
                    sag
                ]
                .spacing(14)
                .align_y(Center),
                sayi,
            ]
            .spacing(12),
        )
    }
}

/// "Eşleşen kayıtları say" sonucu; 0 ise hangi koşulun kayıtları elediğini gösterir.
fn sayim_gorunumu<'a>(s: &crate::vt::Sayim) -> Oge<'a, Mesaj> {
    if s.eslesen > 0 {
        return text(format!("Koşula şu an {} kayıt uyuyor", s.eslesen)).size(13).font(KALIN).color(tema::METIN).into();
    }
    let mut c = column![text("Koşula şu an uyan kayıt yok (0)").size(13).font(KALIN).color(tema::HATA_KOYU)].spacing(3);
    if let Some(n) = s.kaynak {
        c = c.push(bilesen::aciklama(format!("Kaynakta toplam {n} kayıt var.")));
    }
    for (aciklama, n) in &s.kosullar {
        let renk = if *n == 0 { tema::HATA_KOYU } else { tema::IKINCIL };
        c = c.push(text(format!("Yalnız \"{aciklama}\" koşuluna uyan: {n}")).size(12).color(renk));
    }
    if s.kosullar.len() > 1 && s.kosullar.iter().all(|(_, n)| *n > 0) {
        c = c.push(bilesen::aciklama("Koşulların her biri tek başına kayıt buluyor, ama hepsini birlikte sağlayan kayıt yok."));
    }
    c.into()
}

/// Tek satırlık giriş kutusu.
fn girdi<'a>(yer_tutucu: &'a str, deger: &str, mesaj: impl Fn(String) -> KuralMesaji + 'a) -> Oge<'a, Mesaj> {
    text_input(yer_tutucu, deger)
        .on_input(move |s| Mesaj::Kural(mesaj(s)))
        .padding([8, 10])
        .size(14)
        .style(tema::girdi)
        .into()
}

/// Seçili kuralın alanlarını değiştiren mesajlar (saf; test edilebilir).
pub fn kurali_duzenle(k: &mut Kural, m: KuralMesaji) {
    use KuralMesaji as M;
    match m {
        M::Ad(s) => k.ad = s,
        M::Aktif(b) => k.aktif = b,
        M::Kaynak(t) => k.kaynak = t,
        M::Tablo(t) => {
            if k.sema != t.sema || k.tablo != t.ad {
                k.sema = t.sema;
                k.tablo = t.ad;
                // Başka tablonun anahtarı burada anlamsız; birincil anahtar yeniden önerilir.
                k.anahtar_kolon.clear();
            }
        }
        M::KosulEkle => k.kosullar.push(Kosul::default()),
        M::KosulKolon(i, s) => {
            if let Some(x) = k.kosullar.get_mut(i) {
                x.kolon = s;
            }
        }
        M::KosulIslem(i, s) => {
            if let Some(x) = k.kosullar.get_mut(i) {
                x.islem = s;
                if s == Islem::KalanSure {
                    x.birim.get_or_insert_default();
                    if x.sure().is_none() {
                        x.deger = "30".into();
                    }
                } else {
                    x.birim = None;
                }
            }
        }
        M::KosulDeger(i, s) => {
            if let Some(x) = k.kosullar.get_mut(i) {
                x.deger = s;
            }
        }
        M::KosulTarih(i, s) => {
            if let Some(x) = k.kosullar.get_mut(i) {
                // GG.AA.YYYY yazılır, YYYY-AA-GG saklanır; eksik yazılmışsa olduğu gibi kalır.
                x.deger = tarih_iso(&s).unwrap_or(s);
            }
        }
        M::KosulBirim(i, b) => {
            if let Some(x) = k.kosullar.get_mut(i) {
                x.birim = Some(b);
            }
        }
        M::KosulSil(i) => {
            if i < k.kosullar.len() {
                k.kosullar.remove(i);
            }
        }
        M::Anahtar(s) => k.anahtar_kolon = s,
        M::Zaman(z) => {
            k.anlik_gonder = matches!(z, GonderimZamani::YeniKayit | GonderimZamani::Ikisi);
            k.zamanli_gonder = matches!(z, GonderimZamani::GunSaat | GonderimZamani::Ikisi);
        }
        M::Gun(g) => {
            if let Some(i) = k.rapor_gunleri.iter().position(|x| *x == g) {
                k.rapor_gunleri.remove(i);
            } else {
                k.rapor_gunleri.push(g);
                k.rapor_gunleri.sort_unstable();
            }
        }
        M::Saat(s) => k.rapor_saati = s.chars().filter(|c| c.is_ascii_digit() || *c == ':').take(5).collect(),
        M::BosRapor(b) => k.bos_rapor_gonder = b,
        M::Kime(s) => k.sabit_alicilar = s,
        M::Bilgi(s) => k.bilgi_alicilar = s,
        M::Konu(s) => k.konu = s,
        M::KolonSec(kolon, secili) => {
            if secili {
                if !k.mail_kolonlari.iter().any(|m| m.kolon == kolon) {
                    k.mail_kolonlari.push(MailKolonu { kolon, baslik: String::new() });
                }
            } else {
                k.mail_kolonlari.retain(|m| m.kolon != kolon);
            }
        }
        M::KolonBaslik(kolon, s) => {
            if let Some(m) = k.mail_kolonlari.iter_mut().find(|m| m.kolon == kolon) {
                m.baslik = s;
            }
        }
        M::KolonTasi(kolon, yukari) => {
            if let Some(i) = k.mail_kolonlari.iter().position(|m| m.kolon == kolon) {
                let j = if yukari { i.checked_sub(1) } else { (i + 1 < k.mail_kolonlari.len()).then_some(i + 1) };
                if let Some(j) = j {
                    k.mail_kolonlari.swap(i, j);
                }
            }
        }
        M::Onizleme(s) => {
            let rakam: String = s.chars().filter(char::is_ascii_digit).take(4).collect();
            k.onizleme_sayisi = rakam.parse().unwrap_or(0).min(crate::sablon::ONIZLEME_AZAMI);
        }
        _ => {}
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn yeni_mail_adim_adim() {
        use crate::yapilandirma::{Veritabani, Yapilandirma};
        let yap = Yapilandirma {
            veritabani: Veritabani { sunucu: "127.0.0.1".into(), port: 5432, veritabani: "db".into(), kullanici: "k".into(), sifre: String::new() },
            ..Yapilandirma::default()
        };
        let mut u = Uygulama::yeni(yap, None);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Yeni));
        assert_eq!(u.kural.yeni, Some((YeniAdim::Kaynak, YeniAdim::Kaynak)));
        // Tablo seçilmeden ilerlenmez.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniIleri));
        assert_eq!(u.kural.yeni.unwrap().0, YeniAdim::Kaynak);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Tablo(super::super::TabloSecenegi { sema: "public".into(), ad: "ruhsat".into() })));
        // Kolonlar okunmadan da ilerlenmez.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniIleri));
        assert_eq!(u.kural.yeni.unwrap().0, YeniAdim::Kaynak);
        let k = u.yap.kurallar[0].clone();
        let imza = u.kaynak_imzasi(&k);
        let kolonlar = vec![Kolon::deneme("objectid", "int4", 23), Kolon::deneme("bitis", "date", 1082)];
        let _ = u.guncelle(Mesaj::KaynakGeldi(imza, k.id.clone(), Ok((kolonlar, Some("objectid".into())))));
        assert_eq!(u.yap.kurallar[0].anahtar_kolon, "objectid", "anlık varsayılan açık: birincil anahtar önerilir");
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniIleri));
        assert_eq!(u.kural.yeni.unwrap().0, YeniAdim::Kosullar);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniIleri));
        assert_eq!(u.kural.yeni.unwrap().0, YeniAdim::Gonderim);
        // Alıcı olmadan ilerlenmez.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniIleri));
        assert_eq!(u.kural.yeni.unwrap().0, YeniAdim::Gonderim);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Kime("a@b.gov.tr".into())));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniIleri));
        assert!(u.yap.kurallar[0].konu.contains("{{kayit_sayisi}}") && u.yap.kurallar[0].govde.contains("{{tablo}}"), "İçerik adımında konu ve mesaj önerilir");
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniIleri));
        assert_eq!(u.kural.yeni.unwrap(), (YeniAdim::Dene, YeniAdim::Dene));
        // Göstergeyle geri gidilir, ileri adımlar açık kalır.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniGit(YeniAdim::Kaynak)));
        assert_eq!(u.kural.yeni.unwrap(), (YeniAdim::Kaynak, YeniAdim::Dene));
        // Üstteki Kaydet de son adımın denetiminden geçer: eksik mail aktif kaydedilmez.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Kime(String::new())));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Aktif(true)));
        let _ = u.guncelle(Mesaj::Kaydet);
        assert!(u.kural.yeni.is_some() && u.degisti(), "eksik aktif mail kaydedilmemeli");
        assert!(u.bildirim.as_ref().is_some_and(|b| b.metin.contains("Aktif etmeden önce")));
        // Vazgeç: onaydan sonra yeni mail silinir.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniVazgec));
        assert!(u.onay.is_some());
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::YeniVazgecOnaylandi));
        assert!(u.yap.kurallar.is_empty() && u.kural.yeni.is_none() && u.onay.is_none());
        assert!(!u.degisti());
    }

    #[test]
    fn anahtar_kolon_yalnizca_anlikta_onerilir() {
        // Anlık kapalı bir mail açılınca ayar değişmemeli (yersiz "kaydedilmemiş" uyarısı).
        let mut yap = crate::yapilandirma::Yapilandirma::default();
        yap.veritabani.sunucu = "127.0.0.1".into();
        yap.veritabani.veritabani = "db".into();
        yap.veritabani.kullanici = "k".into();
        yap.kurallar.push(Kural { ad: "A".into(), tablo: "t".into(), anlik_gonder: false, ..Kural::default() });
        let mut u = Uygulama::yeni(yap, None);
        u.kural.sec(&u.yap, 0);
        let k = u.yap.kurallar[0].clone();
        let imza = u.kaynak_imzasi(&k);
        let _ = u.guncelle(Mesaj::KaynakGeldi(imza, k.id.clone(), Ok((vec![Kolon::deneme("id", "int4", 23)], Some("id".into())))));
        assert!(!u.degisti(), "mail açılınca ayar değişmemeli");
        // Anlık açılınca anahtar önerilir.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Zaman(GonderimZamani::YeniKayit)));
        assert_eq!(u.yap.kurallar[0].anahtar_kolon, "id");
    }

    #[test]
    fn kural_duzenleme() {
        let mut k = Kural::default();
        kurali_duzenle(&mut k, KuralMesaji::KosulEkle);
        kurali_duzenle(&mut k, KuralMesaji::KosulKolon(0, "durum".into()));
        kurali_duzenle(&mut k, KuralMesaji::KosulDeger(0, "ONAY".into()));
        assert_eq!(k.kosullar[0], Kosul { kolon: "durum".into(), islem: Islem::Esit, deger: "ONAY".into(), birim: None });
        kurali_duzenle(&mut k, KuralMesaji::KosulIslem(0, Islem::KalanSure));
        assert_eq!((k.kosullar[0].deger.as_str(), k.kosullar[0].birim), ("30", Some(SureBirimi::Gun)), "geçersiz değer 30 güne çevrilir");
        kurali_duzenle(&mut k, KuralMesaji::KosulDeger(0, "1".into()));
        kurali_duzenle(&mut k, KuralMesaji::KosulBirim(0, SureBirimi::Ay));
        assert_eq!(k.kosullar[0].aciklama(), "durum bugünden itibaren 1 ay içinde");
        kurali_duzenle(&mut k, KuralMesaji::KosulIslem(0, Islem::Esit));
        assert_eq!(k.kosullar[0].birim, None);
        kurali_duzenle(&mut k, KuralMesaji::KosulSil(0));
        assert!(k.kosullar.is_empty());

        for c in ["a", "b", "c"] {
            kurali_duzenle(&mut k, KuralMesaji::KolonSec(c.into(), true));
        }
        kurali_duzenle(&mut k, KuralMesaji::KolonSec("a".into(), true));
        kurali_duzenle(&mut k, KuralMesaji::KolonTasi("c".into(), true));
        kurali_duzenle(&mut k, KuralMesaji::KolonTasi("a".into(), true));
        kurali_duzenle(&mut k, KuralMesaji::KolonBaslik("b".into(), "Bé".into()));
        kurali_duzenle(&mut k, KuralMesaji::KolonSec("c".into(), false));
        assert_eq!(k.mail_kolonlari, vec![MailKolonu { kolon: "a".into(), baslik: String::new() }, MailKolonu { kolon: "b".into(), baslik: "Bé".into() }]);

        kurali_duzenle(&mut k, KuralMesaji::Gun(6));
        kurali_duzenle(&mut k, KuralMesaji::Gun(1));
        assert_eq!(k.rapor_gunleri, vec![2, 3, 4, 5, 6]);
        kurali_duzenle(&mut k, KuralMesaji::Saat("08:30x9".into()));
        assert_eq!(k.rapor_saati, "08:30");

        k.anahtar_kolon = "id".into();
        kurali_duzenle(&mut k, KuralMesaji::Tablo(crate::arayuz::TabloSecenegi { sema: "public".into(), ad: "t2".into() }));
        assert!(k.anahtar_kolon.is_empty(), "tablo değişince anahtar temizlenmeli");
    }

    #[test]
    fn eksikler() {
        let mut k = Kural { konu: "x".into(), sabit_alicilar: "a@b.c".into(), tablo: "t".into(), ..Kural::default() };
        assert!(sorunlar(&k).iter().any(|s| s.contains("ayırt eden kolon")), "anlık varsayılan açık, anahtar gerekir");
        k.anahtar_kolon = "id".into();
        assert!(sorunlar(&k).is_empty());
        k.zamanli_gonder = true;
        k.sabit_alicilar = "bozuk adres".into();
        assert!(sorunlar(&k).iter().any(|s| s.contains("Geçersiz")));
        k.rapor_saati = "25:00".into();
        assert!(sorunlar(&k).iter().any(|s| s.contains("saati")));
        k.rapor_gunleri.clear();
        assert!(sorunlar(&k).iter().any(|s| s.contains("gün seçilmedi")));
        k.zamanli_gonder = false;
        assert!(!sorunlar(&k).iter().any(|s| s.contains("saati") || s.contains("gün")), "zamanlama kapalıyken gün/saat aranmaz");
        k.kosullar.push(Kosul { kolon: "bitis".into(), islem: Islem::KalanSure, deger: "0".into(), birim: Some(SureBirimi::Gun) });
        assert!(sorunlar(&k).iter().any(|s| s.contains("kalan süre")));
    }

    #[test]
    fn tarih_cevirme() {
        assert_eq!(tarih_iso("01.01.2025").as_deref(), Some("2025-01-01"));
        assert_eq!(tarih_iso("1.2.2025").as_deref(), Some("2025-02-01"), "gün.ay.yıl: 1 Şubat");
        assert_eq!(tarih_iso("29.02.2024").as_deref(), Some("2024-02-29"));
        assert_eq!(tarih_iso("29.02.2025"), None, "artık yıl değil");
        assert_eq!(tarih_iso("31.04.2025"), None);
        assert_eq!(tarih_iso("2025-03-07").as_deref(), Some("2025-03-07"));
        assert_eq!(tarih_iso("05.06.2025 14:30").as_deref(), Some("2025-06-05 14:30"));
        assert_eq!(tarih_iso("01.01.202"), None);
        assert_eq!(tarih_iso("bugün"), None);
        assert_eq!(tarih_tr("2025-01-31"), "31.01.2025");
        assert_eq!(tarih_tr("2025-06-05 14:30"), "05.06.2025 14:30");
        assert_eq!(tarih_tr("01.01.202"), "01.01.202", "yazılmakta olan değer olduğu gibi kalır");
    }

    #[test]
    fn saat_ve_gonderim_cumlesi() {
        for (s, ek) in [("08:00", "de"), ("09:00", "da"), ("13:00", "te"), ("10:00", "da"), ("20:00", "de"), ("00:00", "da"), ("08:30", "da"), ("12:45", "te"), ("07:40", "ta"), ("16:00", "da")] {
            assert_eq!(saat_eki(s), Some(ek), "{s}");
        }
        assert_eq!(saat_eki("25:00"), None);
        let mut k = Kural { anlik_gonder: false, zamanli_gonder: true, ..Kural::default() };
        assert_eq!(zaman_ifadesi(&k), "hafta içi her gün saat 08:00'de");
        k.rapor_gunleri = vec![4, 1];
        k.rapor_saati = "09:30".into();
        assert_eq!(zaman_ifadesi(&k), "Pazartesi ve Perşembe günleri saat 09:30'da");
        k.rapor_gunleri = vec![3];
        assert_eq!(zaman_ifadesi(&k), "her Çarşamba günü saat 09:30'da");
        let c = gonderim_cumlesi(&k, Some(1250));
        assert!(c.contains("sonra her Çarşamba günü saat 09:30'da gider") && c.contains("(şu an 1.250)") && c.contains("kayıt yoksa mail gitmez"), "{c}");
        k.anlik_gonder = true;
        k.zamanli_gonder = false;
        let c = gonderim_cumlesi(&k, None);
        assert!(c.contains("koşula yeni kayıt girdikçe gider") && !c.contains("kayıt yoksa"), "anlıkta 'kayıt yoksa' anlamsız: {c}");
    }

    #[test]
    fn kosul_turleri_ve_ozet() {
        let tarih = Kosul { kolon: "bitis".into(), islem: Islem::Buyuk, deger: "2025-01-01".into(), birim: None };
        assert_eq!(kosul_ifadesi(KolonTuru::Tarih, &tarih), "01.01.2025 tarihinden sonra");
        assert_eq!(kosul_sorunu(KolonTuru::Tarih, &tarih), None);
        let bozuk = Kosul { deger: "31.02.2025".into(), ..tarih.clone() };
        assert!(kosul_sorunu(KolonTuru::Tarih, &bozuk).is_some());
        let sayi = Kosul { kolon: "alan".into(), islem: Islem::BuyukEsit, deger: "1.500,5".into(), birim: None };
        assert!(kosul_sorunu(KolonTuru::Sayi, &sayi).is_some(), "binlik ayraçlı sayı reddedilir");
        let metin = Kosul { kolon: "il".into(), islem: Islem::Icerir, deger: "Ank".into(), birim: None };
        assert_eq!(kosul_ifadesi(KolonTuru::Metin, &metin), "içinde \"Ank\" geçen");
        let kalan = Kosul { kolon: "il".into(), islem: Islem::KalanSure, deger: "30".into(), birim: Some(SureBirimi::Gun) };
        assert!(kosul_sorunu(KolonTuru::Metin, &kalan).is_some(), "kalan süre yalnızca tarih kolonunda");
        assert!(KolonTuru::Tarih.islemler().contains(&Islem::KalanSure) && !KolonTuru::Metin.islemler().contains(&Islem::KalanSure));
        assert_eq!(KolonTuru::Tarih.etiket(Islem::Kucuk), "bu tarihten önce");
    }

    #[test]
    fn kosul_akisi_ve_kendiliginden_sayim() {
        use crate::yapilandirma::{Veritabani, Yapilandirma};
        let yap = Yapilandirma {
            veritabani: Veritabani { sunucu: "127.0.0.1".into(), port: 5432, veritabani: "db".into(), kullanici: "k".into(), sifre: String::new() },
            ..Yapilandirma::default()
        };
        let mut u = Uygulama::yeni(yap, None);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Yeni));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Tablo(super::super::TabloSecenegi { sema: "public".into(), ad: "ruhsat".into() })));
        let k = u.yap.kurallar[0].clone();
        let kolonlar = vec![Kolon::deneme("id", "int4", 23), Kolon::deneme("bitis", "date", 1082), Kolon::deneme("il", "varchar", 1043)];
        let _ = u.guncelle(Mesaj::KaynakGeldi(u.kaynak_imzasi(&k), k.id.clone(), Ok((kolonlar, Some("id".into())))));
        assert!(matches!(u.kural.sayi, Some(Yukleme::Yukleniyor)), "kolonlar gelince sayım kendiliğinden başlar");
        // Tarih kolonu seçilince işlem tarihe uygun olanla değişir; tarih GG.AA.YYYY yazılıp ISO saklanır.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulEkle));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulKolon(0, "bitis".into())));
        assert_eq!(u.yap.kurallar[0].kosullar[0].islem, Islem::Buyuk);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulTarih(0, "15.03.2025".into())));
        assert_eq!(u.yap.kurallar[0].kosullar[0].deger, "2025-03-15");
        assert!(matches!(u.kural.sayi, Some(Yukleme::Yukleniyor)));
        // Hatalı tarih: sayılmaz, İleri kapalı, kayıtta eksik görünür.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulTarih(0, "31.02.2025".into())));
        assert!(u.kural.sayi.is_none());
        assert!(u.yeni_adim_engeli(&u.yap.kurallar[0], YeniAdim::Kosullar).is_some());
        assert!(u.tum_sorunlar(&u.yap.kurallar[0]).iter().any(|s| s.contains("GG.AA.YYYY")));
        // Eski bir sayım isteğinin geç gelen sonucu yok sayılır.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulTarih(0, "01.03.2025".into())));
        let eski = u.kural.sayim_nesli - 1;
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::SayiGeldi(eski, Ok(crate::vt::Sayim { eslesen: 5, kaynak: None, kosullar: vec![] }))));
        assert!(matches!(u.kural.sayi, Some(Yukleme::Yukleniyor)));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::SayiGeldi(u.kural.sayim_nesli, Ok(crate::vt::Sayim { eslesen: 7, kaynak: None, kosullar: vec![] }))));
        assert!(matches!(&u.kural.sayi, Some(Yukleme::Hazir(s)) if s.eslesen == 7));
        // Konu değişince sayı silinmez.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Konu("x".into())));
        assert!(matches!(u.kural.sayi, Some(Yukleme::Hazir(_))));
        // Gönderim: tek soru; "Yeni kayıt gelince" birincil anahtarı kullanır.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Zaman(GonderimZamani::GunSaat)));
        assert!(!u.yap.kurallar[0].anlik_gonder && u.yap.kurallar[0].zamanli_gonder);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Zaman(GonderimZamani::Ikisi)));
        assert!(u.yap.kurallar[0].anlik_gonder && u.yap.kurallar[0].zamanli_gonder && u.yap.kurallar[0].anahtar_kolon == "id");
    }

    #[test]
    fn genis_tablo_uyarilir() {
        use crate::yapilandirma::MailKolonu;
        let mut kolonlar: Vec<Kolon> = (0..30).map(|i| Kolon::deneme(&format!("k{i}"), "varchar", 1043)).collect();
        let mut k = Kural::default();
        assert_eq!(genis_tablo_uyarisi(&k, &kolonlar), None);
        // Maile girmeyen kolon (geometri) sayılmaz.
        let mut geom = Kolon::deneme("geom", "geometry", 99_999);
        geom.varsayilan = false;
        kolonlar.push(geom);
        assert_eq!(genis_tablo_uyarisi(&k, &kolonlar), None);
        kolonlar.push(Kolon::deneme("k31", "varchar", 1043));
        assert!(genis_tablo_uyarisi(&k, &kolonlar).is_some_and(|u| u.contains("31 kolon var")));
        // Kolon seçilince uyarı kalkar.
        k.mail_kolonlari = vec![MailKolonu { kolon: "k1".into(), baslik: String::new() }];
        assert_eq!(genis_tablo_uyarisi(&k, &kolonlar), None);
    }

    fn deneme_uygulamasi(kurallar: Vec<Kural>) -> Uygulama {
        use crate::yapilandirma::{Veritabani, Yapilandirma};
        let yap = Yapilandirma {
            veritabani: Veritabani { sunucu: "127.0.0.1".into(), port: 5432, veritabani: "db".into(), kullanici: "k".into(), sifre: String::new() },
            kurallar,
            ..Yapilandirma::default()
        };
        Uygulama::yeni(yap, None)
    }

    fn deneme_kolonlari() -> Vec<Kolon> {
        vec![Kolon::deneme("id", "int4", 23), Kolon::deneme("bitis", "date", 1082), Kolon::deneme("onay", "timestamp", 1114), Kolon::deneme("il", "varchar", 1043), Kolon::deneme("alan", "numeric", 1700)]
    }

    fn kolonlari_ver(u: &mut Uygulama, i: usize, pk: Option<&str>) {
        let k = u.yap.kurallar[i].clone();
        let _ = u.guncelle(Mesaj::KaynakGeldi(u.kaynak_imzasi(&k), k.id.clone(), Ok((deneme_kolonlari(), pk.map(str::to_string)))));
    }

    /// Eski ayardaki tarih değerleri: mail açılınca hiçbir şey değişmez (imza
    /// değişirse mail gider); PostgreSQL'in yıl-ay-gün olarak okuduğu değerler
    /// hata sayılmaz ve kutudaki hali düzenlenmeden geri yazılırsa aynı kalır.
    #[test]
    fn eski_tarih_degerleri_degismez() {
        let degerler = ["2025-01-01 00:00:00", "2025-01-01 14:30", "2025-01-01", "2025-1-1", "01.01.2025"];
        let kurallar: Vec<Kural> = degerler
            .iter()
            .enumerate()
            .map(|(i, v)| Kural {
                id: format!("m{i}"),
                ad: format!("M{i}"),
                aktif: true,
                tablo: "t".into(),
                anahtar_kolon: "id".into(),
                konu: "x".into(),
                sabit_alicilar: "a@b.c".into(),
                kosullar: vec![Kosul { kolon: "onay".into(), islem: Islem::KucukEsit, deger: v.to_string(), birim: None }],
                ..Kural::default()
            })
            .collect();
        let imzalar: Vec<String> = kurallar.iter().map(Kural::tanim_imzasi).collect();
        let mut u = deneme_uygulamasi(kurallar);
        for i in 0..degerler.len() {
            let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Sec(i)));
            kolonlari_ver(&mut u, i, Some("id"));
            assert!(!u.degisti(), "{}: mail açılınca ayar değişmemeli", degerler[i]);
            assert_eq!(u.yap.kurallar[i].tanim_imzasi(), imzalar[i]);
        }
        let k = |v: &str| Kosul { kolon: "onay".into(), islem: Islem::KucukEsit, deger: v.into(), birim: None };
        for v in ["2025-01-01 00:00:00", "2025-01-01 14:30", "2025-01-01"] {
            assert_eq!(kosul_sorunu(KolonTuru::Tarih, &k(v)), None, "{v}");
            assert_eq!(tarih_iso(&tarih_tr(v)).as_deref(), Some(v), "{v}: kutudaki hali geri yazılınca aynı kalmalı");
        }
        assert_eq!(kosul_sorunu(KolonTuru::Tarih, &k("2025-1-1")), None, "yıl-ay-gün sırası veritabanında tek anlamlı");
        assert_eq!(tarih_tr("2025-1-1"), "01.01.2025");
        // Noktalı kayıtlı değer veritabanı ayarına göre gün/ay karışabilir: yeniden yazılması istenir.
        assert!(kosul_sorunu(KolonTuru::Tarih, &k("01.01.2025")).is_some_and(|s| s.contains("yeniden yazın")));
        assert!(kosul_sorunu(KolonTuru::Sayi, &Kosul { kolon: "alan".into(), islem: Islem::Buyuk, deger: "inf".into(), birim: None }).is_some());
        assert!(kosul_sorunu(KolonTuru::Sayi, &Kosul { kolon: "alan".into(), islem: Islem::Buyuk, deger: "NaN".into(), birim: None }).is_some());
        assert_eq!(kosul_sorunu(KolonTuru::Sayi, &Kosul { kolon: "alan".into(), islem: Islem::Buyuk, deger: "-12.5".into(), birim: None }), None);
    }

    /// Sayım: sorgu düzenlenince eski sayı ekranda kalmaz ve süren sayımın sonucu
    /// yazılmaz; koşul hatalıya dönünce bekleyen yeniden sayım yapılmaz.
    #[test]
    fn sayim_sorgu_degisince_ve_hatali_kosulda() {
        let mut u = deneme_uygulamasi(vec![Kural { id: "s".into(), ad: "S".into(), kaynak: KaynakTuru::Sorgu, sorgu: "SELECT 1 AS id".into(), anlik_gonder: false, ..Kural::default() }]);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Sec(0)));
        kolonlari_ver(&mut u, 0, None);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Say));
        let suren = u.kural.sayim_nesli;
        assert!(u.kural.sayim_suruyor);
        let yapistir = |m: &str| Mesaj::Kural(KuralMesaji::Sorgu(text_editor::Action::Edit(text_editor::Edit::Paste(std::sync::Arc::new(m.to_string())))));
        let _ = u.guncelle(yapistir(" WHERE false"));
        assert!(u.kural.sayi.is_none(), "sorgu değişince eski sayı gösterilmemeli");
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::SayiGeldi(suren, Ok(crate::vt::Sayim { eslesen: 9, kaynak: None, kosullar: vec![] }))));
        assert!(u.kural.sayi.is_none() && !u.kural.sayim_suruyor, "eski sorgunun sonucu yazılmamalı");

        let mut u = deneme_uygulamasi(vec![Kural { id: "t".into(), ad: "T".into(), tablo: "t".into(), anlik_gonder: false, ..Kural::default() }]);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Sec(0)));
        kolonlari_ver(&mut u, 0, Some("id"));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulEkle));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulKolon(0, "bitis".into())));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulTarih(0, "01.03.2025".into())));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::SayimZamani(u.kural.sayim_nesli)));
        let suren = u.kural.sayim_nesli;
        assert!(u.kural.sayim_suruyor);
        // Sayım sürerken koşul değişir (yeniden sayım bekler), sonra hatalı olur.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulTarih(0, "02.03.2025".into())));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::SayimZamani(u.kural.sayim_nesli)));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulTarih(0, "31.02.2025".into())));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::SayiGeldi(suren, Ok(crate::vt::Sayim { eslesen: 3, kaynak: None, kosullar: vec![] }))));
        assert!(!u.kural.sayim_suruyor && u.kural.sayi.is_none(), "hatalı koşulla veritabanına sorgu gönderilmemeli");
    }

    /// Kayıtlı bir aktif mail hatalı hale getirilip üstteki Kaydet'e basılırsa
    /// kaydedilmez; eski ayardan gelen (kayıtlı halinde de olan) eksik engellemez.
    #[test]
    fn hatali_aktif_mail_kaydedilmez() {
        let saglam = Kural { id: "a".into(), ad: "Ruhsat".into(), aktif: true, tablo: "t".into(), anahtar_kolon: "id".into(), konu: "x".into(), sabit_alicilar: "a@b.c".into(), ..Kural::default() };
        let eski = Kural { id: "e".into(), ad: "Eski".into(), kosullar: vec![Kosul { kolon: "bitis".into(), islem: Islem::Kucuk, deger: "01.01.2025".into(), birim: None }], ..saglam.clone() };
        let mut u = deneme_uygulamasi(vec![saglam, eski]);
        for i in 0..2 {
            let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Sec(i)));
            kolonlari_ver(&mut u, i, Some("id"));
        }
        assert!(!u.tum_sorunlar(&u.yap.kurallar[1]).is_empty(), "eski tarih biçimi eksik olarak görünür");
        assert_eq!(u.kayit_engeli(), None, "kayıtlı halinde de olan eksik kaydetmeyi engellemez");
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Sec(0)));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulEkle));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulKolon(0, "bitis".into())));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulTarih(0, "31.02.2025".into())));
        let _ = u.guncelle(Mesaj::Kaydet);
        assert!(u.degisti(), "hatalı koşullu aktif mail kaydedilmemeli");
        assert!(u.bildirim.as_ref().is_some_and(|b| b.metin.contains("Ruhsat")));
        // Pasif mail eksikleriyle kaydedilebilir.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Aktif(false)));
        assert_eq!(u.kayit_engeli(), None);
    }

    /// Kaynakta olmayan kolonlar eksik olarak görünür; önbellekteki bir tabloya
    /// geçilince birincil anahtar yeniden önerilir; tarih kutusu yazılanı korur.
    #[test]
    fn kolon_denetimi_anahtar_onerisi_ve_tarih_kutusu() {
        let k = Kural { id: "a".into(), ad: "A".into(), aktif: true, tablo: "t".into(), anahtar_kolon: "id".into(), konu: "x".into(), sabit_alicilar: "a@b.c".into(), ..Kural::default() };
        let mut u = deneme_uygulamasi(vec![k]);
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Sec(0)));
        kolonlari_ver(&mut u, 0, Some("id"));
        assert!(u.tum_sorunlar(&u.yap.kurallar[0]).is_empty());
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Anahtar("yok".into())));
        assert!(u.tum_sorunlar(&u.yap.kurallar[0]).iter().any(|s| s.contains("ayırt eden kolon") && s.contains("yok")));
        // Başka tabloya gidip önbellekteki ilk tabloya dönülünce anahtar yine önerilir.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Tablo(crate::arayuz::TabloSecenegi { sema: "public".into(), ad: "t2".into() })));
        assert!(u.yap.kurallar[0].anahtar_kolon.is_empty());
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Tablo(crate::arayuz::TabloSecenegi { sema: "public".into(), ad: "t".into() })));
        assert_eq!(u.yap.kurallar[0].anahtar_kolon, "id");
        // Tarih kutusu: yazılan metin korunur (boşluk ve saat yazılabilsin), saklanan değer ISO'dur.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulEkle));
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulKolon(0, "onay".into())));
        for (yazilan, saklanan) in [("1.01.2025", "2025-01-01"), ("01.01.2025 ", "2025-01-01"), ("01.01.2025 1", "01.01.2025 1"), ("01.01.2025 14:30", "2025-01-01 14:30")] {
            let _ = u.guncelle(Mesaj::Kural(KuralMesaji::KosulTarih(0, yazilan.into())));
            assert_eq!(u.yap.kurallar[0].kosullar[0].deger, saklanan);
            assert_eq!(u.tarih_kutusu(0, &u.yap.kurallar[0].kosullar[0]), yazilan, "kutu yazılanı göstermeli");
        }
        // Başka maile gidip dönünce kutu saklanan değerden gösterilir.
        let _ = u.guncelle(Mesaj::Kural(KuralMesaji::Sec(0)));
        assert_eq!(u.tarih_kutusu(0, &u.yap.kurallar[0].kosullar[0]), "01.01.2025 14:30");
    }
}
