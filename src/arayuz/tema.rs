//! Görsel tema: renkler, yazı tipleri ve bileşen stilleri.
//!
//! Yerel pencerede CSS yoktur; iced'de her bileşenin görünümü burada
//! tanımlanan stil fonksiyonlarıyla (arka plan, kenarlık, köşe yuvarlaklığı,
//! gölge, yazı rengi) belirlenir.

use iced::{
    Background, Border, Color, Font, Shadow, Theme, Vector, color, font,
    theme::Palette,
    widget::{button, checkbox, container, pick_list, scrollable, text_editor, text_input, toggler},
};

pub const ZEMIN: Color = color!(0xF4F5F9);
pub const KART: Color = Color::WHITE;
pub const CIZGI: Color = color!(0xE4E7EC);
pub const CIZGI_KOYU: Color = color!(0xD0D5DD);
pub const METIN: Color = color!(0x101828);
pub const IKINCIL: Color = color!(0x475467);
pub const SOLUK: Color = color!(0x667085);
pub const YER_TUTUCU: Color = color!(0x98A2B3);
pub const ANA: Color = color!(0x4F46E5);
pub const ANA_KOYU: Color = color!(0x4338CA);
pub const ANA_ACIK: Color = color!(0xEEF2FF);
pub const ANA_SECIM: Color = color!(0xC7D2FE);
pub const YAN: Color = color!(0x1C1A47);
pub const YAN_SECILI: Color = color!(0x2F2B6E);
pub const YAN_UZERINDE: Color = color!(0x26235A);
pub const YAN_METIN: Color = color!(0xB9BEF5);
pub const BASARI: Color = color!(0x12B76A);
pub const BASARI_ACIK: Color = color!(0xECFDF3);
pub const BASARI_KOYU: Color = color!(0x027A48);
pub const UYARI: Color = color!(0xF79009);
pub const UYARI_ACIK: Color = color!(0xFFFAEB);
pub const UYARI_KOYU: Color = color!(0xB54708);
pub const HATA: Color = color!(0xF04438);
pub const HATA_ACIK: Color = color!(0xFEF3F2);
pub const HATA_KOYU: Color = color!(0xB42318);

pub const YAZI: Font = Font::with_name("Segoe UI");
pub const KALIN: Font = Font { weight: font::Weight::Semibold, ..YAZI };
pub const MONO: Font = Font::with_name("Consolas");

pub fn tema() -> Theme {
    Theme::custom(
        "MailSender",
        Palette { background: ZEMIN, text: METIN, primary: ANA, success: BASARI, warning: UYARI, danger: HATA },
    )
}

fn kenar(renk: Color, kalinlik: f32, yaricap: f32) -> Border {
    Border { color: renk, width: kalinlik, radius: yaricap.into() }
}

/// Gölge. Yazılımla çizimde (tiny-skia) kısmi yeniden çizimlerde gölgeler
/// üst üste binip kartları koyulaştırdığı için sadece üst katmanlarda
/// (bildirim, onay penceresi, ipucu) kullanılır; diğer yerlerde düz kenarlık.
fn golge(saydamlik: f32, y: f32, bulaniklik: f32) -> Shadow {
    Shadow { color: Color { a: saydamlik, ..Color::BLACK }, offset: Vector::new(0.0, y), blur_radius: bulaniklik }
}

fn golgesiz(_: f32, _: f32, _: f32) -> Shadow {
    Shadow::default()
}

// ---------- Kaplar ----------

pub fn kart(_: &Theme) -> container::Style {
    container::Style {
        background: Some(KART.into()),
        border: kenar(CIZGI, 1.0, 12.0),
        shadow: golgesiz(0.04, 1.0, 3.0),
        ..container::Style::default()
    }
}

// ---------- Mail önizlemesi (mail şablonuyla aynı renkler) ----------

pub const MAIL_LACIVERT: Color = color!(0x0B2545);
pub const MAIL_SIYAH: Color = Color::BLACK;

pub fn mail_cerceve(_: &Theme) -> container::Style {
    container::Style { background: Some(Color::WHITE.into()), border: kenar(color!(0xD4D4D4), 1.0, 0.0), ..Default::default() }
}

/// Üst bilgi ile mesaj arasındaki ince gri çizgi.
pub fn mail_cizgi(_: &Theme) -> container::Style {
    container::Style { background: Some(color!(0xD4D4D4).into()), ..Default::default() }
}

