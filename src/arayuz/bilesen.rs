//! Ortak arayüz parçaları: kart, "?" ipuçlu etiket, segment seçici, çip,
//! ikonlu düğme, durum şeridi, rozet.

use iced::{
    Alignment::Center,
    Color, Element,
    Length::{Fill, Shrink},
    Padding,
    widget::{Space, button, column, container, row, svg, text, tooltip},
};

use super::tema::{self, KALIN, Tur};

pub type Oge<'a, M> = Element<'a, M>;

pub fn ikon<'a, M: 'a>(veri: &'static [u8], boyut: f32, renk: Color) -> Oge<'a, M> {
    svg(svg::Handle::from_memory(veri))
        .width(boyut)
        .height(boyut)
        .style(move |_, _| svg::Style { color: Some(renk) })
        .into()
}

/// Üzerine gelince açıklama gösteren küçük "?" işareti.
pub fn soru<'a, M: 'a>(ipucu: &'a str) -> Oge<'a, M> {
    tooltip(
        container(text("?").size(11).font(KALIN)).width(16).height(16).center_x(16).center_y(16).style(tema::soru_isareti),
        container(text(ipucu).size(13).line_height(1.4)).padding([8, 11]).max_width(320).style(tema::ipucu_kutusu),
        tooltip::Position::Top,
    )
    .gap(6)
    .into()
}

/// Alan etiketi; ipucu varsa sağında "?".
pub fn etiket<'a, M: 'a>(baslik: &'a str, ipucu: Option<&'a str>) -> Oge<'a, M> {
    let mut r = row![text(baslik).size(13).font(KALIN).color(tema::METIN)].spacing(6).align_y(Center);
    if let Some(i) = ipucu {
        r = r.push(soru(i));
    }
    r.into()
}

/// Etiket + giriş bileşeni.
pub fn alan<'a, M: 'a>(baslik: &'a str, ipucu: Option<&'a str>, icerik: impl Into<Oge<'a, M>>) -> Oge<'a, M> {
    column![etiket(baslik, ipucu), icerik.into()].spacing(6).width(Fill).into()
}

/// Başlıklı kart. `sag`: başlığın sağındaki küçük öğe (rozet, düğme).
pub fn kart<'a, M: 'a>(baslik: &'a str, aciklama: Option<&'a str>, sag: Option<Oge<'a, M>>, icerik: impl Into<Oge<'a, M>>) -> Oge<'a, M> {
    let mut ust = column![text(baslik).size(15).font(KALIN).color(tema::METIN)].spacing(2);
    if let Some(a) = aciklama {
        ust = ust.push(text(a).size(13).color(tema::SOLUK));
    }
    let mut bas = row![ust.width(Fill)].align_y(Center).spacing(12);
    if let Some(s) = sag {
        bas = bas.push(s);
    }
    container(column![bas, icerik.into()].spacing(16)).padding(20).width(Fill).style(tema::kart).into()
}

/// Seçeneklerden birini seçtiren, iOS tarzı segment.
pub fn segment<'a, M: Clone + 'a, T: Copy + PartialEq + 'a>(
    secenekler: &[(T, &'a str)],
    secili: T,
    mesaj: impl Fn(T) -> M + 'a,
) -> Oge<'a, M> {
    let mut r = row![].spacing(2);
    for &(deger, ad) in secenekler {
        let s = deger == secili;
        r = r.push(
            button(text(ad).size(13).font(if s { KALIN } else { tema::YAZI }).width(Fill).center())
                .padding([7, 14])
                .width(Fill)
                .style(tema::segment(s))
                .on_press(mesaj(deger)),
        );
    }
    container(r).padding(3).style(tema::segment_yolu).into()
}

pub fn cip<'a, M: Clone + 'a>(yazi: impl text::IntoFragment<'a>, secili: bool, mesaj: M) -> Oge<'a, M> {
    button(text(yazi).size(12).font(if secili { KALIN } else { tema::YAZI }))
        .padding([4, 11])
        .style(tema::cip(secili))
        .on_press(mesaj)
        .into()
}

pub fn ana_dugme<'a, M: Clone + 'a>(yazi: &'a str, simge: Option<&'static [u8]>, mesaj: Option<M>) -> Oge<'a, M> {
    dugme(yazi, simge, mesaj, tema::ana_dugme, Color::WHITE)
}

pub fn ikincil_dugme<'a, M: Clone + 'a>(yazi: &'a str, simge: Option<&'static [u8]>, mesaj: Option<M>) -> Oge<'a, M> {
    dugme(yazi, simge, mesaj, tema::ikincil_dugme, tema::IKINCIL)
}

pub fn metin_dugme<'a, M: Clone + 'a>(yazi: &'a str, simge: Option<&'static [u8]>, mesaj: Option<M>) -> Oge<'a, M> {
    dugme(yazi, simge, mesaj, tema::metin_dugme, tema::ANA)
}

pub fn tehlike_dugme<'a, M: Clone + 'a>(yazi: &'a str, simge: Option<&'static [u8]>, mesaj: Option<M>) -> Oge<'a, M> {
    dugme(yazi, simge, mesaj, tema::tehlike_dugme, tema::HATA_KOYU)
}

