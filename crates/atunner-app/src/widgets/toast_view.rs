//! Borderless topmost Toast notification window view (parity with legacy ToastWindow.cs).

use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Color, Element, Length};

use crate::theme;
use crate::widgets::icons;

#[derive(Debug, Clone)]
pub struct ToastContent {
    pub title: String,
    pub message: String,
    pub meta: String,
    pub accent: Color,
}

pub fn view<'a, Message: Clone + 'a>(
    toast: &'a ToastContent,
    on_open_app: Message,
    on_dismiss: Message,
) -> Element<'a, Message> {
    let mut body = column![
        text(&toast.title).size(12.5).color(theme::TEXT_PRIMARY),
        text(&toast.message).size(12).color(toast.accent),
    ]
    .spacing(3)
    .width(Length::Fill);

    if !toast.meta.is_empty() {
        body = body.push(text(&toast.meta).size(11).color(theme::TEXT_SECONDARY));
    }

    let open_area = button(
        row![icons::brand_logo(28.0), body]
            .spacing(10)
            .align_y(Alignment::Start),
    )
    .width(Length::Fill)
    .padding(0)
    .style(theme::ghost_button)
    .on_press(on_open_app);

    let close_btn = button(text("✕").size(11).color(theme::TEXT_MUTED))
        .padding([2, 6])
        .style(theme::ghost_button)
        .on_press(on_dismiss);

    let card = container(
        row![open_area, close_btn]
            .spacing(6)
            .align_y(Alignment::Start),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([12, 14])
    .style(theme::toast_card_style);

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(6)
        .into()
}
