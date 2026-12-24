//! Liste maillerinin ekleri: kayıtların tamamı Excel (xlsx) ve PDF olarak.
//!
//! Değerler veritabanından metin olarak gelir (tarihler "GG.AA.YYYY").
//! Excel'de sayı ve tarih kolonları gerçek sayı/tarih hücresi olarak yazılır
//! ki sıralama ve filtreleme doğru çalışsın. Hücreler formül olarak
//! yazılmaz; "=..." ile başlayan bir değer Excel'de çalışmaz, metin kalır.
//!
//! PDF için Türkçe karakterleri içeren DejaVu Sans yazı tipi exe'ye gömülüdür
//! (lisansı: varliklar/yazitipi/LICENSE_DEJAVU.txt). Sunucuda yazı tipi
//! kurulu olması gerekmez.

use std::collections::HashMap;

use anyhow::{Result, anyhow};

use crate::{sablon::Degerler, vt::Bicim, yapilandirma::Kurum};

pub const XLSX_TURU: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
pub const PDF_TURU: &str = "application/pdf";

const YAZI_NORMAL: &[u8] = include_bytes!("../varliklar/yazitipi/DejaVuSans.ttf");
const YAZI_KALIN: &[u8] = include_bytes!("../varliklar/yazitipi/DejaVuSans-Bold.ttf");

/// Mailin ana rengiyle aynı (başlık satırı).
const LACIVERT: (u8, u8, u8) = (0x0b, 0x25, 0x45);
const ZEBRA: (u8, u8, u8) = (0xf6, 0xf6, 0xf6);
const CIZGI: (u8, u8, u8) = (0xd4, 0xd4, 0xd4);
const YAZI: (u8, u8, u8) = (0x1a, 0x1a, 0x1a);
const SOLUK: (u8, u8, u8) = (0x66, 0x66, 0x66);

#[derive(Debug, Clone)]
pub struct Sutun {
    pub kolon: String,
    pub baslik: String,
    pub bicim: Bicim,
}

/// Ek dosyalarının içeriği.
pub struct Rapor<'a> {
    pub kurum: &'a Kurum,
    /// Kuralın adı; dosyanın başlığı.
    pub baslik: &'a str,
    /// Oluşturulma zamanı, "GG.AA.YYYY SS:DD".
    pub zaman: &'a str,
    pub sutunlar: &'a [Sutun],
    /// Dosyaya yazılacak kayıtlar (toplamın baştan bir kısmı olabilir).
    pub kayitlar: &'a [&'a Degerler],
    /// Koşula uyan toplam kayıt.
    pub toplam: usize,
}

impl Rapor<'_> {
    fn deger(&self, d: &Degerler, s: &Sutun) -> Option<String> {
        d.get(&s.kolon).cloned().flatten()
    }

    fn kirpildi_notu(&self) -> Option<String> {
        (self.kayitlar.len() < self.toplam).then(|| {
            format!(
                "Bu dosya toplam {} kaydın ilk {} kaydını içerir.",
                binlik(self.toplam),
                binlik(self.kayitlar.len())
            )
        })
    }

    fn kurum_satiri(&self) -> String {
        [&self.kurum.bakanlik_adi, &self.kurum.mudurluk_adi, &self.kurum.kurum_adi]
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" - ")
    }

    fn uygulama(&self) -> String {
        let u = self.kurum.uygulama_adi.trim();
        if u.is_empty() { "MailSender".into() } else { u.to_string() }
    }
}

/// 1250 -> "1.250"
pub fn binlik(n: usize) -> String {
    binlik_metin(&n.to_string())
}

