//! Mail içeriği: sabit kurumsal çerçeve + kuralın konu, gövde ve kolonları.
//!
//! - Liste maili: seçilen kolonlarla bir tablo. Konu ve gövdede
//!   `{{kayit_sayisi}}` ve `{{tarih}}` kullanılabilir. Gövdedeki ilk
//!   `{{tablo}}` tablonun yerini belirler; yoksa tablo mesajın altına gelir. Gövdede önizleme
//!   (en fazla `onizleme_sayisi` kayıt), kayıtların tamamı her zaman Excel ve PDF ekinde.
//! - Tek kayıtlık mail (`olustur_kayit`): yalnızca SMTP test maili için.
//!
//! HTML'e giren her şey (kullanıcı metni ve kolon değerleri) kaçışlanır;
//! veritabanındaki bir değer maile kod sokamaz.

use std::collections::HashMap;

use crate::{
    ek::{Sutun, binlik},
    vt::Bicim,
    mail::Logo,
    yapilandirma::{Kural, Kurum},
};

pub const LOGO_CID: &str = "kurum-logo";
/// Liste maillerinde gövdede gösterilebilecek en fazla kayıt (önizleme).
pub const ONIZLEME_AZAMI: u32 = 200;
/// PDF ekine en fazla bu kadar kayıt yazılır (~150 sayfa); tamamı Excel'dedir.
pub const PDF_AZAMI_SATIR: usize = 5000;

/// Metindeki `{{ kolon }}` adları (sırayla, tekrarlar dahil).
pub fn yer_tutucular(metin: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut kalan = metin;
    while let Some(b) = kalan.find("{{") {
        let sonra = &kalan[b + 2..];
        let Some(s) = sonra.find("}}") else { break };
        let ad = sonra[..s].trim();
        if !ad.is_empty() {
            v.push(ad.to_string());
        }
        kalan = &sonra[s + 2..];
    }
    v
}

pub type Degerler = HashMap<String, Option<String>>;

/// Gövdede tablonun yerini belirleyen yer tutucunun adı.
pub const TABLO: &str = "tablo";

/// Metni ilk `{{tablo}}` yer tutucusunun önü ve arkası olarak böler.
/// Yer tutucu yoksa None (tablo mesajın altına gelir).
pub fn tablo_yerinden_bol(metin: &str) -> Option<(&str, &str)> {
    let mut bas = 0;
    while let Some(b) = metin[bas..].find("{{") {
        let b = bas + b;
        let sonra = &metin[b + 2..];
        let s = sonra.find("}}")?;
        if sonra[..s].trim() == TABLO {
            return Some((&metin[..b], &sonra[s + 2..]));
        }
        bas = b + 2;
    }
    None
}

// Resmi yazışmaya uygun sade renkler: tek vurgu rengi koyu lacivert, gerisi
// siyah, beyaz ve nötr gri.
const LACIVERT: &str = "#0b2545";
const ZEMIN: &str = "#f4f4f4";
const ZEBRA: &str = "#f6f6f6";
const CIZGI: &str = "#d4d4d4";
const YAZI: &str = "#1a1a1a";
const SIYAH: &str = "#000000";
/// Outlook (Word motoru) yazı tipini tablodan hücreye aktarmaz ve tırnaksız
/// çok kelimeli adları tanımaz; bu yüzden her metin öğesine ayrıca verilir.
const YAZI_TIPI: &str = "font-family:Arial,Helvetica,sans-serif;";

/// Yer tutucuları doldurur. `kacis` her parçaya (sabit metin ve değer) uygulanır.
fn doldur(metin: &str, d: &Degerler, kacis: fn(&str) -> String) -> String {
    let mut cikti = String::new();
    let mut kalan = metin;
    while let Some(b) = kalan.find("{{") {
        let sonra = &kalan[b + 2..];
        let Some(s) = sonra.find("}}") else { break };
        cikti.push_str(&kacis(&kalan[..b]));
        let ad = sonra[..s].trim();
        let deger = d.get(ad).cloned().flatten().unwrap_or_default();
        cikti.push_str(&kacis(&deger));
        kalan = &sonra[s + 2..];
    }
    cikti.push_str(&kacis(kalan));
    cikti
}

fn ham(s: &str) -> String {
    s.to_string()
}

pub fn html_kacis(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(ch),
        }
    }
    o
}

pub fn doldur_metin(metin: &str, d: &Degerler) -> String {
    doldur(metin, d, ham)
}

