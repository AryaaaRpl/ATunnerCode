//! Shared Clean Slate Dark page primitives (cards, toggles, progress bars, inputs).

use iced::font::Weight;
use iced::widget::{column, container, row, text, text_input, toggler};
use iced::{Alignment, Color, Element, Font, Length};

use crate::theme;

pub const FONT_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

pub const FONT_MONO_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::MONOSPACE
};

pub fn page_header<'a, Message: 'a>(
    title: impl Into<String>,
    subtitle: impl Into<String>,
) -> Element<'a, Message> {
    column![
        text(title.into())
            .size(26.0)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        text(subtitle.into())
            .size(12.8)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(5)
    .into()
}

pub fn group_card<'a, Message: 'a>(
    title: &'a str,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    container(
        column![
            text(title)
                .size(15.5)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            content,
        ]
        .spacing(16)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([22, 24])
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
        theme::TEXT_MUTED
    };
    let label = column![
        text(title).size(12.8).color(title_color),
        text(desc).size(11.4).color(theme::TEXT_SECONDARY),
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

pub fn labeled_input<'a, Message: Clone + 'a>(
    label: &'a str,
    value: &'a str,
    placeholder: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    column![
        text(label).size(11.8).color(theme::TEXT_SECONDARY),
        text_input(placeholder, value)
            .on_input(on_input)
            .padding([10, 14])
            .size(13.0)
            .style(theme::dark_text_input),
    ]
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