pub fn mail_alt(_: &Theme) -> container::Style {
    container::Style { background: Some(MAIL_LACIVERT.into()), border: Border { radius: 0.0.into(), ..Default::default() }, ..Default::default() }
}

pub fn mail_tablo_basi(_: &Theme) -> container::Style {
    container::Style { background: Some(MAIL_LACIVERT.into()), border: Border { radius: 2.0.into(), ..Default::default() }, ..Default::default() }
}

pub fn mail_tablo_satiri(_: &Theme) -> container::Style {
    container::Style { background: Some(color!(0xEEEEEE).into()), border: Border { radius: 2.0.into(), ..Default::default() }, ..Default::default() }
}

/// Kart içindeki gri zeminli kutu (logo önizlemesi).
pub fn kart_ici(_: &Theme) -> container::Style {
    container::Style {
        background: Some(ZEMIN.into()),
        border: Border { color: CIZGI, width: 1.0, radius: 8.0.into() },
        ..Default::default()
    }
}

pub fn yan_panel(_: &Theme) -> container::Style {
    container::Style { background: Some(YAN.into()), text_color: Some(Color::WHITE), ..container::Style::default() }
}

pub fn ust_serit(_: &Theme) -> container::Style {
    container::Style {
        background: Some(KART.into()),
        border: Border { color: CIZGI, width: 0.0, radius: 0.0.into() },
        shadow: golgesiz(0.05, 1.0, 2.0),
        ..container::Style::default()
    }
}

pub fn ipucu_kutusu(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color!(0x101828).into()),
        text_color: Some(Color::WHITE),
        border: kenar(color!(0x101828), 0.0, 8.0),
        shadow: golge(0.18, 4.0, 12.0),
        ..container::Style::default()
    }
}

pub fn soru_isareti(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color!(0xF2F4F7).into()),
        text_color: Some(SOLUK),
        border: kenar(CIZGI_KOYU, 1.0, 8.0),
        ..container::Style::default()
    }
}

pub fn segment_yolu(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color!(0xF2F4F7).into()),
        border: kenar(CIZGI, 1.0, 10.0),
        ..container::Style::default()
    }
}

/// Renkli bilgi şeridi (başarı/uyarı/hata/bilgi).
pub fn serit(tur: Tur) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let (zemin, kenarlik, yazi) = tur.renkler();
        container::Style {
            background: Some(zemin.into()),
            text_color: Some(yazi),
            border: kenar(kenarlik, 1.0, 10.0),
            ..container::Style::default()
        }
    }
}

pub fn bildirim(tur: Tur) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let (_, kenarlik, _) = tur.renkler();
        container::Style {
            background: Some(color!(0x101828).into()),
            text_color: Some(Color::WHITE),
            border: Border { color: kenarlik, width: 0.0, radius: 10.0.into() },
            shadow: golge(0.25, 8.0, 24.0),
            ..container::Style::default()
        }
    }
}

pub fn rozet(tur: Tur) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let (zemin, _, yazi) = tur.renkler();
        container::Style {
            background: Some(zemin.into()),
            text_color: Some(yazi),
            border: kenar(zemin, 0.0, 999.0),
            ..container::Style::default()
        }
    }
}

/// Adım göstergesindeki bir adımın durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdimDurumu {
    Gecti,
    Simdiki,
    Sonra,
}

/// Adım göstergesindeki numaralı daire.
pub fn adim_dairesi(d: AdimDurumu) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let (zemin, kenarlik, yazi) = match d {
            AdimDurumu::Gecti => (BASARI, BASARI, Color::WHITE),
            AdimDurumu::Simdiki => (ANA, ANA, Color::WHITE),
            AdimDurumu::Sonra => (KART, CIZGI_KOYU, SOLUK),
        };
        container::Style { background: Some(zemin.into()), text_color: Some(yazi), border: kenar(kenarlik, 1.5, 13.0), ..container::Style::default() }
    }
}

/// Adımları birleştiren çizgi; geçilen adımlarda yeşil.
pub fn adim_cizgisi(gecti: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(if gecti { BASARI } else { CIZGI_KOYU }.into()), ..container::Style::default() }
}

/// Sihirbazın alt düğme şeridi.
pub fn alt_serit(_: &Theme) -> container::Style {
    container::Style {
        background: Some(KART.into()),
        border: Border { color: CIZGI, width: 1.0, radius: 0.0.into() },
        ..container::Style::default()
    }
}