/// Gövde: boş satırla ayrılan bloklar paragraf, tek satır sonları <br>.
fn govde_html(metin: &str, d: &Degerler) -> String {
    let duz = metin.replace("\r\n", "\n");
    duz.split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| format!("<p style=\"margin:0 0 14px 0;{YAZI_TIPI}font-size:14px;line-height:21px;color:{YAZI};\">{}</p>", doldur(p, d, html_kacis).replace('\n', "<br>")))
        .collect()
}

fn alt_bilgi_satirlari(kurum: &Kurum) -> (String, String) {
    let uygulama = if kurum.uygulama_adi.trim().is_empty() { "MailSender" } else { kurum.uygulama_adi.trim() };
    let ilk = format!("Bu e-posta {uygulama} tarafından gönderilmektedir. Lütfen yanıtlamayınız.");
    let ikinci = [kurum.bakanlik_adi.trim(), kurum.mudurluk_adi.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" - ");
    (ilk, ikinci)
}

pub struct Icerik {
    pub konu: String,
    pub html: String,
    pub metin: String,
    /// Liste uzunsa kayıtların tamamı (Excel, PDF).
    pub ekler: Vec<Ek>,
}

pub struct Ek {
    pub ad: String,
    pub tur: &'static str,
    pub veri: Vec<u8>,
}

/// Kurumsal çerçeve: logo + kurum başlığı, içerik, sabit alt bilgi.
fn cerceve(kurum: &Kurum, konu: &str, logo_var: bool, genislik: u32, icerik: &str) -> String {
    let (alt1, alt2) = alt_bilgi_satirlari(kurum);
    let mut h = String::new();
    h.push_str(
        "<!DOCTYPE html><html lang=\"tr\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">",
    );
    h.push_str(&format!("<title>{}</title></head>", html_kacis(konu)));
    h.push_str(&format!(
        "<body style=\"margin:0;padding:0;background-color:{ZEMIN};{YAZI_TIPI}color:{YAZI};\">\
         <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"background-color:{ZEMIN};\"><tr>\
         <td align=\"center\" style=\"padding:24px 12px;\">\
         <table role=\"presentation\" width=\"{genislik}\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"width:100%;max-width:{genislik}px;background-color:#ffffff;border:1px solid {CIZGI};\">"
    ));
    h.push_str(&format!("<tr><td align=\"center\" style=\"{YAZI_TIPI}color:{SIYAH};padding:24px 24px 16px 24px;\">"));
    if logo_var {
        h.push_str(&format!(
            "<img src=\"cid:{LOGO_CID}\" height=\"96\" alt=\"{}\" style=\"display:block;border:0;margin:0 auto 14px auto;max-height:96px;\">",
            html_kacis(&kurum.bakanlik_adi)
        ));
    }
    if !kurum.bakanlik_adi.trim().is_empty() {
        h.push_str(&format!(
            "<div style=\"{YAZI_TIPI}font-size:16px;font-weight:bold;color:{SIYAH};\">{}</div>",
            html_kacis(kurum.bakanlik_adi.trim())
        ));
    }
    if !kurum.mudurluk_adi.trim().is_empty() {
        h.push_str(&format!("<div style=\"{YAZI_TIPI}font-size:14px;margin-top:4px;color:{SIYAH};\">{}</div>", html_kacis(kurum.mudurluk_adi.trim())));
    }
    if !kurum.kurum_adi.trim().is_empty() {
        h.push_str(&format!(
            "<div style=\"{YAZI_TIPI}font-size:13px;margin-top:4px;color:{SIYAH};\">{}</div>",
            html_kacis(kurum.kurum_adi.trim())
        ));
    }
    if !kurum.uygulama_adi.trim().is_empty() {
        h.push_str(&format!(
            "<div style=\"{YAZI_TIPI}font-size:13px;font-weight:bold;color:{SIYAH};margin-top:10px;\">{}</div>",
            html_kacis(kurum.uygulama_adi.trim())
        ));
    }
    h.push_str("</td></tr>");
    h.push_str(&format!("<tr><td style=\"border-top:1px solid {CIZGI};padding:20px 32px 8px 32px;{YAZI_TIPI}font-size:14px;line-height:21px;color:{YAZI};\">"));
    h.push_str(icerik);
    h.push_str("</td></tr>");
    h.push_str(&format!(
        "<tr><td align=\"center\" style=\"background-color:{LACIVERT};padding:14px 32px;{YAZI_TIPI}font-size:12px;line-height:18px;color:#ffffff;\">{}{}</td></tr>",
        html_kacis(&alt1),
        if alt2.is_empty() { String::new() } else { format!("<br>{}", html_kacis(&alt2)) }
    ));
    h.push_str("</table></td></tr></table></body></html>");
    h
}

