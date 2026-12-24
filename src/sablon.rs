//! Mail içeriği: sabit kurumsal çerçeve + kuralın konu, gövde ve kolonları.
//!
//! - Liste maili: seçilen kolonlarla bir tablo. Konu ve gövdede
//!   `{{kayit_sayisi}}` ve `{{tarih}}` kullanılabilir. Gövdedeki ilk
//!   `{{tablo}}` tablonun yerini belirler; yoksa tablo mesajın altına gelir. Gövdede önizleme
//!   (en fazla `onizleme_sayisi` kayıt), kayıtların tamamı Excel ve PDF ekinde (çok geniş
//!   tabloda yalnızca Excel).
//! - Tek kayıtlık mail (`olustur_kayit`): yalnızca SMTP test maili için.
//!
//! HTML'e giren her şey (kullanıcı metni ve kolon değerleri) kaçışlanır;
//! veritabanındaki bir değer maile kod sokamaz.

use std::collections::HashMap;

use crate::{
    ek::{Sutun, binlik, bolunmez, goster},
    vt::Bicim,
    mail::Logo,
    yapilandirma::{Kural, Kurum},
};

pub const LOGO_CID: &str = "kurum-logo";
/// Liste maillerinde gövdede gösterilebilecek en fazla kayıt (önizleme).
pub const ONIZLEME_AZAMI: u32 = 200;
/// PDF ekine en fazla bu kadar kayıt yazılır (~150 sayfa); tamamı Excel'dedir.
pub const PDF_AZAMI_SATIR: usize = 5000;
/// Mail gövdesinin (HTML) en büyük boyutu. Gmail 102 KB'tan büyük gövdeyi
/// keser ("İleti kısaltıldı"), alt bilgi görünmez. Tablo bu sınıra sığacak
/// kadar kayıt gösterir; kalanı eklerdedir.
pub const GOVDE_AZAMI_BAYT: usize = 80 * 1024;
/// Bundan çok kolonlu tablo "çok geniş"tir: gövdede yalnızca ilk
/// `GENIS_GORUNEN_KOLON` kolon gösterilir ve PDF üretilmez (yatay A4'te bu
/// sayının üstünde başlıklar ve kelimeler harf harf bölünür; üretimi de
/// dakikalar sürebilir ve sıradaki mailleri bekletir). Tamamı Excel'dedir.
pub const GENIS_TABLO_KOLON: usize = 30;
/// Çok geniş tabloda gövdede gösterilen kolon sayısı: mailin genişliğine sığar
/// (Outlook'ta geniş tablo maili yana açar, logo ve başlık ekran dışında kalır).
pub const GENIS_GORUNEN_KOLON: usize = 12;
/// Gövdedeki tabloda bir hücrede gösterilen en uzun metin (harf); tamamı eklerdedir.
const HUCRE_AZAMI_HARF: usize = 2000;
/// Mailde logonun yüksekliği (piksel).
const LOGO_YUKSEKLIK: u32 = 64;
/// Çok geniş logolarda en büyük genişlik (piksel); yükseklik orantılı küçülür.
const LOGO_AZAMI_GENISLIK: u32 = 320;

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
/// Logonun maildeki boyutu: yükseklik 64 px, en-boy oranı korunur. Boyut
/// okunamazsa yalnızca yükseklik verilir.
fn logo_olcusu(logo: &Logo) -> (Option<u32>, u32) {
    match logo.boyut() {
        Some((w, h)) => {
            let mut yuk = LOGO_YUKSEKLIK.min(h);
            let mut gn = ((w as f64) * yuk as f64 / h as f64).round() as u32;
            if gn > LOGO_AZAMI_GENISLIK {
                gn = LOGO_AZAMI_GENISLIK;
                yuk = (((h as f64) * gn as f64 / w as f64).round() as u32).max(1);
            }
            (Some(gn.max(1)), yuk)
        }
        None => (None, LOGO_YUKSEKLIK),
    }
}