/// Dosya adında güvenli olmayan karakterleri temizler, Türkçe harfleri sadeleştirir.
pub fn dosya_adi(ad: &str) -> String {
    let mut o = String::new();
    for c in ad.trim().chars() {
        let c = match c {
            'ç' => 'c',
            'Ç' => 'C',
            'ğ' => 'g',
            'Ğ' => 'G',
            'ı' => 'i',
            'İ' => 'I',
            'ö' => 'o',
            'Ö' => 'O',
            'ş' => 's',
            'Ş' => 'S',
            'ü' => 'u',
            'Ü' => 'U',
            c if c.is_ascii_alphanumeric() || c == '-' => c,
            _ => '_',
        };
        if !(c == '_' && o.ends_with('_')) {
            o.push(c);
        }
    }
    let o: String = o.trim_matches('_').chars().take(60).collect();
    if o.is_empty() { "liste".into() } else { o }
}

/// Ondalıklı sayıyı Türkçe biçimde yazar: "2300.25" -> "2.300,25",
/// "-1234567.5" -> "-1.234.567,5". Veritabanının verdiği ondalık hane sayısı
/// korunur. Sayı biçiminde olmayan değer ("NaN", "1e+20") olduğu gibi döner.
pub fn sayi_tr(v: &str) -> String {
    let s = v.trim();
    let (isaret, govde) = match s.strip_prefix('-') {
        Some(g) => ("-", g),
        None => ("", s),
    };
    let (tam, kesir) = match govde.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (govde, None),
    };
    if tam.is_empty() || !tam.bytes().all(|b| b.is_ascii_digit()) || kesir.is_some_and(|k| k.is_empty() || !k.bytes().all(|b| b.is_ascii_digit())) {
        return v.to_string();
    }
    let mut o = String::from(isaret);
    o.push_str(&binlik_metin(tam));
    if let Some(k) = kesir {
        o.push(',');
        o.push_str(k);
    }
    o
}

fn binlik_metin(rakamlar: &str) -> String {
    let mut o = String::new();
    for (i, c) in rakamlar.chars().enumerate() {
        if i > 0 && (rakamlar.len() - i).is_multiple_of(3) {
            o.push('.');
        }
        o.push(c);
    }
    o
}

/// Değerin mailde ve PDF'te gösterilen hali (ondalıklar Türkçe biçimde).
pub fn goster(bicim: Bicim, v: &str) -> String {
    match bicim {
        Bicim::Ondalik => sayi_tr(v),
        _ => v.to_string(),
    }
}

/// Boşluk içermeyen kısa değerler (ruhsat no, kod, e-posta) satır kırılmadan
/// yazılır; tireden veya eğik çizgiden bölünmesin.
pub fn bolunmez(v: &str) -> bool {
    let n = v.chars().count();
    n > 0 && n <= 40 && !v.chars().any(char::is_whitespace)
}

fn tarih_coz(s: &str) -> Option<(u16, u8, u8, u8, u8)> {
    let (t, saat) = match s.split_once(' ') {
        Some((t, s)) => (t, Some(s)),
        None => (s, None),
    };
    let mut p = t.split('.');
    let g: u8 = p.next()?.parse().ok()?;
    let a: u8 = p.next()?.parse().ok()?;
    let y: u16 = p.next()?.parse().ok()?;
    let (sa, dk) = match saat {
        Some(x) => {
            let (h, m) = x.split_once(':')?;
            (h.parse().ok()?, m.parse().ok()?)
        }
        None => (0, 0),
    };
    Some((y, a, g, sa, dk))
}

// ---------------------------------------------------------------- Excel

