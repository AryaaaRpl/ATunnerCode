//! Shared Clean Slate Dark page primitives (cards, toggles, progress bars, inputs).

use iced::font::Weight;
use iced::widget::{column, container, row, stack, text, text_input, toggler};
use iced::{Alignment, Background, Color, Element, Font, Length, Padding, Theme};

use crate::theme;

pub const FONT_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

pub const FONT_MONO_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::MONOSPACE
};

// Unified design tokens across all 8 pages
pub const PAGE_SECTION_GAP: f32 = 20.0;
pub const PAGE_TITLE_SIZE: f32 = 26.0;
pub const PAGE_SUBTITLE_SIZE: f32 = 12.5;
pub const SECTION_TITLE_SIZE: f32 = 15.5;
pub const BTN_TEXT_SIZE: f32 = 12.5;
pub const BTN_PRIMARY_PAD: [u16; 2] = [11, 20];
pub const BTN_SECONDARY_PAD: [u16; 2] = [11, 18];
pub const CARD_PAD: [u16; 2] = [20, 22];

/// Cascades top-level page sections one by one from top to bottom on page open.
/// Zero wrapper overhead once `anim_t >= 1.0`.
pub fn stagger_column<'a, Message: 'a>(
    anim_t: f32,
    sections: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    if anim_t >= 1.0 {
        return column(sections)
            .spacing(PAGE_SECTION_GAP)
            .width(Length::Fill)
            .into();
    }

    let mut col = column![].spacing(PAGE_SECTION_GAP).width(Length::Fill);
    for (idx, sec) in sections.into_iter().enumerate() {
        if let Some(el) = stagger_item(idx, anim_t, sec) {
            col = col.push(el);
        }
    }
    col.into()
}

/// Staggers an individual block with smooth glide-in + `#000000` fade veil.
pub fn stagger_item<'a, Message: 'a>(
    index: usize,
    anim_t: f32,
    content: Element<'a, Message>,
) -> Option<Element<'a, Message>> {
    if anim_t >= 1.0 {
        return Some(content);
    }
    let start = (index as f32 * 0.14).min(0.64);
    let dur = 0.36_f32;
    let local = ((anim_t - start) / dur).clamp(0.0, 1.0);
    if local <= 0.0 {
        return None;
    }
    if local >= 1.0 {
        return Some(content);
    }

    let eased = 1.0 - (1.0 - local).powi(3);
    let slide_top = (1.0 - eased) * 14.0;
    let veil_alpha = (1.0 - eased) * 0.90;

    let veiled = stack![
        content,
        container(text("").size(1))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_theme: &Theme| container::Style {
                background: Some(Background::Color(Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: veil_alpha,
                })),
                ..Default::default()
            }),
    ]
    .width(Length::Fill);

    Some(
        container(veiled)
            .width(Length::Fill)
            .padding(Padding {
                top: slide_top,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .into(),
    )
}

pub fn page_header<'a, Message: 'a>(
    title: impl Into<String>,
    subtitle: impl Into<String>,
) -> Element<'a, Message> {
    column![
        text(title.into())
            .size(PAGE_TITLE_SIZE)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        text(subtitle.into())
            .size(PAGE_SUBTITLE_SIZE)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(4)
    .into()
}

pub fn group_card<'a, Message: 'a>(
    title: &'a str,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    container(
        column![
            text(title)
                .size(SECTION_TITLE_SIZE)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            content,
        ]
        .spacing(14)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(CARD_PAD)
    .style(theme::phantom_surface_style)
    .into()
}

pub fn v_divider<'a, Message: 'a>(height: f32) -> Element<'a, Message> {
    container(text("").size(1))
        .width(Length::Fixed(1.0))
        .height(Length::Fixed(height))
        .style(theme::vertical_divider_style)
        .into()
}

pub fn divider<'a, Message: 'a>() -> Element<'a, Message> {
    container(text("").size(1))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(theme::divider_style)
        .into()
}

#[allow(dead_code)]
pub fn hw_chip<'a, Message: 'a>(label: impl Into<String>) -> Element<'a, Message> {
    container(
        text(label.into())
            .size(11.5)
            .color(theme::TEXT_SECONDARY),
    )
    .padding([7, 13])
    .style(theme::chip_style)
    .into()
}