pub fn karartma(_: &Theme) -> container::Style {
    container::Style { background: Some(Color { a: 0.45, ..color!(0x0C111D) }.into()), ..container::Style::default() }
}

pub fn modal(_: &Theme) -> container::Style {
    container::Style {
        background: Some(KART.into()),
        border: kenar(CIZGI, 1.0, 14.0),
        shadow: Shadow::default(),
        ..container::Style::default()
    }
}

pub fn ayrac(_: &Theme) -> container::Style {
    container::Style { background: Some(CIZGI.into()), ..container::Style::default() }
}

pub fn liste_satiri(secili: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, d| {
        let zemin = if secili {
            ANA_ACIK
        } else if matches!(d, button::Status::Hovered) {
            color!(0xF9FAFB)
        } else {
            KART
        };
        button::Style {
            background: Some(zemin.into()),
            text_color: METIN,
            border: kenar(if secili { ANA_SECIM } else { CIZGI }, 1.0, 10.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tur {
    Bilgi,
    Basari,
    Uyari,
    Hata,
    Notr,
}

impl Tur {
    /// (zemin, kenarlık, yazı)
    pub fn renkler(self) -> (Color, Color, Color) {
        match self {
            Tur::Bilgi => (ANA_ACIK, ANA_SECIM, ANA_KOYU),
            Tur::Basari => (BASARI_ACIK, color!(0xABEFC6), BASARI_KOYU),
            Tur::Uyari => (UYARI_ACIK, color!(0xFEDF89), UYARI_KOYU),
            Tur::Hata => (HATA_ACIK, color!(0xFECDCA), HATA_KOYU),
            Tur::Notr => (color!(0xF2F4F7), CIZGI, IKINCIL),
        }
    }

    pub fn nokta(self) -> Color {
        match self {
            Tur::Bilgi => ANA,
            Tur::Basari => BASARI,
            Tur::Uyari => UYARI,
            Tur::Hata => HATA,
            Tur::Notr => YER_TUTUCU,
        }
    }
}

// ---------- Düğmeler ----------

pub fn ana_dugme(_: &Theme, d: button::Status) -> button::Style {
    let zemin = match d {
        button::Status::Hovered | button::Status::Pressed => ANA_KOYU,
        button::Status::Disabled => ANA_SECIM,
        button::Status::Active => ANA,
    };
    button::Style {
        background: Some(zemin.into()),
        text_color: Color::WHITE,
        border: kenar(zemin, 0.0, 8.0),
        shadow: if matches!(d, button::Status::Disabled) { Shadow::default() } else { golgesiz(0.08, 1.0, 2.0) },
        snap: true,
    }
}

pub fn ikincil_dugme(_: &Theme, d: button::Status) -> button::Style {
    let zemin = match d {
        button::Status::Hovered | button::Status::Pressed => color!(0xF9FAFB),
        _ => KART,
    };
    button::Style {
        background: Some(zemin.into()),
        text_color: if matches!(d, button::Status::Disabled) { YER_TUTUCU } else { IKINCIL },
        border: kenar(CIZGI_KOYU, 1.0, 8.0),
        shadow: golgesiz(0.04, 1.0, 2.0),
        snap: true,
    }
}

pub fn metin_dugme(_: &Theme, d: button::Status) -> button::Style {
    button::Style {
        background: matches!(d, button::Status::Hovered | button::Status::Pressed).then(|| Background::from(ANA_ACIK)),
        text_color: if matches!(d, button::Status::Disabled) { YER_TUTUCU } else { ANA },
        border: kenar(Color::TRANSPARENT, 0.0, 8.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn tehlike_dugme(_: &Theme, d: button::Status) -> button::Style {
    button::Style {
        background: matches!(d, button::Status::Hovered | button::Status::Pressed).then(|| Background::from(HATA_ACIK)),
        text_color: HATA_KOYU,
        border: kenar(Color::TRANSPARENT, 0.0, 8.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn tehlike_dolu(_: &Theme, d: button::Status) -> button::Style {
    let zemin = if matches!(d, button::Status::Hovered | button::Status::Pressed) { HATA_KOYU } else { HATA };
    button::Style {
        background: Some(zemin.into()),
        text_color: Color::WHITE,
        border: kenar(zemin, 0.0, 8.0),
        shadow: golgesiz(0.08, 1.0, 2.0),
        snap: true,
    }
}

pub fn ikon_dugme(_: &Theme, d: button::Status) -> button::Style {
    button::Style {
        background: matches!(d, button::Status::Hovered | button::Status::Pressed)
            .then(|| Background::from(color!(0xF2F4F7))),
        text_color: SOLUK,
        border: kenar(Color::TRANSPARENT, 0.0, 6.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn menu_ogesi(secili: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, d| {
        let zemin = if secili {
            Some(YAN_SECILI.into())
        } else if matches!(d, button::Status::Hovered | button::Status::Pressed) {
            Some(YAN_UZERINDE.into())
        } else {
            None
        };
        button::Style {
            background: zemin,
            text_color: if secili { Color::WHITE } else { YAN_METIN },
            border: kenar(Color::TRANSPARENT, 0.0, 8.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn segment(secili: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, d| {
        let zemin = if secili {
            Some(KART.into())
        } else if matches!(d, button::Status::Hovered) {
            Some(color!(0xEAECF0).into())
        } else {
            None
        };
        button::Style {
            background: zemin,
            text_color: if secili { METIN } else { SOLUK },
            border: kenar(if secili { CIZGI } else { Color::TRANSPARENT }, if secili { 1.0 } else { 0.0 }, 8.0),
            shadow: if secili { golgesiz(0.08, 1.0, 3.0) } else { Shadow::default() },
            snap: true,
        }
    }
}

pub fn cip(secili: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, d| {
        let (zemin, kenarlik, yazi) = if secili {
            (ANA_ACIK, ANA_SECIM, ANA_KOYU)
        } else if matches!(d, button::Status::Hovered) {
            (color!(0xF9FAFB), CIZGI_KOYU, IKINCIL)
        } else {
            (KART, CIZGI, IKINCIL)
        };
        button::Style {
            background: Some(zemin.into()),
            text_color: yazi,
            border: kenar(kenarlik, 1.0, 999.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

// ---------- Girdiler ----------

pub fn girdi(_: &Theme, d: text_input::Status) -> text_input::Style {
    let (zemin, kenarlik) = match d {
        text_input::Status::Focused { .. } => (KART, ANA),
        text_input::Status::Hovered => (KART, color!(0x98A2B3)),
        text_input::Status::Disabled => (color!(0xF9FAFB), CIZGI),
        text_input::Status::Active => (KART, CIZGI_KOYU),
    };
    text_input::Style {
        background: zemin.into(),
        border: kenar(kenarlik, 1.0, 8.0),
        icon: SOLUK,
        placeholder: YER_TUTUCU,
        value: METIN,
        selection: ANA_SECIM,
    }
}

pub fn editor(_: &Theme, d: text_editor::Status) -> text_editor::Style {
    let kenarlik = match d {
        text_editor::Status::Focused { .. } => ANA,
        text_editor::Status::Hovered => color!(0x98A2B3),
        _ => CIZGI_KOYU,
    };
    text_editor::Style {
        background: KART.into(),
        border: kenar(kenarlik, 1.0, 8.0),
        placeholder: YER_TUTUCU,
        value: METIN,
        selection: ANA_SECIM,
    }
}

pub fn secim(_: &Theme, d: pick_list::Status) -> pick_list::Style {
    let kenarlik = match d {
        pick_list::Status::Opened { .. } => ANA,
        pick_list::Status::Hovered => color!(0x98A2B3),
        pick_list::Status::Active => CIZGI_KOYU,
    };
    pick_list::Style {
        text_color: METIN,
        placeholder_color: YER_TUTUCU,
        handle_color: SOLUK,
        background: KART.into(),
        border: kenar(kenarlik, 1.0, 8.0),
    }
}

pub fn onay_kutusu(t: &Theme, d: checkbox::Status) -> checkbox::Style {
    let mut s = checkbox::primary(t, d);
    s.border.radius = 4.0.into();
    if let checkbox::Status::Active { is_checked: false } | checkbox::Status::Hovered { is_checked: false } = d {
        s.border.color = CIZGI_KOYU;
        s.background = KART.into();
    }
    s.text_color = Some(METIN);
    s
}

pub fn anahtar(t: &Theme, d: toggler::Status) -> toggler::Style {
    toggler::default(t, d)
}

pub fn kaydirma(t: &Theme, d: scrollable::Status) -> scrollable::Style {
    let mut s = scrollable::default(t, d);
    s.vertical_rail.background = None;
    s.vertical_rail.border = kenar(Color::TRANSPARENT, 0.0, 4.0);
    s.vertical_rail.scroller.border = kenar(Color::TRANSPARENT, 0.0, 4.0);
    s
}
