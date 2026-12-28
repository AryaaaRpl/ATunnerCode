//! Brand logo and 24x24 Lucide-style SVG icons (parity with legacy UiIcons.cs).
//!
//! Icon SVGs are `'static` byte slices and tinted with iced's svg color filter, so no markup
//! is formatted or allocated per frame.

use iced::widget::svg;
use iced::{Color, Element, Length};

#[allow(dead_code)]
const BRAND_LOGO_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 42 42">
  <rect x="1.5" y="1.5" width="39" height="39" rx="10" fill="#14171D" stroke="#2E3440" stroke-width="1.3"/>
  <path d="M 12.16,29.84 A 12.5,12.5 0 1 1 31.83,14.75" fill="none" stroke="#0091FF" stroke-width="3.2" stroke-linecap="round"/>
  <path d="M 33.07,17.76 A 12.5,12.5 0 0 1 29.84,29.84" fill="none" stroke="#E2231A" stroke-width="3.2" stroke-linecap="round"/>
  <circle cx="21" cy="21" r="4.8" fill="#E2231A"/>
</svg>"##;

#[allow(dead_code)]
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
    Lock,
    TaskList,
    File,
    HardDrive,
    Folder,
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
            Self::Lock => icon_svg!("M5,11 H19 A2,2 0 0 1 21,13 V20 A2,2 0 0 1 19,22 H5 A2,2 0 0 1 3,20 V13 A2,2 0 0 1 5,11 Z M7,11 V7 A5,5 0 0 1 17,7 V11"),
            Self::TaskList => icon_svg!("M8,6 H21 M8,12 H21 M8,18 H21 M3,6 H3.01 M3,12 H3.01 M3,18 H3.01"),
            Self::File => icon_svg!("M14,2 H6 A2,2 0 0 0 4,4 V20 A2,2 0 0 0 6,22 H18 A2,2 0 0 0 20,20 V8 Z M14,2 V8 H20"),
            Self::HardDrive => icon_svg!("M2,14 H22 M5.45,5.11 L2,12 V18 A2,2 0 0 0 4,20 H20 A2,2 0 0 0 22,18 V12 L18.55,5.11 A2,2 0 0 0 16.76,4 H7.24 A2,2 0 0 0 5.45,5.11 Z M6,17 H6.01 M10,17 H10.01"),
            Self::Folder => icon_svg!("M22,19 A2,2 0 0 1 20,21 H4 A2,2 0 0 1 2,19 V5 A2,2 0 0 1 4,3 H9 L11,6 H20 A2,2 0 0 1 22,8 Z"),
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
