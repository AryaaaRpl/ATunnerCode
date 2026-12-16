//! Clean Slate Dark palette & Iced widget styles (parity with legacy ModernTheme.cs + §7.3).

use iced::border::Radius;
use iced::theme::Palette;
use iced::widget::{
    button, container, pick_list, scrollable, slider, text_input, toggler,
};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

// Clean Slate Modern Dark Palette (§7.3)
pub const BG_CANVAS: Color = Color::from_rgb(0x11 as f32 / 255.0, 0x15 as f32 / 255.0, 0x1C as f32 / 255.0);
pub const BG_SIDEBAR: Color = Color::from_rgb(0x15 as f32 / 255.0, 0x1B as f32 / 255.0, 0x24 as f32 / 255.0);
pub const BG_CARD: Color = Color::from_rgb(0x19 as f32 / 255.0, 0x20 as f32 / 255.0, 0x2B as f32 / 255.0);
pub const BG_CARD_ELEVATED: Color = Color::from_rgb(0x22 as f32 / 255.0, 0x2B as f32 / 255.0, 0x3A as f32 / 255.0);
pub const BG_INPUT: Color = Color::from_rgb(0x10 as f32 / 255.0, 0x14 as f32 / 255.0, 0x1B as f32 / 255.0);
pub const BG_CHART: Color = Color::from_rgb(0x07 as f32 / 255.0, 0x0B as f32 / 255.0, 0x10 as f32 / 255.0);
pub const BG_TOAST: Color = Color::from_rgb(0x17 as f32 / 255.0, 0x1B as f32 / 255.0, 0x22 as f32 / 255.0);

pub const BORDER_SUBTLE: Color = Color::from_rgb(0x27 as f32 / 255.0, 0x31 as f32 / 255.0, 0x42 as f32 / 255.0);
pub const BORDER_HOVER: Color = Color::from_rgb(0x3B as f32 / 255.0, 0x49 as f32 / 255.0, 0x61 as f32 / 255.0);
pub const BORDER_CHART: Color = Color::from_rgb(0x24 as f32 / 255.0, 0x38 as f32 / 255.0, 0x4A as f32 / 255.0);

pub const TEXT_PRIMARY: Color = Color::from_rgb(0xF8 as f32 / 255.0, 0xFA as f32 / 255.0, 0xFC as f32 / 255.0);
pub const TEXT_SECONDARY: Color = Color::from_rgb(0x94 as f32 / 255.0, 0xA3 as f32 / 255.0, 0xB8 as f32 / 255.0);
pub const TEXT_MUTED: Color = Color::from_rgb(0x64 as f32 / 255.0, 0x74 as f32 / 255.0, 0x8B as f32 / 255.0);

pub const ACCENT_VOLT: Color = Color::from_rgb(0x3B as f32 / 255.0, 0x82 as f32 / 255.0, 0xF6 as f32 / 255.0);
pub const ACCENT_BLUE: Color = Color::from_rgb(0x38 as f32 / 255.0, 0xBD as f32 / 255.0, 0xF8 as f32 / 255.0);
pub const ACCENT_GREEN: Color = Color::from_rgb(0x10 as f32 / 255.0, 0xB9 as f32 / 255.0, 0x81 as f32 / 255.0);
pub const ACCENT_AMBER: Color = Color::from_rgb(0xF5 as f32 / 255.0, 0x9E as f32 / 255.0, 0x0B as f32 / 255.0);
pub const ACCENT_RED: Color = Color::from_rgb(0xF4 as f32 / 255.0, 0x3F as f32 / 255.0, 0x5E as f32 / 255.0);

pub const LIVE_PILL_BG: Color = Color::from_rgb(0x0F as f32 / 255.0, 0x24 as f32 / 255.0, 0x1B as f32 / 255.0);
pub const LIVE_PILL_BORDER: Color = Color::from_rgb(0x1D as f32 / 255.0, 0x4D as f32 / 255.0, 0x37 as f32 / 255.0);

pub const UPDATE_BANNER_BG: Color = Color::from_rgb(0x10 as f32 / 255.0, 0x22 as f32 / 255.0, 0x2E as f32 / 255.0);
pub const PROGRESS_BG: Color = Color::from_rgb(0x15 as f32 / 255.0, 0x20 as f32 / 255.0, 0x2E as f32 / 255.0);
pub const PROGRESS_BORDER: Color = Color::from_rgb(0x23 as f32 / 255.0, 0x3E as f32 / 255.0, 0x61 as f32 / 255.0);

pub fn app_theme() -> Theme {
    Theme::custom(
        "ATunnerCode Clean Slate Dark".to_string(),
        Palette {
            background: BG_CANVAS,
            text: TEXT_PRIMARY,
            primary: ACCENT_VOLT,
            success: ACCENT_GREEN,
            warning: ACCENT_AMBER,
            danger: ACCENT_RED,
        },
    )
}