fn metin_basi(kurum: &Kurum) -> String {
    let mut m = String::new();
    for s in [&kurum.bakanlik_adi, &kurum.mudurluk_adi, &kurum.kurum_adi, &kurum.uygulama_adi] {
        if !s.trim().is_empty() {
            m.push_str(s.trim());
            m.push('\n');
        }
    }
    if !m.is_empty() {
        m.push('\n');
    }
    m
}

fn metin_sonu(kurum: &Kurum) -> String {
    let (alt1, alt2) = alt_bilgi_satirlari(kurum);
    let mut m = format!("\n--\n{alt1}\n");
    if !alt2.is_empty() {
        m.push_str(&format!("{alt2}\n"));
    }
    m
}

fn tek_satir_konu(s: String) -> String {
    s.replace(['\r', '\n'], " ").trim().to_string()
}

/// Tek kayıtlık mail (SMTP test maili).
pub fn olustur_kayit(kurum: &Kurum, kural: &Kural, d: &Degerler, logo_var: bool) -> Icerik {
    let konu = tek_satir_konu(doldur_metin(&kural.konu, d));

    // Düğme: yazı ve link dolu, link (değerler yerleştirildikten sonra) http(s) ile başlıyorsa.
    let buton_yazisi = doldur_metin(&kural.buton_yazisi, d).trim().to_string();
    let buton_linki = doldur_metin(&kural.buton_linki, d).trim().to_string();
    let kucuk = buton_linki.to_ascii_lowercase();
    let buton = (!buton_yazisi.is_empty() && (kucuk.starts_with("https://") || kucuk.starts_with("http://")))
        .then_some((buton_yazisi, buton_linki));

    let kutu: Vec<(&str, String)> = kural
        .mail_kolonlari
        .iter()
        .map(|m| (m.gorunen_baslik(), d.get(&m.kolon).cloned().flatten().unwrap_or_default()))
        .collect();

    let mut ic = govde_html(&kural.govde, d);
    if !kutu.is_empty() {
        ic.push_str(
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
             style=\"background-color:#f4f8f4;border:1px solid #cfe0d0;margin:4px 0 14px 0;\">",
        );
        for (etiket, deger) in &kutu {
            ic.push_str(&format!(
                "<tr><td valign=\"top\" style=\"padding:8px 16px;font-size:13px;color:#555555;width:170px;\">{}</td>\
                 <td valign=\"top\" style=\"padding:8px 16px 8px 0;font-size:15px;font-weight:bold;word-break:break-word;\">{}</td></tr>",
                html_kacis(etiket),
                html_kacis(deger)
            ));
        }
        ic.push_str("</table>");
    }
    if let Some((yazi, link)) = &buton {
        ic.push_str(&format!(
            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" align=\"center\" style=\"margin:20px auto;\"><tr>\
             <td align=\"center\" style=\"background-color:#2e6b34;border-radius:4px;\">\
             <a href=\"{}\" style=\"display:inline-block;padding:11px 28px;font-size:14px;font-weight:bold;color:#ffffff;text-decoration:none;\">{}</a>\
             </td></tr></table>",
            html_kacis(link),
            html_kacis(yazi)
        ));
    }
    let html = cerceve(kurum, &konu, logo_var, 600, &ic);

    let mut m = metin_basi(kurum);
    m.push_str(doldur_metin(&kural.govde, d).replace("\r\n", "\n").trim());
    m.push_str("\n\n");
    for (etiket, deger) in &kutu {
        m.push_str(&format!("{etiket}: {deger}\n"));
    }
    if let Some((yazi, link)) = &buton {
        m.push_str(&format!("\n{yazi}: {link}\n"));
    }
    m.push_str(&metin_sonu(kurum));
    Icerik { konu, html, metin: m, ekler: Vec::new() }
}

/// Bugünün tarihi (GG.AA.YYYY, yerel saat).
pub fn bugun() -> String {
    let fmt = time::macros::format_description!("[day].[month].[year]");
    let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    t.format(&fmt).unwrap_or_default()
}