pub fn excel(r: &Rapor) -> Result<Vec<u8>> {
    use rust_xlsxwriter::{
        Color, ConditionalFormatFormula, DocProperties, ExcelDateTime, Format, FormatAlign, FormatBorder, Workbook,
    };
    let renk = |(r, g, b): (u8, u8, u8)| Color::RGB(((r as u32) << 16) | ((g as u32) << 8) | b as u32);

    let mut wb = Workbook::new();
    let ozellik = DocProperties::new()
        .set_title(r.baslik)
        .set_author(r.uygulama())
        .set_company(r.kurum_satiri())
        .set_comment("MailSender tarafından oluşturulmuştur.");
    wb.set_properties(&ozellik);

    let baslik_f = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(renk(LACIVERT))
        .set_border(FormatBorder::Thin)
        .set_border_color(renk(LACIVERT))
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap();
    let hucre_f = Format::new().set_border(FormatBorder::Thin).set_border_color(renk(CIZGI)).set_align(FormatAlign::Top);
    let tarih_f = hucre_f.clone().set_num_format("dd.mm.yyyy").set_align(FormatAlign::Left);
    let zaman_f = hucre_f.clone().set_num_format("dd.mm.yyyy hh:mm").set_align(FormatAlign::Left);
    // Uzun metinler kolon genişliğinde alt satıra geçer.
    let sarili_f = hucre_f.clone().set_text_wrap();
    // Kolon başına biçim: ondalıklarda binlik ayraç ve kolondaki en fazla ondalık hane
    // (Türkçe Excel'de 2.300,25 görünür; değer yine sayıdır). Uzun metinler sarılır.
    let ornek = &r.kayitlar[..r.kayitlar.len().min(2000)];
    let kolon_f: Vec<Format> = r
        .sutunlar
        .iter()
        .map(|s| match s.bicim {
            Bicim::Ondalik => {
                let hane = ornek
                    .iter()
                    .filter_map(|d| r.deger(d, s))
                    .filter_map(|v| v.split_once('.').map(|(_, k)| k.len()))
                    .max()
                    .unwrap_or(0)
                    .min(6);
                if hane == 0 { hucre_f.clone() } else { hucre_f.clone().set_num_format(format!("#,##0.{}", "0".repeat(hane))) }
            }
            Bicim::Metin if ornek.iter().filter_map(|d| r.deger(d, s)).any(|v| v.chars().count() > 58) => sarili_f.clone(),
            _ => hucre_f.clone(),
        })
        .collect();

    let ws = wb.add_worksheet();
    ws.set_name("Kayıtlar")?;
    let mut genislik: Vec<usize> = r.sutunlar.iter().map(|s| s.baslik.chars().count()).collect();
    let mut deger_genisligi = vec![0usize; r.sutunlar.len()];
    for (c, s) in r.sutunlar.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, &s.baslik, &baslik_f)?;
    }
    ws.set_row_height(0, 22)?;
    for (i, d) in r.kayitlar.iter().enumerate() {
        let satir = i as u32 + 1;
        for (c, s) in r.sutunlar.iter().enumerate() {
            let c16 = c as u16;
            let Some(v) = r.deger(d, s) else {
                ws.write_blank(satir, c16, &hucre_f)?;
                continue;
            };
            if i < 2000 {
                genislik[c] = genislik[c].max(v.chars().count());
                deger_genisligi[c] = deger_genisligi[c].max(v.chars().count());
            }
            let yazildi = match s.bicim {
                Bicim::Sayi | Bicim::Ondalik => match v.parse::<f64>() {
                    // 15 haneden uzun sayılar (ör. büyük kimlik numaraları) hassasiyet kaybetmesin diye metin kalır.
                    Ok(n) if n.is_finite() && v.trim_start_matches('-').replace('.', "").len() <= 15 => {
                        ws.write_number_with_format(satir, c16, n, &kolon_f[c])?;
                        true
                    }
                    _ => false,
                },
                Bicim::Tarih | Bicim::TarihSaat => match tarih_coz(&v) {
                    Some((y, a, g, sa, dk)) => match ExcelDateTime::from_ymd(y, a, g).and_then(|t| t.and_hms(sa as u16, dk, 0)) {
                        Ok(t) => {
                            let f = if s.bicim == Bicim::Tarih { &tarih_f } else { &zaman_f };
                            ws.write_datetime_with_format(satir, c16, &t, f)?;
                            true
                        }
                        Err(_) => false,
                    },
                    None => false,
                },
                Bicim::Metin => false,
            };
            if !yazildi {
                // Excel hücresi en fazla 32767 karakter alır.
                let v: String = v.chars().take(32_000).collect();
                ws.write_string_with_format(satir, c16, &v, &kolon_f[c])?;
            }
        }
    }
    for (c, s) in r.sutunlar.iter().enumerate() {
        let w = match s.bicim {
            Bicim::Tarih => 12.max(s.baslik.chars().count() + 2),
            Bicim::TarihSaat => 17.max(s.baslik.chars().count() + 2),
            // Binlik ayraçlar için pay
            Bicim::Ondalik => (genislik[c].max(deger_genisligi[c] + deger_genisligi[c] / 3) + 2).clamp(8, 30),
            _ => (genislik[c] + 2).clamp(8, 60),
        };
        ws.set_column_width(c as u16, w as f64)?;
    }
    ws.set_freeze_panes(1, 0)?;
    let son_kolon = r.sutunlar.len().saturating_sub(1) as u16;
    if !r.kayitlar.is_empty() && !r.sutunlar.is_empty() {
        let son_satir = r.kayitlar.len() as u32;
        ws.autofilter(0, 0, son_satir, son_kolon)?;
        let zebra = ConditionalFormatFormula::new()
            .set_rule("=MOD(ROW(),2)=1")
            .set_format(Format::new().set_background_color(renk(ZEBRA)));
        ws.add_conditional_format(1, 0, son_satir, son_kolon, &zebra)?;
    }
    ws.set_landscape();
    ws.set_paper_size(9);
    ws.set_repeat_rows(0, 0)?;
    ws.set_print_fit_to_pages(1, 0);

    // Bilgi sayfası
    let etiket_f = Format::new().set_bold().set_align(FormatAlign::Top);
    let deger_f = Format::new().set_text_wrap().set_align(FormatAlign::Top);
    let bilgi = wb.add_worksheet();
    bilgi.set_name("Bilgi")?;
    bilgi.set_column_width(0, 22)?;
    bilgi.set_column_width(1, 90)?;
    let mut satirlar: Vec<(&str, String)> = Vec::new();
    let kurum = r.kurum_satiri();
    if !kurum.is_empty() {
        satirlar.push(("Kurum", kurum));
    }
    satirlar.push(("Liste", r.baslik.to_string()));
    satirlar.push(("Oluşturulma", r.zaman.to_string()));
    satirlar.push(("Toplam kayıt", binlik(r.toplam)));
    if let Some(n) = r.kirpildi_notu() {
        satirlar.push(("Not", format!("{n} Mail boyutu sınırı nedeniyle kalan kayıtlar eklenemedi.")));
    }
    satirlar.push(("", format!("Bu dosya {} tarafından otomatik oluşturulmuştur.", r.uygulama())));
    for (i, (e, d)) in satirlar.iter().enumerate() {
        bilgi.write_string_with_format(i as u32, 0, *e, &etiket_f)?;
        bilgi.write_string_with_format(i as u32, 1, d, &deger_f)?;
    }
    wb.save_to_buffer().map_err(|e| anyhow!("Excel dosyası oluşturulamadı: {e}"))
}