pub fn progress_bar<'a, Message: 'a>(
    ratio: f32,
    color: Color,
    height: f32,
) -> Element<'a, Message> {
    let clamped = ratio.clamp(0.0, 1.0);
    let fill_units = (clamped * 1000.0).round() as u16;
    let rem_units = 1000u16.saturating_sub(fill_units);

    let mut track_row = row![].height(Length::Fixed(height)).width(Length::Fill);
    if fill_units > 0 {
        track_row = track_row.push(
            container(text("").size(1))
                .width(Length::FillPortion(fill_units))
                .height(Length::Fill)
                .style(theme::fill_bar_style(color)),
        );
    }
    if rem_units > 0 {
        track_row = track_row.push(
            container(text("").size(1))
                .width(Length::FillPortion(rem_units))
                .height(Length::Fill),
        );
    }

    container(track_row)
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .style(theme::track_style)
        .into()
}

pub fn toggle_row<'a, Message: Clone + 'a>(
    title: &'a str,
    desc: &'a str,
    checked: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
    is_last: bool,
) -> Element<'a, Message> {
    toggle_row_maybe(title, desc, checked, Some(on_toggle), is_last)
}

/// Same layout as [`toggle_row`] but the switch is inert (greyed out, no message emitted).
pub fn toggle_row_disabled<'a, Message: Clone + 'a>(
    title: &'a str,
    desc: &'a str,
    checked: bool,
    is_last: bool,
) -> Element<'a, Message> {
    toggle_row_maybe(title, desc, checked, None::<fn(bool) -> Message>, is_last)
}

fn toggle_row_maybe<'a, Message: Clone + 'a, F: Fn(bool) -> Message + 'a>(
    title: &'a str,
    desc: &'a str,
    checked: bool,
    on_toggle: Option<F>,
    is_last: bool,
) -> Element<'a, Message> {
    let enabled = on_toggle.is_some();
    let title_color = if enabled {
        theme::TEXT_PRIMARY
    } else {
        Color {
            a: 0.48,
            ..theme::TEXT_PRIMARY
        }
    };
    let desc_color = if enabled {
        theme::TEXT_SECONDARY
    } else {
        Color {
            a: 0.45,
            ..theme::TEXT_SECONDARY
        }
    };
    let label = column![
        text(title).size(12.8).color(title_color),
        text(desc).size(11.4).color(desc_color),
    ]
    .spacing(2)
    .width(Length::Fill);

    let control = toggler(checked)
        .on_toggle_maybe(on_toggle)
        .size(20.0)
        .style(theme::dark_toggler);

    let r = row![label, control]
        .spacing(16)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if is_last {
        r.into()
    } else {
        column![r, divider()].spacing(10).into()
    }
}

pub fn setting_label<'a, Message: 'a>(title: &'a str, desc: &'a str) -> Element<'a, Message> {
    column![
        text(title).size(12.8).color(theme::TEXT_PRIMARY),
        text(desc).size(11.4).color(theme::TEXT_SECONDARY),
    ]
    .spacing(2)
    .width(Length::Fill)
    .into()
}

#[allow(dead_code)]
pub fn labeled_input<'a, Message: Clone + 'a>(
    label: &'a str,
    value: &'a str,
    placeholder: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    labeled_input_enabled(label, value, placeholder, true, on_input)
}

pub fn labeled_input_enabled<'a, Message: Clone + 'a>(
    label: &'a str,
    value: &'a str,
    placeholder: &'a str,
    enabled: bool,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let label_color = if enabled {
        theme::TEXT_SECONDARY
    } else {
        Color {
            a: 0.45,
            ..theme::TEXT_SECONDARY
        }
    };
    let mut input = text_input(placeholder, value)
        .padding([10, 14])
        .size(13.0)
        .style(theme::dark_text_input);
    if enabled {
        input = input.on_input(on_input);
    }
    column![text(label).size(11.8).color(label_color), input]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

pub fn tabular_text<'a, Message: 'a>(
    content: impl Into<String>,
    size: f32,
    color: Color,
) -> Element<'a, Message> {
    text(content.into())
        .size(size)
        .font(Font::MONOSPACE)
        .color(color)
        .into()
}