/// Şu anki yerel zaman: ("GG.AA.YYYY SS:DD", dosya adı için "YYYYAAGG_SSDD").
pub fn simdi_metin() -> (String, String) {
    let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let g = time::macros::format_description!("[day].[month].[year] [hour]:[minute]");
    let d = time::macros::format_description!("[year][month][day]_[hour][minute]");
    (t.format(&g).unwrap_or_default(), t.format(&d).unwrap_or_default())
}

/// Liste mailinde gösterilen önizleme tablosu.
fn tablo_html(sutunlar: &[Sutun], kayitlar: &[&Degerler]) -> String {
    // Sıkı veri tablosu: e-posta istemcileri (Outlook dahil) betik ve dış stil
    // çalıştırmadığı için biçim satır içi verilir. Tablo mesaj alanının tüm
    // genişliğini kaplar. Outlook satır yüksekliğini ve yazı tipini tablodan
    // hücreye aktarmadığı için bunlar her hücrede ayrıca verilir.
    let mut ic = format!(
        "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
         style=\"width:100%;border-collapse:collapse;mso-table-lspace:0pt;mso-table-rspace:0pt;margin:4px 0 0 0;border:1px solid {CIZGI};\">"
    );
    let metin = format!("{YAZI_TIPI}font-size:13px;line-height:17px;mso-line-height-rule:exactly;");
    ic.push_str("<tr>");
    // Sayı ve tarihler bölünmez; uzun metinler yalnızca gerekirse satır kırar.
    let hucre_stili = |s: &Sutun| match s.bicim {
        Bicim::Sayi => ("right", "white-space:nowrap;"),
        Bicim::Tarih | Bicim::TarihSaat => ("left", "white-space:nowrap;"),
        Bicim::Metin => ("left", "overflow-wrap:break-word;word-wrap:break-word;"),
    };
    for s in sutunlar {
        ic.push_str(&format!(
            "<th align=\"{0}\" style=\"{metin}text-align:{0};background-color:{LACIVERT};color:#ffffff;padding:7px 8px;border:1px solid {LACIVERT};font-weight:bold;white-space:nowrap;\">{1}</th>",
            hucre_stili(s).0,
            html_kacis(&s.baslik)
        ));
    }
    ic.push_str("</tr>");
    for (i, d) in kayitlar.iter().enumerate() {
        let zemin = if i % 2 == 1 { ZEBRA } else { "#ffffff" };
        ic.push_str(&format!("<tr style=\"background-color:{zemin};\">"));
        for s in sutunlar {
            let v = d.get(&s.kolon).cloned().flatten().unwrap_or_default();
            let (hiza, ek) = hucre_stili(s);
            // Boş hücre Outlook'ta satırı yükseltir; boşluk karakteri konur.
            let icerik = if v.trim().is_empty() { "&nbsp;".to_string() } else { html_kacis(&v) };
            ic.push_str(&format!(
                "<td align=\"{hiza}\" valign=\"top\" style=\"{metin}text-align:{hiza};color:{YAZI};padding:5px 8px;border:1px solid {CIZGI};{ek}\">{icerik}</td>"
            ));
        }
        ic.push_str("</tr>");
    }
    ic.push_str("</table>");
    ic
}

/// Ek dosyayı bütçeye sığdırır: sığmazsa kayıt sayısını azaltarak yeniden
/// üretir. (veri, içerdiği kayıt sayısı) döner; hiç sığmazsa None.
fn sigdir(hedef: usize, butce: usize, mut uret: impl FnMut(usize) -> anyhow::Result<Vec<u8>>) -> Option<(Vec<u8>, usize)> {
    let mut n = hedef;
    for _ in 0..6 {
        if n == 0 {
            return None;
        }
        match uret(n) {
            Ok(v) if v.len() <= butce => return Some((v, n)),
            Ok(v) => n = ((n as f64) * (butce as f64 / v.len() as f64) * 0.92) as usize,
            Err(e) => {
                tracing::warn!("Ek dosya oluşturulamadı: {e:#}");
                return None;
            }
        }
    }
    None
}

/// Base64 kodlama ve satır sonlarıyla ekin mailde kapladığı yer.
const KODLAMA_PAYI: f64 = 1.37;