fn cerceve(kurum: &Kurum, konu: &str, logo: Option<&Logo>, genislik: u32, icerik: &str) -> String {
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
         <td align=\"center\" style=\"padding:20px 8px;\">\
         <table role=\"presentation\" width=\"{genislik}\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"width:100%;max-width:{genislik}px;table-layout:fixed;background-color:#ffffff;border:1px solid {CIZGI};\">"
    ));
    // Kompakt üst bilgi: Outlook'un önizleme bölmesinde ilk ekranda mesaj da görünsün.
    h.push_str(&format!("<tr><td align=\"center\" style=\"{YAZI_TIPI}color:{SIYAH};padding:18px 24px 14px 24px;\">"));
    if let Some(l) = logo {
        let (gn, yuk) = logo_olcusu(l);
        let (gen_oz, gen_css) = match gn {
            Some(g) => (format!(" width=\"{g}\""), format!("width:{g}px;")),
            None => (String::new(), String::new()),
        };
        h.push_str(&format!(
            "<img src=\"cid:{LOGO_CID}\"{gen_oz} height=\"{yuk}\" alt=\"{}\" style=\"display:block;border:0;outline:none;margin:0 auto 10px auto;{gen_css}height:{yuk}px;\">",
            html_kacis(&kurum.bakanlik_adi)
        ));
    }
    let satir = |boyut: u32, kalin: bool, ust: u32, metin: &str| {
        let agirlik = if kalin { "font-weight:bold;" } else { "" };
        format!("<div style=\"{YAZI_TIPI}font-size:{boyut}px;line-height:{}px;{agirlik}margin-top:{ust}px;color:{SIYAH};\">{}</div>", boyut + 5, html_kacis(metin))
    };
    if !kurum.bakanlik_adi.trim().is_empty() {
        h.push_str(&satir(15, true, 0, kurum.bakanlik_adi.trim()));
    }
    if !kurum.mudurluk_adi.trim().is_empty() {
        h.push_str(&satir(13, false, 2, kurum.mudurluk_adi.trim()));
    }
    if !kurum.kurum_adi.trim().is_empty() {
        h.push_str(&satir(13, false, 1, kurum.kurum_adi.trim()));
    }
    if !kurum.uygulama_adi.trim().is_empty() {
        h.push_str(&satir(12, true, 6, kurum.uygulama_adi.trim()));
    }
    h.push_str("</td></tr>");
    h.push_str(&format!("<tr><td style=\"border-top:1px solid {CIZGI};padding:18px 24px 6px 24px;{YAZI_TIPI}font-size:14px;line-height:21px;color:{YAZI};\">"));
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
pub fn olustur_kayit(kurum: &Kurum, kural: &Kural, d: &Degerler, logo: Option<&Logo>) -> Icerik {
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
    let html = cerceve(kurum, &konu, logo, 600, &ic);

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

/// Hücrenin gövdede gösterilen hali; çok uzun metin "…" ile kısaltılır.
fn hucre_metni(s: &Sutun, d: &Degerler) -> String {
    let v = goster(s.bicim, &d.get(&s.kolon).cloned().flatten().unwrap_or_default());
    match v.char_indices().nth(HUCRE_AZAMI_HARF) {
        Some((i, _)) => format!("{}…", v[..i].trim_end()),
        None => v,
    }
}

/// Gövdedeki tabloda gösterilecek kolon sayısı (baştan): çok geniş tabloda
/// ilk `GENIS_GORUNEN_KOLON`; başlık ve ilk kayıt yine de `butce`ye sığmıyorsa
/// sığana kadar azaltılır (en az bir kolon).
fn gorunen_kolon(sutunlar: &[Sutun], ilk: &Degerler, butce: usize) -> usize {
    let mut k = if sutunlar.len() > GENIS_TABLO_KOLON { GENIS_GORUNEN_KOLON } else { sutunlar.len() };
    while k > 1 && tablo_html(&sutunlar[..k], &[ilk], butce, 0).0.len() > butce {
        k -= 1;
    }
    k
}

/// Liste mailinde gösterilen önizleme tablosu. Satırlar `butce` bayta
/// sığdığı kadar eklenir (en az bir satır). (HTML, gösterilen kayıt sayısı) döner.
fn tablo_html(sutunlar: &[Sutun], kayitlar: &[&Degerler], butce: usize, alan_genisligi: u32) -> (String, usize) {
    // Sıkı veri tablosu: e-posta istemcileri (Outlook dahil) betik ve dış stil
    // çalıştırmadığı için biçim satır içi verilir. Tablo mesaj alanının tüm
    // genişliğini kaplar. Outlook satır yüksekliğini ve yazı tipini tablodan
    // hücreye aktarmadığı için bunlar her hücrede ayrıca verilir. Dar ekranda
    // (telefon) tablo kendi kutusunda yana kayar; mailin geri kalanı taşmaz.
    // En az genişlik, dar ekranda kolonların harf harf ezilmesini önler.
    let en_az = (sutunlar.len() as u32 * 95).min(alan_genisligi);
    let mut ic = format!(
        "<div style=\"width:100%;overflow-x:auto;-webkit-overflow-scrolling:touch;\">\
         <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
         style=\"width:100%;min-width:{en_az}px;border-collapse:collapse;mso-table-lspace:0pt;mso-table-rspace:0pt;margin:4px 0 0 0;border:1px solid {CIZGI};\">"
    );
    let metin = format!("{YAZI_TIPI}font-size:13px;line-height:17px;mso-line-height-rule:exactly;");
    let sayi_mi = |s: &Sutun| matches!(s.bicim, Bicim::Sayi | Bicim::Ondalik);
    ic.push_str("<tr>");
    for s in sutunlar {
        let hiza = if sayi_mi(s) { "right" } else { "left" };
        ic.push_str(&format!(
            "<th align=\"{hiza}\" style=\"{metin}text-align:{hiza};background-color:{LACIVERT};color:#ffffff;padding:7px 8px;border:1px solid {LACIVERT};font-weight:bold;white-space:nowrap;\">{}</th>",
            html_kacis(&s.baslik)
        ));
    }
    ic.push_str("</tr>");
    let kapanis = "</table></div>";
    let mut gosterilen = 0;
    for (i, d) in kayitlar.iter().enumerate() {
        let zemin = if i % 2 == 1 { ZEBRA } else { "#ffffff" };
        let mut satir = format!("<tr style=\"background-color:{zemin};\">");
        for s in sutunlar {
            let v = hucre_metni(s, d);
            // Outlook (Word) hizayı yalnızca stildeki text-align'dan alır.
            let (hiza, hiza_css) = if sayi_mi(s) { ("right", "text-align:right;") } else { ("left", "") };
            // Sayı, tarih ve boşluksuz kısa değerler (ruhsat no, kod) bölünmez;
            // uzun metinler yalnızca gerekirse satır kırar.
            let kirma = if !matches!(s.bicim, Bicim::Metin) || bolunmez(&v) {
                "white-space:nowrap;"
            } else {
                "overflow-wrap:break-word;word-wrap:break-word;"
            };
            // Boş hücre Outlook'ta satırı yükseltir; boşluk karakteri konur.
            let icerik = if v.trim().is_empty() { "&nbsp;".to_string() } else { html_kacis(&v) };
            satir.push_str(&format!(
                "<td align=\"{hiza}\" valign=\"top\" style=\"{metin}{hiza_css}color:{YAZI};padding:5px 8px;border:1px solid {CIZGI};{kirma}\">{icerik}</td>"
            ));
        }
        satir.push_str("</tr>");
        if gosterilen > 0 && ic.len() + satir.len() + kapanis.len() > butce {
            break;
        }
        ic.push_str(&satir);
        gosterilen += 1;
    }
    ic.push_str(kapanis);
    (ic, gosterilen)
}

/// Ondalık türündeki (numeric) bir kolonun hiçbir değerinde ondalık kısım
/// yoksa (ör. numeric tipte objectid, ada, kimlik no) kolon tamsayı sayılır:
/// mailde, PDF'te ve Excel'de binlik ayraç almadan olduğu gibi gösterilir.
fn tamsayi_kolonlari(sutunlar: &[Sutun], kayitlar: &[&Degerler]) -> Vec<Sutun> {
    sutunlar
        .iter()
        .map(|s| {
            let ondalik_var = || kayitlar.iter().any(|d| d.get(&s.kolon).and_then(|v| v.as_deref()).is_some_and(|v| v.contains('.')));
            if s.bicim == Bicim::Ondalik && !ondalik_var() { Sutun { bicim: Bicim::Sayi, ..s.clone() } } else { s.clone() }
        })
        .collect()
}

/// Mailin genişliği: çok kolonlu tablolarda geniş.
fn mail_genisligi(sutunlar: &[Sutun]) -> u32 {
    if sutunlar.len() > 4 { 960 } else { 700 }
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
/// gösterilir; tamamı Excel ve PDF olarak eklenir. Çok geniş tabloda gövdede
/// ilk kolonlar gösterilir, PDF eklenmez (bkz. [`GENIS_TABLO_KOLON`]). Ekler,
/// mailin toplam boyutu `azami_bayt`ı aşmayacak şekilde hazırlanır.
pub fn olustur_liste(
    kurum: &Kurum,
    kural: &Kural,
    sutunlar: &[Sutun],
    kayitlar: &[&Degerler],
    logo: Option<&Logo>,
    azami_bayt: usize,
) -> Icerik {
    let n = kayitlar.len();
    let sutunlar = &tamsayi_kolonlari(sutunlar, kayitlar);
    let mut ozel = Degerler::new();
    ozel.insert("kayit_sayisi".into(), Some(binlik(n)));
    ozel.insert("tarih".into(), Some(bugun()));
    let konu = tek_satir_konu(doldur_metin(&kural.konu, &ozel));
    let onizleme = (kural.onizleme_sayisi.clamp(1, ONIZLEME_AZAMI)) as usize;
    // Tablo, mesajdaki ilk {{tablo}} yerine; yoksa mesajın altına gelir.
    // Diğer {{tablo}} yer tutucuları boş kalır.
    let (once, sonra) = tablo_yerinden_bol(&kural.govde).unwrap_or((&kural.govde, ""));
    let once_html = govde_html(once, &ozel);
    let sonra_html = govde_html(sonra, &ozel);
    // Gmail sınırı: çerçeve, mesaj ve not için pay bırakılıp kalan yer tabloya verilir.
    let tablo_butcesi = GOVDE_AZAMI_BAYT.saturating_sub(once_html.len() + sonra_html.len() + 8 * 1024);
    let gorunen = match kayitlar.first() {
        Some(ilk) => &sutunlar[..gorunen_kolon(sutunlar, ilk, tablo_butcesi)],
        None => &sutunlar[..],
    };
    let genislik = mail_genisligi(gorunen);
    let (tablo, gosterilen) = if n > 0 {
        let (t, g) = tablo_html(gorunen, &kayitlar[..n.min(onizleme)], tablo_butcesi, genislik - 48);
        (Some(t), g)
    } else {
        (None, 0)
    };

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
        // PDF ya hedeflenen kayıtların tamamıyla eklenir ya da hiç eklenmez;
        // çok geniş tabloda okunamayacağı için hiç üretilmez.
        let genis = sutunlar.len() > GENIS_TABLO_KOLON;
        let pdf_hedef = n.min(PDF_AZAMI_SATIR);
        let pdf_logo = logo.and_then(|l| l.pdf_turu().map(|t| (l.veri(), t)));
        let pdf = if genis {
            None
        } else {
            match crate::ek::pdf(&rapor(pdf_hedef), pdf_logo) {
                Ok(v) if v.len() <= butce => Some(v),
                Ok(_) => None,
                Err(e) => {
                    tracing::warn!("PDF oluşturulamadı: {e:#}");
                    None
                }
            }
        };

        let kolon_eksik = gorunen.len() < sutunlar.len();
        let kisaltildi = kayitlar[..gosterilen]
            .iter()
            .any(|d| gorunen.iter().any(|s| d.get(&s.kolon).and_then(|v| v.as_deref()).is_some_and(|v| v.chars().nth(HUCRE_AZAMI_HARF).is_some())));
        let tamami_gorunuyor = n <= gosterilen && !kolon_eksik && !kisaltildi;
        let tumu = if kolon_eksik { "Tüm kayıtlar ve kolonlar" } else { "Tüm kayıtlar" };
        let mb = if azami_bayt >= 1024 * 1024 {
            format!("{} MB", azami_bayt / (1024 * 1024))
        } else {
            format!("{} KB", azami_bayt / 1024)
        };
        // Kayıtların tamamı tabloda ve eklerdeyse not yok; yalnızca eksik bir şey varsa yazılır.
        let mut eksikler = Vec::new();
        if n > gosterilen {
            eksikler.push(format!("{} kaydın ilk {} tanesi", binlik(n), binlik(gosterilen)));
        }
        if kolon_eksik {
            eksikler.push(format!("{} kolonun ilk {} tanesi", binlik(sutunlar.len()), gorunen.len()));
        }
        if !eksikler.is_empty() {
            not.push_str(&format!("Tabloda {} gösterilmektedir. ", eksikler.join(" ve ")));
        }
        if kisaltildi {
            not.push_str("Tablodaki uzun metinler kısaltılmıştır. ");
        }
        match (&excel, &pdf) {
            (Some((_, e)), Some(_)) if *e == n && pdf_hedef == n => {
                if !tamami_gorunuyor {
                    not.push_str(&format!("{tumu} ekteki Excel ve PDF dosyalarındadır."));
                }
            }
            (Some((_, e)), Some(_)) if *e == n => not.push_str(&format!(
                "{tumu} ekteki Excel dosyasındadır; PDF dosyası ilk {} kaydı içerir.",
                binlik(pdf_hedef)
            )),
            (Some((_, e)), None) if *e == n && genis => {
                not.push_str(&format!("{tumu} ekteki Excel dosyasındadır; tablo çok geniş olduğu için PDF dosyası eklenmemiştir."))
            }
            (Some((_, e)), None) if *e == n => not.push_str(&format!(
                "{tumu} ekteki Excel dosyasındadır; PDF dosyası mail boyutu sınırını ({mb}) aştığı için eklenmemiştir."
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
    let mut ic = once_html;
    ic.push_str(&tablo_blogu);
    if !sonra_html.is_empty() {
        // Tablo ile ardından gelen metin arasında boşluk (Outlook kenar boşluğunu tabloda yok sayar).
        ic.push_str("<div style=\"height:14px;line-height:14px;font-size:1px;\">&nbsp;</div>");
        ic.push_str(&sonra_html);
    }
    let html = cerceve(kurum, &konu, logo, genislik, &ic);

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
        let parcalar: Vec<String> = gorunen.iter().map(|s| format!("{}: {}", s.baslik, hucre_metni(s, d))).collect();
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
        let i = olustur_kayit(&Kurum { uygulama_adi: "Uyg".into(), bakanlik_adi: "B".into(), ..Kurum::default() }, &kural, &d, None);
        assert_eq!(i.konu, "Merhaba <b>Ali</b> & \"x\"  X");
        assert!(i.html.contains("&lt;b&gt;Ali&lt;/b&gt; &amp; &quot;x&quot;"));
        assert!(i.html.contains("&lt;i&gt;metin&lt;/i&gt;"));
        assert!(!i.html.contains("<b>Ali"));
        assert!(!i.html.contains("javascript"), "http(s) olmayan link düğme olmamalı");
        // Link bir kolondan gelse de şema, değer yerleştirildikten sonra denetlenir.
        let k2 = Kural { buton_yazisi: "Aç".into(), buton_linki: "{{link}}".into(), ..Kural::default() };
        let mut d2 = Degerler::new();
        d2.insert("link".into(), Some("javascript:alert(1)".into()));
        let i2 = olustur_kayit(&Kurum::default(), &k2, &d2, None);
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

    /// 3:1 oranlı PNG başlığı (yalnızca boyut okunur).
    fn png_basligi(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v
    }

    #[test]
    fn outlook_gmail_telefon_uyumu() {
        use crate::{ek::Sutun, vt::Bicim};
        // Logo: Outlook gerilmesin diye genişlik ve yükseklik birlikte, oran korunur.
        assert_eq!(crate::mail::resim_boyutu(&png_basligi(600, 200)), Some((600, 200)));
        let logo = Logo::deneme_png(png_basligi(600, 200));
        let kural = Kural { ad: "Liste".into(), ..Kural::default() };
        let sutunlar = vec![
            Sutun { kolon: "no".into(), baslik: "Ruhsat No".into(), bicim: Bicim::Metin },
            Sutun { kolon: "alan".into(), baslik: "Alan".into(), bicim: Bicim::Ondalik },
            Sutun { kolon: "ada".into(), baslik: "Ada".into(), bicim: Bicim::Sayi },
            Sutun { kolon: "not".into(), baslik: "Not".into(), bicim: Bicim::Metin },
        ];
        let mut d = Degerler::new();
        d.insert("no".into(), Some("YR-2026/00060".into()));
        d.insert("alan".into(), Some("2300.25".into()));
        d.insert("ada".into(), Some("12345".into()));
        d.insert("not".into(), Some("uzun bir açıklama metni".into()));
        let i = olustur_liste(&Kurum::default(), &kural, &sutunlar, &[&d], Some(&logo), 20 * 1024 * 1024);
        assert!(i.html.contains("width=\"192\" height=\"64\""), "logo 192x64 olmalı");
        // Kısa kodlar tireden bölünmez, uzun metin bölünebilir.
        assert!(i.html.contains("white-space:nowrap;\">YR-2026/00060</td>"));
        assert!(i.html.contains("word-wrap:break-word;\">uzun bir açıklama metni</td>"));
        // Ondalık Türkçe biçimde ve sağa yaslı (Outlook stildeki text-align'ı kullanır); tamsayı olduğu gibi.
        assert!(i.html.contains("text-align:right;color:#1a1a1a;padding:5px 8px;border:1px solid #d4d4d4;white-space:nowrap;\">2.300,25</td>"), "{}", i.html);
        assert!(i.html.contains(">12345</td>"));
        // numeric tipte ama tamsayı tutan kolon (objectid, kimlik no) olduğu gibi kalır.
        let kimlik = vec![Sutun { kolon: "ada".into(), baslik: "Kimlik".into(), bicim: Bicim::Ondalik }];
        let j = olustur_liste(&Kurum::default(), &kural, &kimlik, &[&d], None, 20 * 1024 * 1024);
        assert!(j.html.contains(">12345</td>") && !j.html.contains("12.345"), "tamsayı numeric binlik almamalı");
        assert!(i.metin.contains("Alan: 2.300,25"));
        // Telefonda tablo kendi kutusunda kayar.
        assert!(i.html.contains("overflow-x:auto"));

        // Gmail 102 KB'tan büyük gövdeyi keser: 200 kayıt istense de gövde sınırın altında kalır, not yazar.
        let buyuk = Kural { onizleme_sayisi: 200, ..kural.clone() };
        let cok: Vec<Degerler> = (0..1250)
            .map(|n| {
                let mut d = Degerler::new();
                d.insert("no".into(), Some(format!("YR-2026/{n:05}")));
                d.insert("alan".into(), Some("12345.67".into()));
                d.insert("ada".into(), Some(n.to_string()));
                d.insert("not".into(), Some("Yapı kullanma izin belgesi başvurusu yapılmış, eksik evrak bekleniyor.".into()));
                d
            })
            .collect();
        let refler: Vec<&Degerler> = cok.iter().collect();
        let i = olustur_liste(&Kurum::default(), &buyuk, &sutunlar, &refler, None, 20 * 1024 * 1024);
        let satir = i.html.matches("<tr style=\"background-color").count();
        assert!(i.html.len() <= GOVDE_AZAMI_BAYT, "gövde {} bayt", i.html.len());
        assert!(satir > 20 && satir < 200, "{satir} satır");
        assert!(i.html.contains(&format!("Tabloda 1.250 kaydın ilk {satir} tanesi gösterilmektedir.")));
    }

    /// Çok geniş tablo (kolon seçilmeden 294 kolonlu tablo gibi): gövde Gmail
    /// sınırının altında kalır, ilk kolonlar gösterilir; PDF hiç üretilmez, not yazar.
    #[test]
    fn cok_genis_tablo() {
        use crate::{ek::Sutun, vt::Bicim};
        let kural = Kural { ad: "Geniş".into(), govde: "Merhaba".into(), ..Kural::default() };
        let sutun = |i: usize| Sutun { kolon: format!("k{i}"), baslik: format!("yr_kolon_{i}"), bicim: Bicim::Metin };
        let hazirla = |kolon: usize, satir: usize, deger: &str| -> Icerik {
            let sutunlar: Vec<Sutun> = (0..kolon).map(sutun).collect();
            let d: Degerler = (0..kolon).map(|i| (format!("k{i}"), Some(deger.to_string()))).collect();
            olustur_liste(&Kurum::default(), &kural, &sutunlar, &vec![&d; satir], None, 20 * 1024 * 1024)
        };
        let satir = |i: &Icerik| i.html.matches("<tr style=\"background-color").count();
        let kolon = |i: &Icerik| i.html.matches("<th ").count();

        let i = hazirla(294, 100, "Çankaya Belediyesi");
        assert!(i.html.len() <= GOVDE_AZAMI_BAYT, "gövde {} bayt", i.html.len());
        assert_eq!((kolon(&i), satir(&i)), (GENIS_GORUNEN_KOLON, 20));
        let not = "Tabloda 100 kaydın ilk 20 tanesi ve 294 kolonun ilk 12 tanesi gösterilmektedir. Tüm kayıtlar ve kolonlar ekteki Excel dosyasındadır; tablo çok geniş olduğu için PDF dosyası eklenmemiştir.";
        assert!(i.html.contains(not) && i.metin.contains(not), "{}", i.metin);
        assert!(i.metin.contains("yr_kolon_11: ") && !i.metin.contains("yr_kolon_12: "));
        assert_eq!(i.ekler.len(), 1, "yalnızca Excel");
        assert!(i.ekler[0].ad.ends_with(".xlsx"));

        // Tek kayıt: yalnızca kolonlar eksik.
        assert!(hazirla(31, 1, "x").html.contains("Tabloda 31 kolonun ilk 12 tanesi gösterilmektedir. Tüm kayıtlar ve kolonlar ekteki Excel"));
        // Sınırdaki tablo değişmez: bütün kolonlar gösterilir, PDF eklenir, not yok.
        let sinirda = hazirla(30, 2, "x");
        assert_eq!((kolon(&sinirda), satir(&sinirda), sinirda.ekler.len()), (30, 2, 2));
        assert!(!sinirda.html.contains("gösterilmektedir"));

        // Çok uzun metin gövdede kısaltılır (tamamı ekte); diğer kolonlar kaybolmaz.
        let uzun = hazirla(3, 1, &"uzun metin ğü ".repeat(10_000));
        assert!(uzun.html.len() <= GOVDE_AZAMI_BAYT, "gövde {} bayt", uzun.html.len());
        assert_eq!(kolon(&uzun), 3);
        assert!(uzun.html.contains("…</td>") && uzun.html.contains("Tablodaki uzun metinler kısaltılmıştır. Tüm kayıtlar ekteki Excel ve PDF dosyalarındadır."));
        // 30 kolonda da uzun metin varsa kolonlar sığana kadar azalır.
        let cok_uzun = hazirla(30, 1, &"&".repeat(5_000));
        assert!(cok_uzun.html.len() <= GOVDE_AZAMI_BAYT, "gövde {} bayt", cok_uzun.html.len());
        assert!(kolon(&cok_uzun) >= 1 && kolon(&cok_uzun) < 30 && cok_uzun.html.contains("30 kolonun ilk "));
    }

    /// Gözle kontrol için örnek mail (HTML), Excel ve PDF üretir; normal testlerde çalışmaz.
    /// MS_ORNEK_CIKTI=<klasör> [MS_ORNEK_LOGO=<png>] cargo test ornek_dosyalar -- --ignored
    #[test]
    #[ignore]
    fn ornek_dosyalar() {
        use crate::{ek::Sutun, vt::Bicim};
        let cikti = std::path::PathBuf::from(std::env::var("MS_ORNEK_CIKTI").expect("MS_ORNEK_CIKTI gerekli"));
        std::fs::create_dir_all(&cikti).unwrap();
        let logo_veri = std::env::var("MS_ORNEK_LOGO")
            .map(|y| std::fs::read(y).unwrap())
            .unwrap_or_else(|_| include_bytes!("../varliklar/logo64.png").to_vec());
        // Servisteki gibi: logo maile uygun hale getirilir (WebP vb. PNG olur).
        let (logo_veri, _) = crate::mail::logoyu_hazirla(&logo_veri).unwrap();
        std::fs::write(cikti.join("logo.png"), &logo_veri).unwrap();
        let logo = Logo::deneme_png(logo_veri);
        let kurum = Kurum {
            logo_dosyasi: "logo.png".into(),
            bakanlik_adi: "Çevre, Şehircilik ve İklim Değişikliği Bakanlığı".into(),
            mudurluk_adi: "Bilgi İşlem Dairesi Başkanlığı".into(),
            kurum_adi: "Ankara İl Müdürlüğü".into(),
            uygulama_adi: "Yapı Ruhsat Takip".into(),
        };
        let s = |k: &str, b: &str, bicim| Sutun { kolon: k.into(), baslik: b.into(), bicim };
        let sutunlar = vec![
            s("ruhsat_no", "Ruhsat No", Bicim::Metin),
            s("il", "İl", Bicim::Metin),
            s("ilce", "İlçe", Bicim::Metin),
            // numeric tipte tamsayı kolon: ayraçsız kalmalı (mail, Excel, PDF)
            s("ada", "Ada", Bicim::Ondalik),
            s("parsel", "Parsel", Bicim::Sayi),
            s("sahip", "Yapı Sahibi", Bicim::Metin),
            s("alan", "İnşaat Alanı (m²)", Bicim::Ondalik),
            s("bitis", "Bitiş Tarihi", Bicim::Tarih),
            s("aciklama", "Açıklama", Bicim::Metin),
        ];
        let iller = ["Ankara", "İstanbul", "İzmir", "Çanakkale", "Şanlıurfa", "Muğla"];
        let ilceler = ["Çankaya", "Kadıköy", "Karşıyaka", "Merkez", "Eyyübiye", "Bodrum", "Yenimahalle"];
        let sahipler = ["Ahmet Yılmaz", "Ayşe Öztürk", "Mehmet Çelik", "ÖZDEMİR İNŞAAT TAAHHÜT SANAYİ VE TİCARET LİMİTED ŞİRKETİ"];
        let kayit = |i: usize| -> Degerler {
            let mut d = Degerler::new();
            let mut ekle = |k: &str, v: Option<String>| {
                d.insert(k.into(), v);
            };
            ekle("ruhsat_no", Some(format!("YR-2026/{i:05}")));
            ekle("il", Some(iller[i % 6].into()));
            ekle("ilce", Some(ilceler[i % 7].into()));
            ekle("ada", Some((10_000 + i * 7).to_string()));
            ekle("parsel", Some((1 + i % 45).to_string()));
            ekle("sahip", Some(sahipler[i % 4].into()));
            ekle("alan", Some(format!("{}.{:02}", 80 + (i * 37) % 40000, (i * 7) % 100)));
            ekle("bitis", Some(format!("{:02}.01.2027", 1 + i % 28)));
            ekle(
                "aciklama",
                match i % 5 {
                    0 => Some("Yapı kullanma izin belgesi başvurusu yapılmış, eksik evrak (statik proje onayı ve iskele raporu) tamamlanmayı bekliyor.".into()),
                    1 => None,
                    _ => Some("Kontrol edildi".into()),
                },
            );
            d
        };
        let yaz2 = |ad: &str, kural: &Kural, sutunlar: &[Sutun], kayitlar: &[Degerler]| {
            let refler: Vec<&Degerler> = kayitlar.iter().collect();
            let i = olustur_liste(&kurum, kural, sutunlar, &refler, Some(&logo), 20 * 1024 * 1024);
            let html = i.html.replace(&format!("cid:{LOGO_CID}"), "logo.png");
            println!("{ad}: html {} bayt, konu: {}", html.len(), i.konu);
            std::fs::write(cikti.join(format!("{ad}.html")), html).unwrap();
            std::fs::write(cikti.join(format!("{ad}.txt")), &i.metin).unwrap();
            for e in &i.ekler {
                let uzanti = e.ad.rsplit('.').next().unwrap();
                std::fs::write(cikti.join(format!("{ad}.{uzanti}")), &e.veri).unwrap();
            }
        };
        let yaz = |ad: &str, kural: &Kural, kayitlar: &[Degerler]| yaz2(ad, kural, &sutunlar, kayitlar);
        let govde = "Sayın Yetkili,\n\nAşağıda yapı ruhsatı süresi önümüzdeki 1 ay içinde dolacak yapılar listelenmiştir.\n\n{{tablo}}\n\nBilgilerinize arz ederim.";
        let k = Kural { ad: "Ruhsat süresi dolacak yapılar".into(), konu: "Süresi dolacak {{kayit_sayisi}} ruhsat - {{tarih}}".into(), govde: govde.into(), ..Kural::default() };
        yaz("liste_90", &k, &(0..90).map(kayit).collect::<Vec<_>>());
        yaz("liste_3", &k, &(0..3).map(kayit).collect::<Vec<_>>());
        let buyuk = Kural { onizleme_sayisi: 200, ..k.clone() };
        yaz("liste_1250", &buyuk, &(0..1250).map(kayit).collect::<Vec<_>>());
        // Çok geniş tablo: kolon seçilmeden 9 × 20 kolon.
        let genis: Vec<Sutun> = (0..20).flat_map(|i| sutunlar.iter().map(move |s| Sutun { baslik: format!("{} {}", s.baslik, i + 1), ..s.clone() })).collect();
        yaz2("liste_genis", &k, &genis, &(0..90).map(kayit).collect::<Vec<_>>());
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
