//! Brand logo and 24x24 Lucide-style SVG icons (parity with legacy UiIcons.cs).
//!
//! Icon SVGs are `'static` byte slices and tinted with iced's svg color filter, so no markup
//! is formatted or allocated per frame.

use iced::widget::svg;
use iced::{Color, Element, Length};

const BRAND_LOGO_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 42 42">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#262B34"/>
      <stop offset="100%" stop-color="#14171D"/>
    </linearGradient>
  </defs>
  <rect x="1" y="1" width="40" height="40" rx="10" fill="url(#bg)" stroke="#404856" stroke-width="1.2"/>
  <path d="M 10,30 A 14,14 0 1 1 26,8" fill="none" stroke="#0091FF" stroke-width="3" stroke-linecap="round"/>
  <path d="M 30,11 A 14,14 0 0 1 32,30" fill="none" stroke="#E2231A" stroke-width="3" stroke-linecap="round"/>
  <circle cx="21" cy="21" r="5.5" fill="#E2231A"/>
</svg>"##;

pub fn brand_logo<'a, Message: 'a>(size: f32) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(BRAND_LOGO_SVG))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    Dashboard,
    Memory,
    Cpu,
    Bolt,
    Sliders,
    Battery,
    Balance,
    Spark,
    Shield,
    Activity,
}

macro_rules! icon_svg {
    ($path:literal) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d=""##,
            $path,
            r##""/></svg>"##
        )
        .as_bytes()
    };
}

impl IconKind {
    fn svg_bytes(self) -> &'static [u8] {
        match self {
            Self::Dashboard => icon_svg!("M3,3 H10 V10 H3 Z M14,3 H21 V10 H14 Z M3,14 H10 V21 H3 Z M14,14 H21 V21 H14 Z"),
            Self::Memory => icon_svg!("M6,6 H18 V18 H6 Z M9,2 V6 M15,2 V6 M9,18 V22 M15,18 V22 M2,9 H6 M2,15 H6 M18,9 H22 M18,15 H22"),
            Self::Cpu => icon_svg!("M4,4 H20 V20 H4 Z M9,9 H15 V15 H9 Z M9,1 V4 M15,1 V4 M9,20 V23 M15,20 V23 M20,9 H23 M20,15 H23 M1,9 H4 M1,15 H4"),
            Self::Bolt => icon_svg!("M13,2 L3,14 H12 L11,22 L21,10 H12 Z"),
            Self::Sliders => icon_svg!("M4,21 V14 M4,10 V3 M12,21 V12 M12,8 V3 M20,21 V16 M20,12 V3 M1,14 H7 M9,8 H15 M17,16 H23"),
            Self::Battery => icon_svg!("M2,7 H18 V17 H2 Z M22,11 V13 M6,10 V14 M10,10 V14"),
            Self::Balance => icon_svg!("M12,3 V21 M3,7 L12,3 L21,7 M6,7 L3,14 A3,3 0 0 0 9,14 Z M18,7 L15,14 A3,3 0 0 0 21,14 Z"),
            Self::Spark => icon_svg!("M12,2 L14.5,9.5 L22,12 L14.5,14.5 L12,22 L9.5,14.5 L2,12 L9.5,9.5 Z"),
            Self::Shield => icon_svg!("M12,2 L20,5 V11 C20,16.5 16.5,20.5 12,22 C7.5,20.5 4,16.5 4,11 V5 Z M9,12 L11,14 L15,10"),
            Self::Activity => icon_svg!("M22,12 H18 L15,21 L9,3 L6,12 H2"),
        }
    }
}

pub fn icon<'a, Message: 'a>(kind: IconKind, color: Color, size: f32) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(kind.svg_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}