/// Liste maili. Kayıt sayısı önizleme sayısını aşarsa gövdede ilk kayıtlar
/// gösterilir; tamamı Excel ve PDF olarak eklenir. Ekler, mailin toplam
/// boyutu `azami_bayt`ı aşmayacak şekilde hazırlanır.
pub fn olustur_liste(
    kurum: &Kurum,
    kural: &Kural,
    sutunlar: &[Sutun],
    kayitlar: &[&Degerler],
    logo: Option<&Logo>,
    azami_bayt: usize,
) -> Icerik {
    let n = kayitlar.len();
    let mut ozel = Degerler::new();
    ozel.insert("kayit_sayisi".into(), Some(binlik(n)));
    ozel.insert("tarih".into(), Some(bugun()));
    let konu = tek_satir_konu(doldur_metin(&kural.konu, &ozel));
    let onizleme = (kural.onizleme_sayisi.clamp(1, ONIZLEME_AZAMI)) as usize;
    let gosterilen = n.min(onizleme);
    let tablo = (n > 0).then(|| tablo_html(sutunlar, &kayitlar[..gosterilen]));

    // Ekler
    let mut ekler = Vec::new();
    let mut not = String::new();
    // Kayıt varsa tamamı her zaman Excel ve PDF olarak eklenir (mail boyutu sınırı içinde).
    if n > 0 {
        let (zaman, damga) = simdi_metin();
        let govde_boyu = tablo.as_ref().map_or(0, String::len) + kural.govde.len() * 2 + 24 * 1024;
        let logo_boyu = logo.map_or(0, |l| l.veri().len());
        let sabit = (govde_boyu as f64 * 1.4 + logo_boyu as f64 * KODLAMA_PAYI) as usize + 32 * 1024;
        let mut butce = (azami_bayt.saturating_sub(sabit) as f64 / KODLAMA_PAYI) as usize;
        let rapor = |m: usize| crate::ek::Rapor {
            kurum,
            baslik: kural.ad.trim(),
            zaman: &zaman,
            sutunlar,
            kayitlar: &kayitlar[..m],
            toplam: n,
        };
        let ad = format!("{}_{damga}", crate::ek::dosya_adi(&kural.ad));
        let excel = sigdir(n, butce, |m| crate::ek::excel(&rapor(m)));
        if let Some((v, _)) = &excel {
            butce -= v.len();
        }
        // PDF ya hedeflenen kayıtların tamamıyla eklenir ya da hiç eklenmez.
        let pdf_hedef = n.min(PDF_AZAMI_SATIR);
        let pdf_logo = logo.and_then(|l| l.pdf_turu().map(|t| (l.veri(), t)));
        let pdf = match crate::ek::pdf(&rapor(pdf_hedef), pdf_logo) {
            Ok(v) if v.len() <= butce => Some(v),
            Ok(_) => None,
            Err(e) => {
                tracing::warn!("PDF oluşturulamadı: {e:#}");
                None
            }
        };

        let tamami_gorunuyor = n <= gosterilen;
        let mb = if azami_bayt >= 1024 * 1024 {
            format!("{} MB", azami_bayt / (1024 * 1024))
        } else {
            format!("{} KB", azami_bayt / 1024)
        };
        // Kayıtların tamamı tabloda ve eklerdeyse not yok; yalnızca eksik bir şey varsa yazılır.
        if !tamami_gorunuyor {
            not.push_str(&format!("Tabloda {} kaydın ilk {} tanesi gösterilmektedir. ", binlik(n), binlik(gosterilen)));
        }
        match (&excel, &pdf) {
            (Some((_, e)), Some(_)) if *e == n && pdf_hedef == n => {
                if !tamami_gorunuyor {
                    not.push_str("Tüm kayıtlar ekteki Excel ve PDF dosyalarındadır.");
                }
            }
            (Some((_, e)), Some(_)) if *e == n => not.push_str(&format!(
                "Tüm kayıtlar ekteki Excel dosyasındadır; PDF dosyası ilk {} kaydı içerir.",
                binlik(pdf_hedef)
            )),
            (Some((_, e)), None) if *e == n => not.push_str(&format!(
                "Tüm kayıtlar ekteki Excel dosyasındadır; PDF dosyası mail boyutu sınırını ({mb}) aştığı için eklenmemiştir."
            )),
            (Some((_, e)), _) => not.push_str(&format!(
                "Mail boyutu sınırı ({mb}) nedeniyle ekteki Excel dosyası ilk {} kaydı içerir.",
                binlik(*e)
            )),
            (None, _) => not.push_str("Ek dosyalar hazırlanamadığı için yalnızca tablodaki kayıtlar gönderilmiştir."),
        }
        if let Some((v, _)) = excel {
            ekler.push(Ek { ad: format!("{ad}.xlsx"), tur: crate::ek::XLSX_TURU, veri: v });
        }
        if let Some(v) = pdf {
            ekler.push(Ek { ad: format!("{ad}.pdf"), tur: crate::ek::PDF_TURU, veri: v });
        }
    }

    let not = not.trim_end().to_string();
    let tablo_blogu = match &tablo {
        None => format!("<p style=\"margin:0 0 14px 0;{YAZI_TIPI}font-size:14px;color:#333333;\">Koşula uyan kayıt bulunmamaktadır.</p>"),
        Some(t) if !not.is_empty() => format!(
            "{t}<p style=\"margin:6px 0 14px 0;{YAZI_TIPI}font-size:11px;line-height:15px;color:#555555;\">{}</p>",
            html_kacis(&not)
        ),
        Some(t) => t.clone(),
    };
    // Tablo, mesajdaki ilk {{tablo}} yerine; yoksa mesajın altına gelir.
    // Diğer {{tablo}} yer tutucuları boş kalır.
    let (once, sonra) = tablo_yerinden_bol(&kural.govde).unwrap_or((&kural.govde, ""));
    let mut ic = govde_html(once, &ozel);
    ic.push_str(&tablo_blogu);
    let sonra_html = govde_html(sonra, &ozel);
    if !sonra_html.is_empty() {
        // Tablo ile ardından gelen metin arasında boşluk (Outlook kenar boşluğunu tabloda yok sayar).
        ic.push_str("<div style=\"height:14px;line-height:14px;font-size:1px;\">&nbsp;</div>");
        ic.push_str(&sonra_html);
    }
    let genislik = if sutunlar.len() > 4 { 960 } else { 700 };
    let html = cerceve(kurum, &konu, logo.is_some(), genislik, &ic);

    let mut m = metin_basi(kurum);
    let govde_metin = doldur_metin(once, &ozel);
    if !govde_metin.trim().is_empty() {
        m.push_str(govde_metin.trim());
        m.push_str("\n\n");
    }
    if n == 0 {
        m.push_str("Koşula uyan kayıt bulunmamaktadır.\n");
    }
    for d in kayitlar.iter().take(gosterilen) {
        let parcalar: Vec<String> = sutunlar
            .iter()
            .map(|s| format!("{}: {}", s.baslik, d.get(&s.kolon).cloned().flatten().unwrap_or_default()))
            .collect();
        m.push_str(&format!("- {}\n", parcalar.join(" | ")));
    }
    if !not.is_empty() {
        m.push_str(&format!("\n{not}\n"));
    }
    let sonra_metin = doldur_metin(sonra, &ozel);
    if !sonra_metin.trim().is_empty() {
        m.push_str(&format!("\n{}\n", sonra_metin.trim()));
    }
    m.push_str(&metin_sonu(kurum));
    Icerik { konu, html, metin: m, ekler }
}