pub fn canvas_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CANVAS)),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        ..Default::default()
    }
}

pub fn topbar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        ..Default::default()
    }
}

pub fn card_highlighted_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(BG_CARD)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: accent,
            width: 1.6,
            radius: Radius::from(10.0),
        },
        ..Default::default()
    }
}

pub fn card_elevated_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD_ELEVATED)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_HOVER,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

pub fn inset_box_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_INPUT)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(8.0),
        },
        ..Default::default()
    }
}

pub fn chip_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        text_color: Some(TEXT_SECONDARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(6.0),
        },
        ..Default::default()
    }
}

pub fn live_pill_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(LIVE_PILL_BG)),
        text_color: Some(ACCENT_GREEN),
        border: Border {
            color: LIVE_PILL_BORDER,
            width: 1.0,
            radius: Radius::from(12.0),
        },
        ..Default::default()
    }
}

pub fn notice_style(bg: Color, border: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: border,
            width: 1.0,
            radius: Radius::from(8.0),
        },
        ..Default::default()
    }
}

pub fn divider_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color {
            a: 0.6,
            ..BORDER_SUBTLE
        })),
        ..Default::default()
    }
}

pub fn track_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_INPUT)),
        border: Border {
            radius: Radius::from(3.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn fill_bar_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(color)),
        border: Border {
            radius: Radius::from(3.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn modal_backdrop_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.02, 0.03, 0.05, 0.78))),
        ..Default::default()
    }
}

pub fn toast_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_TOAST)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_HOVER,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        ..Default::default()
    }
}

pub fn accent_button(bg: Color, border: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (eff_bg, eff_border, text_color) = match status {
            button::Status::Active => (bg, border, TEXT_PRIMARY),
            button::Status::Hovered => (lighten(bg, 0.07), BORDER_HOVER, TEXT_PRIMARY),
            button::Status::Pressed => (darken(bg, 0.12), ACCENT_VOLT, TEXT_PRIMARY),
            button::Status::Disabled => (
                Color { a: 0.45, ..bg },
                Color { a: 0.45, ..border },
                TEXT_MUTED,
            ),
        };
        button::Style {
            background: Some(Background::Color(eff_bg)),
            text_color,
            border: Border {
                color: eff_border,
                width: 1.0,
                radius: Radius::from(7.0),
            },
            ..Default::default()
        }
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    accent_button(BG_CARD_ELEVATED, BORDER_HOVER)(_theme, status)
}

pub fn outline_button(accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border, text_color) = match status {
            button::Status::Active => (BG_CARD_ELEVATED, accent, accent),
            button::Status::Hovered => (lighten(BG_CARD_ELEVATED, 0.06), accent, TEXT_PRIMARY),
            button::Status::Pressed => (darken(BG_CARD_ELEVATED, 0.1), accent, TEXT_PRIMARY),
            button::Status::Disabled => (BG_CARD, BORDER_SUBTLE, TEXT_MUTED),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border,
                width: 1.0,
                radius: Radius::from(7.0),
            },
            ..Default::default()
        }
    }
}

pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_color) = match status {
        button::Status::Active => (Color::TRANSPARENT, ACCENT_BLUE),
        button::Status::Hovered => (BG_CARD, TEXT_PRIMARY),
        button::Status::Pressed => (BG_CARD_ELEVATED, TEXT_PRIMARY),
        button::Status::Disabled => (Color::TRANSPARENT, TEXT_MUTED),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(6.0),
        },
        ..Default::default()
    }
}

pub fn nav_item_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border, text_color) = if active {
            (BG_CARD_ELEVATED, ACCENT_VOLT, TEXT_PRIMARY)
        } else {
            match status {
                button::Status::Active => (Color::TRANSPARENT, Color::TRANSPARENT, TEXT_SECONDARY),
                button::Status::Hovered => (BG_CARD, BORDER_SUBTLE, TEXT_PRIMARY),
                button::Status::Pressed => (BG_CARD_ELEVATED, ACCENT_VOLT, TEXT_PRIMARY),
                button::Status::Disabled => (Color::TRANSPARENT, Color::TRANSPARENT, TEXT_MUTED),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border,
                width: 1.0,
                radius: Radius::from(8.0),
            },
            ..Default::default()
        }
    }
}

pub fn dark_text_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Active => BORDER_SUBTLE,
        text_input::Status::Hovered => BORDER_HOVER,
        text_input::Status::Focused { .. } => ACCENT_VOLT,
        text_input::Status::Disabled => Color { a: 0.4, ..BORDER_SUBTLE },
    };
    text_input::Style {
        background: Background::Color(BG_INPUT),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::from(7.0),
        },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: Color { a: 0.35, ..ACCENT_VOLT },
    }
}

