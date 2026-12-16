//! Basit çizgi ikonlar (24x24 SVG). Renkleri stilde verilir.

macro_rules! svg {
    ($icerik:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"#,
            $icerik,
            "</svg>"
        )
        .as_bytes()
    };
}

pub const KURALLAR: &[u8] = svg!(r#"<path d="M9 6h11M9 12h11M9 18h11"/><path d="M4 6l1 1 2-2M4 12l1 1 2-2M4 18l1 1 2-2"/>"#);
pub const VERITABANI: &[u8] = svg!(r#"<ellipse cx="12" cy="5.5" rx="7.5" ry="3"/><path d="M4.5 5.5v13c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3v-13"/><path d="M4.5 12c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3"/>"#);
pub const EPOSTA: &[u8] = svg!(r#"<rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M4 7l8 6 8-6"/>"#);
pub const KURUM: &[u8] = svg!(r#"<path d="M3 21h18"/><path d="M5 21V9l7-5 7 5v12"/><path d="M9 21v-6h6v6"/><path d="M9 11h.01M15 11h.01"/>"#);
pub const SERVIS: &[u8] = svg!(r#"<path d="M12 3v8"/><path d="M6.4 6.6a8 8 0 1 0 11.2 0"/>"#);
pub const GECMIS: &[u8] = svg!(r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>"#);
pub const ARTI: &[u8] = svg!(r#"<path d="M12 5v14M5 12h14"/>"#);
pub const SIL: &[u8] = svg!(r#"<path d="M4 7h16M10 11v6M14 11v6"/><path d="M6 7l1 12.5A2 2 0 0 0 9 21h6a2 2 0 0 0 2-1.5L18 7"/><path d="M9 7V4.5A1.5 1.5 0 0 1 10.5 3h3A1.5 1.5 0 0 1 15 4.5V7"/>"#);
pub const KAPAT: &[u8] = svg!(r#"<path d="M6 6l12 12M18 6L6 18"/>"#);
pub const YUKARI: &[u8] = svg!(r#"<path d="M6 15l6-6 6 6"/>"#);
pub const ASAGI: &[u8] = svg!(r#"<path d="M6 9l6 6 6-6"/>"#);
pub const ONAY: &[u8] = svg!(r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#);
pub const UYARI: &[u8] = svg!(r#"<path d="M12 4l9 16H3z"/><path d="M12 10v4M12 17h.01"/>"#);
pub const BILGI: &[u8] = svg!(r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>"#);
pub const GONDER: &[u8] = svg!(r#"<path d="M21 3L10 14"/><path d="M21 3l-7 18-4-7-7-4z"/>"#);
pub const ARA: &[u8] = svg!(r#"<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.2-4.2"/>"#);
pub const KURULUM: &[u8] = svg!(r#"<path d="M5 21V4"/><path d="M5 4h12l-2.5 4.5L17 13H5"/>"#);
pub const KLASOR: &[u8] = svg!(r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#);