// ---------------------------------------------------------------- PDF

/// Yazı genişliği ölçümü (satır kaydırma için).
struct Olcu {
    yuz: ttf_parser::Face<'static>,
    birim: f32,
    onbellek: HashMap<char, f32>,
}

impl Olcu {
    fn yeni(veri: &'static [u8]) -> Result<Self> {
        let yuz = ttf_parser::Face::parse(veri, 0).map_err(|e| anyhow!("yazı tipi okunamadı: {e}"))?;
        let birim = yuz.units_per_em() as f32;
        Ok(Self { yuz, birim, onbellek: HashMap::new() })
    }

    fn genislik(&mut self, s: &str, boyut: f32) -> f32 {
        let mut t = 0.0;
        for c in s.chars() {
            let w = *self.onbellek.entry(c).or_insert_with(|| {
                let g = self.yuz.glyph_index(c).unwrap_or(ttf_parser::GlyphId(0));
                self.yuz.glyph_hor_advance(g).unwrap_or(0) as f32
            });
            t += w;
        }
        t * boyut / self.birim
    }

    /// Metni verilen genişliğe sığacak satırlara böler. `azami` satırı aşan
    /// kısım "…" ile kesilir (tek bir kayıt sayfalar boyunca uzamasın).
    fn sar(&mut self, metin: &str, boyut: f32, genislik: f32, azami: usize) -> Vec<String> {
        let metin: String = metin.chars().map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).collect();
        let mut satirlar: Vec<String> = Vec::new();
        'paragraf: for paragraf in metin.split('\n') {
            let mut satir = String::new();
            for kelime in paragraf.split(' ').filter(|k| !k.is_empty()) {
                let aday = if satir.is_empty() { kelime.to_string() } else { format!("{satir} {kelime}") };
                if self.genislik(&aday, boyut) <= genislik {
                    satir = aday;
                    continue;
                }
                if !satir.is_empty() {
                    satirlar.push(std::mem::take(&mut satir));
                    if satirlar.len() > azami {
                        break 'paragraf;
                    }
                }
                // Tek başına sığmayan kelime harf harf bölünür.
                for c in kelime.chars() {
                    let mut aday = satir.clone();
                    aday.push(c);
                    if self.genislik(&aday, boyut) > genislik && !satir.is_empty() {
                        satirlar.push(std::mem::take(&mut satir));
                        if satirlar.len() > azami {
                            break 'paragraf;
                        }
                        satir.push(c);
                    } else {
                        satir = aday;
                    }
                }
            }
            satirlar.push(satir);
            if satirlar.len() > azami {
                break;
            }
        }
        while satirlar.len() > 1 && satirlar.last().is_some_and(String::is_empty) {
            satirlar.pop();
        }
        if satirlar.len() > azami {
            satirlar.truncate(azami);
            let son = satirlar.last_mut().expect("azami >= 1");
            while !son.is_empty() && self.genislik(&format!("{son}…"), boyut) > genislik {
                son.pop();
            }
            son.push('…');
        }
        satirlar
    }
}