fn dugme<'a, M: Clone + 'a>(
    yazi: &'a str,
    simge: Option<&'static [u8]>,
    mesaj: Option<M>,
    stil: fn(&iced::Theme, button::Status) -> button::Style,
    simge_rengi: Color,
) -> Oge<'a, M> {
    let mut r = row![].spacing(7).align_y(Center);
    if let Some(s) = simge {
        r = r.push(ikon(s, 16.0, if mesaj.is_some() { simge_rengi } else { tema::YER_TUTUCU }));
    }
    r = r.push(text(yazi).size(13).font(KALIN));
    button(r).padding([8, 14]).style(stil).on_press_maybe(mesaj).into()
}

/// Sadece ikondan oluşan küçük düğme (sil, yukarı, aşağı).
pub fn ikon_dugme<'a, M: Clone + 'a>(simge: &'static [u8], ipucu: &'a str, mesaj: Option<M>) -> Oge<'a, M> {
    let renk = if mesaj.is_some() { tema::SOLUK } else { tema::CIZGI_KOYU };
    tooltip(
        button(ikon(simge, 16.0, renk)).padding(6).style(tema::ikon_dugme).on_press_maybe(mesaj),
        container(text(ipucu).size(12)).padding([5, 8]).style(tema::ipucu_kutusu),
        tooltip::Position::Top,
    )
    .gap(4)
    .into()
}

/// Adım göstergesi: numaralı daireler ve aralarında çizgi. Geçilen adımlar
/// yeşil ve onay işaretli, bulunulan adım vurgulu. `en_ileri`ye kadar olan
/// adımlara tıklanarak gidilebilir.
pub fn adimlar<'a, M: Clone + 'a>(adlar: &[&'a str], simdiki: usize, en_ileri: usize, git: impl Fn(usize) -> M) -> Oge<'a, M> {
    use tema::AdimDurumu as D;
    let mut r = row![].spacing(10).align_y(Center).width(Fill);
    for (i, ad) in adlar.iter().enumerate() {
        let durum = match i.cmp(&simdiki) {
            std::cmp::Ordering::Less => D::Gecti,
            std::cmp::Ordering::Equal => D::Simdiki,
            std::cmp::Ordering::Greater => D::Sonra,
        };
        if i > 0 {
            r = r.push(container(Space::new().width(Fill).height(2)).width(Fill).style(tema::adim_cizgisi(i <= simdiki)));
        }
        let ic: Oge<'a, M> = if durum == D::Gecti {
            ikon(super::ikon::ONAY, 14.0, Color::WHITE)
        } else {
            text((i + 1).to_string()).size(12).font(KALIN).into()
        };
        let daire = container(ic).width(26).height(26).center_x(26).center_y(26).style(tema::adim_dairesi(durum));
        let yazi = text(*ad)
            .size(13)
            .font(if durum == D::Simdiki { KALIN } else { tema::YAZI })
            .color(if durum == D::Sonra { tema::SOLUK } else { tema::METIN })
            .wrapping(text::Wrapping::None);
        let gidilir = i != simdiki && i <= en_ileri;
        r = r.push(
            button(row![daire, yazi].spacing(8).align_y(Center))
                .padding([4, 6])
                .style(tema::ikon_dugme)
                .on_press_maybe(gidilir.then(|| git(i))),
        );
    }
    r.into()
}

/// Renkli bilgi şeridi.
pub fn serit<'a, M: 'a>(tur: Tur, metin: impl text::IntoFragment<'a>) -> Oge<'a, M> {
    let simge = match tur {
        Tur::Basari => super::ikon::ONAY,
        Tur::Hata | Tur::Uyari => super::ikon::UYARI,
        _ => super::ikon::BILGI,
    };
    let (_, _, yazi) = tur.renkler();
    container(row![ikon(simge, 16.0, yazi), text(metin).size(13).width(Fill)].spacing(10).align_y(Center))
        .padding([10, 14])
        .width(Fill)
        .style(tema::serit(tur))
        .into()
}

/// Küçük yuvarlak etiket (ör. "Pasif", "Rapor").
pub fn rozet<'a, M: 'a>(tur: Tur, metin: impl text::IntoFragment<'a>) -> Oge<'a, M> {
    container(text(metin).size(11).font(KALIN)).padding([2, 9]).style(tema::rozet(tur)).into()
}

/// Durum noktası.
pub fn nokta<'a, M: 'a>(renk: Color) -> Oge<'a, M> {
    container(Space::new().width(8).height(8))
        .style(move |_| container::Style {
            background: Some(renk.into()),
            border: iced::Border { radius: 4.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

pub fn ayrac<'a, M: 'a>() -> Oge<'a, M> {
    container(Space::new().width(Fill).height(1)).style(tema::ayrac).into()
}

pub fn yatay_bosluk<'a, M: 'a>() -> Oge<'a, M> {
    Space::new().width(Fill).height(Shrink).into()
}

pub fn bosluk<'a, M: 'a>(y: f32) -> Oge<'a, M> {
    Space::new().width(Shrink).height(y).into()
}

pub fn ic_bosluk(ust: f32, sag: f32, alt: f32, sol: f32) -> Padding {
    Padding { top: ust, right: sag, bottom: alt, left: sol }
}

/// Soluk açıklama metni.
pub fn aciklama<'a, M: 'a>(metin: impl text::IntoFragment<'a>) -> Oge<'a, M> {
    text(metin).size(12).color(tema::SOLUK).into()
}