/// Test maili için örnek değerler: her kolon kendi adıyla "[kolon]" olur.
/// Gerçek bir kişinin verisi test adresine gitmesin diye.
pub fn ornek_degerler(kolonlar: &[String]) -> Degerler {
    kolonlar.iter().map(|k| (k.clone(), Some(format!("[{k}]")))).collect()
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::yapilandirma::MailKolonu;

    #[test]
    fn yer_tutucu_ve_kacis() {
        assert_eq!(yer_tutucular("Sayın {{adi}} {{ soyadi }} {{"), vec!["adi", "soyadi"]);
        let mut d = Degerler::new();
        d.insert("adi".into(), Some("<b>Ali</b> & \"x\"".into()));
        d.insert("bos".into(), None);
        let kural = Kural {
            konu: "Merhaba {{adi}}\r\nX".into(),
            govde: "Sayın {{adi}},\n<i>metin</i>\n\nİkinci {{bos}}paragraf".into(),
            mail_kolonlari: vec![MailKolonu { kolon: "adi".into(), baslik: "Ad".into() }],
            buton_yazisi: "Giriş".into(),
            buton_linki: "javascript:alert(1)".into(),
            ..Kural::default()
        };
        let i = olustur_kayit(&Kurum { uygulama_adi: "Uyg".into(), bakanlik_adi: "B".into(), ..Kurum::default() }, &kural, &d, false);
        assert_eq!(i.konu, "Merhaba <b>Ali</b> & \"x\"  X");
        assert!(i.html.contains("&lt;b&gt;Ali&lt;/b&gt; &amp; &quot;x&quot;"));
        assert!(i.html.contains("&lt;i&gt;metin&lt;/i&gt;"));
        assert!(!i.html.contains("<b>Ali"));
        assert!(!i.html.contains("javascript"), "http(s) olmayan link düğme olmamalı");
        // Link bir kolondan gelse de şema, değer yerleştirildikten sonra denetlenir.
        let k2 = Kural { buton_yazisi: "Aç".into(), buton_linki: "{{link}}".into(), ..Kural::default() };
        let mut d2 = Degerler::new();
        d2.insert("link".into(), Some("javascript:alert(1)".into()));
        let i2 = olustur_kayit(&Kurum::default(), &k2, &d2, false);
        assert!(!i2.html.contains("javascript") && !i2.html.contains("href"), "kolondan gelen javascript linki düğme olmamalı");
        assert!(i.html.contains("Bu e-posta Uyg tarafından gönderilmektedir. Lütfen yanıtlamayınız.<br>B"));
        assert!(i.metin.contains("Ad: <b>Ali</b>"));
        assert!(!i.html.contains("cid:"));
    }

    #[test]
    fn liste_onizleme_ve_ekler() {
        use crate::{ek::Sutun, vt::Bicim};
        let kural = Kural { ad: "Tahsis listesi".into(), konu: "{{kayit_sayisi}} kayıt - {{tarih}}".into(), ..Kural::default() };
        let sutunlar = vec![
            Sutun { kolon: "ada".into(), baslik: "Ada".into(), bicim: Bicim::Sayi },
            Sutun { kolon: "not".into(), baslik: "Not".into(), bicim: Bicim::Metin },
            Sutun { kolon: "bitis".into(), baslik: "Bitiş".into(), bicim: Bicim::Tarih },
        ];
        let mut kayitlar = Vec::new();
        for i in 0..1250 {
            let mut d = Degerler::new();
            d.insert("ada".into(), Some(i.to_string()));
            d.insert("not".into(), Some(if i == 0 { "=HYPERLINK(\"x\")".into() } else { "a;b <c> ğüşiöç".into() }));
            d.insert("bitis".into(), Some("05.03.2026".into()));
            kayitlar.push(d);
        }
        let refler: Vec<&Degerler> = kayitlar.iter().collect();
        let i = olustur_liste(&Kurum::default(), &kural, &sutunlar, &refler, None, 20 * 1024 * 1024);
        assert!(i.konu.starts_with("1.250 kayıt - "), "{}", i.konu);
        assert!(i.html.contains("a;b &lt;c&gt;"));
        assert_eq!(i.html.matches("<tr style=\"background-color").count(), 20, "varsayılan önizleme 20 kayıt");
        assert!(i.html.contains("Tabloda 1.250 kaydın ilk 20 tanesi gösterilmektedir. Tüm kayıtlar ekteki Excel ve PDF dosyalarındadır."));
        assert!(!i.html.contains("Toplam"), "toplam kutusu kalkmalı");
        assert_eq!(i.ekler.len(), 2);
        assert!(i.ekler[0].ad.starts_with("Tahsis_listesi_") && i.ekler[0].ad.ends_with(".xlsx"));
        assert!(i.ekler[0].veri.starts_with(b"PK"));
        assert!(i.ekler[1].ad.ends_with(".pdf") && i.ekler[1].veri.starts_with(b"%PDF"));

        // Önizlemeye sığan liste: tablo tam, ekler yine eklenir.
        let kisa = olustur_liste(&Kurum::default(), &kural, &sutunlar, &refler[..5], None, 20 * 1024 * 1024);
        assert_eq!(kisa.ekler.len(), 2, "kayıt varsa Excel ve PDF her zaman eklenir");
        assert_eq!(kisa.html.matches("<tr style=\"background-color").count(), 5);
        assert!(!kisa.html.contains("Tabloda") && !kisa.html.contains("Toplam"), "tamamı görünüyorsa not olmamalı");

        // Kayıt yok: ek yok.
        let bos = olustur_liste(&Kurum::default(), &kural, &sutunlar, &[], None, 20 * 1024 * 1024);
        assert!(bos.ekler.is_empty());

        // Boyut sınırı: Excel kırpılır, PDF eklenmez, mailde yazar.
        let uzun: Vec<Degerler> = (0..4000)
            .map(|i| {
                let mut d = Degerler::new();
                d.insert("ada".into(), Some(i.to_string()));
                d.insert("not".into(), Some(format!("{i} {}", "uzun açıklama metni ".repeat(20))));
                d.insert("bitis".into(), None);
                d
            })
            .collect();
        let refler: Vec<&Degerler> = uzun.iter().collect();
        let boyut = |i: &Icerik| i.html.len() + i.metin.len() + i.ekler.iter().map(|e| (e.veri.len() as f64 * 1.37) as usize).sum::<usize>();
        let sinir = 400 * 1024;
        let i = olustur_liste(&Kurum::default(), &kural, &sutunlar, &refler, None, sinir);
        assert_eq!(i.ekler.len(), 1, "PDF sığmamalı");
        assert!(boyut(&i) < sinir, "{}", boyut(&i));
        assert!(i.html.contains("Tüm kayıtlar ekteki Excel dosyasındadır; PDF dosyası mail boyutu sınırını (400 KB) aştığı için eklenmemiştir."));
        let sinir = 150 * 1024;
        let i = olustur_liste(&Kurum::default(), &kural, &sutunlar, &refler, None, sinir);
        assert_eq!(i.ekler.len(), 1);
        assert!(boyut(&i) < sinir, "{}", boyut(&i));
        assert!(i.html.contains("Mail boyutu sınırı (150 KB) nedeniyle ekteki Excel dosyası ilk "), "Excel kırpılmalı");
    }

    #[test]
    fn tablo_metnin_altinda_ve_renkler_sade() {
        let kural = Kural { govde: "Sayın Yetkili,\n\nEkte belirtilen yapılar.\n\nBilgilerinize".into(), ..Kural::default() };
        let sutunlar = vec![Sutun { kolon: "a".into(), baslik: "A".into(), bicim: Bicim::Metin }];
        let mut d = Degerler::new();
        d.insert("a".into(), Some("deger".into()));
        let i = olustur_liste(&Kurum::default(), &kural, &sutunlar, &[&d], None, 20 * 1024 * 1024);
        let (kapanis, tablo) = (i.html.find("Bilgilerinize").unwrap(), i.html.find(">deger<").unwrap());
        assert!(kapanis < tablo, "tablo mesajın altında olmalı");
        let (kapanis, tablo) = (i.metin.find("Bilgilerinize").unwrap(), i.metin.find("A: deger").unwrap());
        assert!(kapanis < tablo, "düz metinde de aynı sıra");
        assert!(!i.html.to_lowercase().contains("#00a6c8"), "turkuaz kalmamalı");

        // {{tablo}} yazılan yere tablo gelir; ikinci {{tablo}} boş kalır.
        let kural = Kural { govde: "Sayın Yetkili,\n\nEkte belirtilen yapılar.\n\n{{ tablo }}\n\nBilgilerinize {{tablo}}".into(), ..Kural::default() };
        let i = olustur_liste(&Kurum::default(), &kural, &sutunlar, &[&d], None, 20 * 1024 * 1024);
        let sira = |m: &str, a: &str| m.find(a).unwrap_or_else(|| panic!("{a} yok"));
        assert!(sira(&i.html, "Ekte belirtilen") < sira(&i.html, ">deger<"));
        assert!(sira(&i.html, ">deger<") < sira(&i.html, "Bilgilerinize"), "tablo kapanıştan önce olmalı");
        assert!(!i.html.contains("{{") && !i.html.contains("tablo }}"));
        assert!(sira(&i.metin, "Ekte belirtilen") < sira(&i.metin, "A: deger") && sira(&i.metin, "A: deger") < sira(&i.metin, "Bilgilerinize"));
        assert!(!i.metin.contains("{{"));
        // Kayıt yokken de "kayıt yok" yazısı aynı yerde; stil kaçmadan.
        let bos = olustur_liste(&Kurum::default(), &kural, &sutunlar, &[], None, 20 * 1024 * 1024);
        assert!(sira(&bos.html, "bulunmamaktadır") < sira(&bos.html, "Bilgilerinize"));
        assert!(!bos.html.contains("{YAZI_TIPI}"));
        assert_eq!(tablo_yerinden_bol("a {{x}} b {{tablo}} c"), Some(("a {{x}} b ", " c")));
        assert_eq!(tablo_yerinden_bol("a {{tablox}}"), None);
    }
}