pub fn dark_toggler(_theme: &Theme, status: toggler::Status) -> toggler::Style {
    let is_toggled = matches!(
        status,
        toggler::Status::Active { is_toggled: true }
            | toggler::Status::Hovered { is_toggled: true }
            | toggler::Status::Disabled { is_toggled: true }
    );
    let is_hovered = matches!(status, toggler::Status::Hovered { .. });
    let is_disabled = matches!(status, toggler::Status::Disabled { .. });

    let background = if is_disabled {
        BG_INPUT
    } else if is_toggled {
        ACCENT_VOLT
    } else {
        BG_CARD_ELEVATED
    };

    let border_color = if is_hovered {
        BORDER_HOVER
    } else if is_toggled {
        ACCENT_BLUE
    } else {
        BORDER_SUBTLE
    };

    toggler::Style {
        background: Background::Color(background),
        background_border_width: 1.0,
        background_border_color: border_color,
        foreground: Background::Color(if is_toggled { TEXT_PRIMARY } else { TEXT_SECONDARY }),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(TEXT_PRIMARY),
        border_radius: Some(Radius::from(11.0)),
        padding_ratio: 0.15,
    }
}

pub fn dark_slider(_theme: &Theme, status: slider::Status) -> slider::Style {
    let handle_bg = match status {
        slider::Status::Hovered | slider::Status::Dragged => ACCENT_BLUE,
        slider::Status::Active => TEXT_PRIMARY,
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (Background::Color(ACCENT_VOLT), Background::Color(BG_CARD_ELEVATED)),
            width: 4.0,
            border: Border {
                radius: Radius::from(2.0),
                ..Default::default()
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 7.0 },
            background: Background::Color(handle_bg),
            border_width: 2.0,
            border_color: ACCENT_VOLT,
        },
    }
}

pub fn dark_pick_list(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let border_color = match status {
        pick_list::Status::Active => BORDER_SUBTLE,
        pick_list::Status::Hovered => BORDER_HOVER,
        pick_list::Status::Opened { .. } => ACCENT_VOLT,
    };
    pick_list::Style {
        text_color: TEXT_PRIMARY,
        placeholder_color: TEXT_MUTED,
        handle_color: TEXT_SECONDARY,
        background: Background::Color(BG_INPUT),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::from(7.0),
        },
    }
}

pub fn dark_scrollable(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let scroller_color = match status {
        scrollable::Status::Active { .. } => BORDER_SUBTLE,
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => BORDER_HOVER,
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Background::Color(scroller_color),
            border: Border {
                radius: Radius::from(3.0),
                ..Default::default()
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: Background::Color(BG_CARD_ELEVATED),
            border: Border {
                color: BORDER_HOVER,
                width: 1.0,
                radius: Radius::from(6.0),
            },
            shadow: Shadow::default(),
            icon: TEXT_PRIMARY,
        },
    }
}

pub fn ram_status_color(pct: u32) -> Color {
    if pct >= 80 {
        ACCENT_RED
    } else if pct >= 60 {
        ACCENT_AMBER
    } else {
        ACCENT_GREEN
    }
}

pub fn health_score_color(score: u32) -> Color {
    if score >= 85 {
        ACCENT_GREEN
    } else if score >= 65 {
        ACCENT_AMBER
    } else {
        ACCENT_RED
    }
}

fn lighten(c: Color, delta: f32) -> Color {
    Color {
        r: (c.r + delta).min(1.0),
        g: (c.g + delta).min(1.0),
        b: (c.b + delta).min(1.0),
        a: c.a,
    }
}

fn darken(c: Color, delta: f32) -> Color {
    Color {
        r: (c.r - delta).max(0.0),
        g: (c.g - delta).max(0.0),
        b: (c.b - delta).max(0.0),
        a: c.a,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative_luminance(c: Color) -> f32 {
        fn lin(ch: f32) -> f32 {
            if ch <= 0.03928 {
                ch / 12.92
            } else {
                ((ch + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn contrast_ratio(fg: Color, bg: Color) -> f32 {
        let l1 = relative_luminance(fg);
        let l2 = relative_luminance(bg);
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn clean_slate_dark_palette_meets_wcag_aa_contrast() {
        assert!(contrast_ratio(TEXT_PRIMARY, BG_CANVAS) >= 12.0);
        assert!(contrast_ratio(TEXT_PRIMARY, BG_CARD) >= 12.0);
        assert!(contrast_ratio(TEXT_SECONDARY, BG_CARD) >= 5.5);
        assert!(contrast_ratio(TEXT_PRIMARY, BG_SIDEBAR) >= 12.0);
    }
}