const SAYFA_G: f32 = 841.89;
const SAYFA_Y: f32 = 595.28;
const KENAR: f32 = 30.0;
const ALT_BILGI: f32 = 18.0;
const DOLGU_X: f32 = 4.0;
const DOLGU_Y: f32 = 3.0;
const HUCRE_AZAMI_SATIR: usize = 8;

struct Satir {
    yukseklik: f32,
    hucreler: Vec<Vec<String>>,
}

pub fn pdf(r: &Rapor, logo: Option<(&[u8], &str)>) -> Result<Vec<u8>> {
    use krilla::{
        Document,
        color::rgb,
        geom::{PathBuilder, Point, Rect, Size, Transform},
        image::Image,
        metadata::Metadata,
        num::NormalizedF32,
        page::PageSettings,
        paint::Fill,
        surface::Surface,
        text::{Font, TextDirection},
    };

    let mut normal = Olcu::yeni(YAZI_NORMAL)?;
    let mut kalin = Olcu::yeni(YAZI_KALIN)?;
    let f_normal = Font::new(YAZI_NORMAL.into(), 0).ok_or_else(|| anyhow!("yazı tipi yüklenemedi"))?;
    let f_kalin = Font::new(YAZI_KALIN.into(), 0).ok_or_else(|| anyhow!("yazı tipi yüklenemedi"))?;

    let n_kolon = r.sutunlar.len().max(1);
    let boyut: f32 = match n_kolon {
        0..=8 => 8.0,
        9..=12 => 7.2,
        13..=18 => 6.4,
        _ => 5.6,
    };
    let satir_y = boyut * 1.3;
    let alan = SAYFA_G - 2.0 * KENAR;

    // Kolon genişlikleri: doğal genişlik (başlık ve ilk kayıtlar) ve en az
    // genişlik. En az genişlik, başlığın ve değerlerin en uzun kelimesidir;
    // böylece kelimeler (ör. "Çanakkale", "YR-2026/00060") harf harf bölünmez,
    // uzun açıklamalar kalan yeri kullanır.
    const KELIME_AZAMI: f32 = 130.0;
    let mut dogal = Vec::new();
    let mut en_az = Vec::new();
    for s in r.sutunlar {
        let b = kalin.genislik(&s.baslik, boyut).min(150.0);
        let mut kelime = s.baslik.split_whitespace().map(|k| kalin.genislik(k, boyut)).fold(0.0, f32::max);
        let mut w = b;
        for d in r.kayitlar.iter().take(500) {
            if let Some(v) = r.deger(d, s) {
                let v = goster(s.bicim, &v);
                w = w.max(normal.genislik(&v, boyut).min(230.0));
                kelime = v.split_whitespace().map(|k| normal.genislik(k, boyut)).fold(kelime, f32::max);
            }
        }
        // 1 pt pay: ölçülen genişlik sınıra tam denk gelince yuvarlama yüzünden
        // son harf alt satıra düşmesin ("Parse" / "l").
        dogal.push(w + 2.0 * DOLGU_X + 1.0);
        en_az.push((kelime.min(KELIME_AZAMI).min(w) + 2.0 * DOLGU_X + 1.0).max(28.0));
    }
    let toplam_dogal: f32 = dogal.iter().sum();
    let toplam_en_az: f32 = en_az.iter().sum();
    let genislikler: Vec<f32> = if toplam_dogal <= alan {
        dogal.iter().map(|w| w * alan / toplam_dogal.max(1.0)).collect()
    } else if toplam_en_az >= alan {
        en_az.iter().map(|w| w * alan / toplam_en_az).collect()
    } else {
        let pay = (alan - toplam_en_az) / (toplam_dogal - toplam_en_az).max(1.0);
        dogal.iter().zip(&en_az).map(|(d, e)| e + (d - e).max(0.0) * pay).collect()
    };
    let x_konum: Vec<f32> = genislikler
        .iter()
        .scan(KENAR, |x, w| {
            let b = *x;
            *x += w;
            Some(b)
        })
        .collect();

    // Başlık satırı ve kayıt satırları
    let baslik_hucreleri: Vec<Vec<String>> = r
        .sutunlar
        .iter()
        .zip(&genislikler)
        .map(|(s, w)| kalin.sar(&s.baslik, boyut, w - 2.0 * DOLGU_X, 3))
        .collect();
    let baslik_y = baslik_hucreleri.iter().map(Vec::len).max().unwrap_or(1).max(1) as f32 * satir_y + 2.0 * DOLGU_Y + 2.0;
    let mut satirlar = Vec::with_capacity(r.kayitlar.len());
    for d in r.kayitlar {
        let hucreler: Vec<Vec<String>> = r
            .sutunlar
            .iter()
            .zip(&genislikler)
            .map(|(s, w)| normal.sar(&goster(s.bicim, &r.deger(d, s).unwrap_or_default()), boyut, w - 2.0 * DOLGU_X, HUCRE_AZAMI_SATIR))
            .collect();
        let n = hucreler.iter().map(Vec::len).max().unwrap_or(1).max(1);
        satirlar.push(Satir { yukseklik: n as f32 * satir_y + 2.0 * DOLGU_Y, hucreler });
    }

    // Üst bilgi (yalnızca ilk sayfada)
    let logo = logo.and_then(|(veri, tur)| {
        let v = veri.to_vec();
        match tur {
            "png" => Image::from_png(v.into(), true).ok(),
            "jpeg" => Image::from_jpeg(v.into(), true).ok(),
            _ => None,
        }
    });
    let ust_y = 64.0;

    // Sayfalama
    let alt_sinir = SAYFA_Y - KENAR - ALT_BILGI;
    let mut sayfalar: Vec<Vec<usize>> = vec![Vec::new()];
    let mut y = KENAR + ust_y + baslik_y;
    for (i, s) in satirlar.iter().enumerate() {
        if y + s.yukseklik > alt_sinir && !sayfalar.last().expect("var").is_empty() {
            sayfalar.push(Vec::new());
            y = KENAR + baslik_y;
        }
        sayfalar.last_mut().expect("var").push(i);
        y += s.yukseklik;
    }

    let dolgu = |(r, g, b): (u8, u8, u8)| Fill { paint: rgb::Color::new(r, g, b).into(), opacity: NormalizedF32::ONE, rule: Default::default() };
    let kutu = |s: &mut Surface, x: f32, y: f32, w: f32, h: f32, renk: (u8, u8, u8)| {
        if let Some(rect) = Rect::from_xywh(x, y, w, h) {
            let mut pb = PathBuilder::new();
            pb.push_rect(rect);
            if let Some(p) = pb.finish() {
                s.set_fill(Some(dolgu(renk)));
                s.draw_path(&p);
            }
        }
    };

    let mut belge = Document::new();
    belge.set_metadata(
        Metadata::new()
            .title(r.baslik.to_string())
            .creator(r.uygulama())
            .producer("MailSender".to_string())
            .language("tr".to_string()),
    );
    let sayfa_sayisi = sayfalar.len();
    let alt_sol = format!("{} · {}", r.uygulama(), r.baslik);
    for (si, sayfa) in sayfalar.iter().enumerate() {
        let ayar = PageSettings::from_wh(SAYFA_G, SAYFA_Y).ok_or_else(|| anyhow!("sayfa boyutu"))?;
        let mut p = belge.start_page_with(ayar);
        let mut s = p.surface();
        let mut y = KENAR;

        if si == 0 {
            let mut x = KENAR;
            if let Some(img) = &logo {
                let (lw, lh) = img.size();
                let h = 44.0;
                let w = h * lw as f32 / lh.max(1) as f32;
                if let Some(boy) = Size::from_wh(w, h) {
                    s.push_transform(&Transform::from_translate(KENAR, y));
                    s.draw_image(img.clone(), boy);
                    s.pop();
                    x += w + 12.0;
                }
            }
            s.set_fill(Some(dolgu(YAZI)));
            s.draw_text(Point::from_xy(x, y + 14.0), f_kalin.clone(), 14.0, r.baslik, false, TextDirection::Auto);
            s.set_fill(Some(dolgu(SOLUK)));
            let kurum = r.kurum_satiri();
            let mut ty = y + 28.0;
            if !kurum.is_empty() {
                s.draw_text(Point::from_xy(x, ty), f_normal.clone(), 8.5, &kurum, false, TextDirection::Auto);
                ty += 12.0;
            }
            let mut ozet = format!("Oluşturulma: {}   ·   Toplam {} kayıt", r.zaman, binlik(r.toplam));
            if let Some(n) = r.kirpildi_notu() {
                ozet.push_str(&format!("   ·   {n} Kayıtların tamamı Excel dosyasındadır."));
            }
            s.draw_text(Point::from_xy(x, ty), f_normal.clone(), 8.5, &ozet, false, TextDirection::Auto);
            kutu(&mut s, KENAR, y + ust_y - 10.0, alan, 1.0, LACIVERT);
            y += ust_y;
        }

        // Başlık satırı (her sayfada)
        kutu(&mut s, KENAR, y, alan, baslik_y, LACIVERT);
        s.set_fill(Some(dolgu((255, 255, 255))));
        for (c, satirlar_) in baslik_hucreleri.iter().enumerate() {
            for (li, metin) in satirlar_.iter().enumerate() {
                let by = y + DOLGU_Y + 1.0 + li as f32 * satir_y + boyut * 0.95;
                let x = if matches!(r.sutunlar[c].bicim, Bicim::Sayi | Bicim::Ondalik) {
                    x_konum[c] + genislikler[c] - DOLGU_X - kalin.genislik(metin, boyut)
                } else {
                    x_konum[c] + DOLGU_X
                };
                s.draw_text(Point::from_xy(x, by), f_kalin.clone(), boyut, metin, false, TextDirection::Auto);
            }
        }
        y += baslik_y;

        for (sira, &i) in sayfa.iter().enumerate() {
            let satir = &satirlar[i];
            if sira % 2 == 1 {
                kutu(&mut s, KENAR, y, alan, satir.yukseklik, ZEBRA);
            }
            kutu(&mut s, KENAR, y + satir.yukseklik - 0.5, alan, 0.5, CIZGI);
            s.set_fill(Some(dolgu(YAZI)));
            for (c, hucre) in satir.hucreler.iter().enumerate() {
                let sag = matches!(r.sutunlar[c].bicim, Bicim::Sayi | Bicim::Ondalik);
                for (li, metin) in hucre.iter().enumerate() {
                    if metin.is_empty() {
                        continue;
                    }
                    let by = y + DOLGU_Y + li as f32 * satir_y + boyut * 0.95;
                    let x = if sag {
                        x_konum[c] + genislikler[c] - DOLGU_X - normal.genislik(metin, boyut)
                    } else {
                        x_konum[c] + DOLGU_X
                    };
                    s.draw_text(Point::from_xy(x, by), f_normal.clone(), boyut, metin, false, TextDirection::Auto);
                }
            }
            y += satir.yukseklik;
        }

        // Alt bilgi
        let ay = SAYFA_Y - KENAR;
        s.set_fill(Some(dolgu(SOLUK)));
        let sol: String = alt_sol.chars().take(140).collect();
        s.draw_text(Point::from_xy(KENAR, ay), f_normal.clone(), 7.0, &sol, false, TextDirection::Auto);
        let sag = format!("Sayfa {} / {}", si + 1, sayfa_sayisi);
        let sw = normal.genislik(&sag, 7.0);
        s.draw_text(Point::from_xy(SAYFA_G - KENAR - sw, ay), f_normal.clone(), 7.0, &sag, false, TextDirection::Auto);

        s.finish();
        p.finish();
    }
    belge.finish().map_err(|e| anyhow!("PDF oluşturulamadı: {e:?}"))
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn yardimcilar() {
        assert_eq!(binlik(0), "0");
        assert_eq!(binlik(999), "999");
        assert_eq!(binlik(1250), "1.250");
        assert_eq!(binlik(1234567), "1.234.567");
        assert_eq!(dosya_adi("Günlük tahsis raporu / İl"), "Gunluk_tahsis_raporu_Il");
        assert_eq!(dosya_adi("///"), "liste");
        assert_eq!(tarih_coz("05.03.2026"), Some((2026, 3, 5, 0, 0)));
        assert_eq!(tarih_coz("05.03.2026 14:07"), Some((2026, 3, 5, 14, 7)));
        assert_eq!(tarih_coz("bozuk"), None);
        assert_eq!(sayi_tr("2300.25"), "2.300,25");
        assert_eq!(sayi_tr("-1234567.5"), "-1.234.567,5");
        assert_eq!(sayi_tr("1025"), "1.025");
        assert_eq!(sayi_tr("0.5"), "0,5");
        assert_eq!(sayi_tr("NaN"), "NaN");
        assert_eq!(sayi_tr("1e+20"), "1e+20");
        assert_eq!(goster(Bicim::Sayi, "123456"), "123456", "tamsayılar (ada, parsel, id) olduğu gibi");
        assert!(bolunmez("YR-2026/00060") && !bolunmez("Kontrol edildi") && !bolunmez(""));
    }

    #[test]
    fn satir_kaydirma() {
        let mut o = Olcu::yeni(YAZI_NORMAL).unwrap();
        let w = o.genislik("Çok uzun bir açıklama", 8.0);
        assert!(w > 50.0 && w < 120.0, "{w}");
        let s = o.sar("bir iki üç dört beş altı yedi sekiz dokuz on", 8.0, 40.0, 3);
        assert_eq!(s.len(), 3);
        assert!(s[2].ends_with('…'));
        for x in &s {
            assert!(o.genislik(x, 8.0) <= 40.0 + 0.01, "{x}");
        }
        let s = o.sar("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 8.0, 30.0, 10);
        assert!(s.len() > 1);
    }
}
