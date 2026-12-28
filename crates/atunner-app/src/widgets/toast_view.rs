//! Clean, vertically-centered single-line Toast notification (no decorative dots, bars, or logos).

use iced::border::Radius;
use iced::widget::{button, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Theme};

use crate::theme;

#[derive(Debug, Clone)]
pub struct ToastContent {
    #[allow(dead_code)]
    pub title: String,
    pub message: String,
    #[allow(dead_code)]
    pub meta: String,
    #[allow(dead_code)]
    pub accent: Color,
}

pub fn view<'a, Message: Clone + 'a>(
    toast: &'a ToastContent,
    on_open_app: Message,
    on_dismiss: Message,
) -> Element<'a, Message> {
    let open_area = button(
        container(
            text(&toast.message)
                .size(12.5)
                .wrapping(text::Wrapping::None)
                .color(Color::from_rgb(0.95, 0.95, 0.97)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(0)
    .style(theme::ghost_button)
    .on_press(on_open_app);

    let close_btn = button(
        container(text("✕").size(10.5).color(theme::TEXT_MUTED))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .padding([4, 6])
    .style(theme::phantom_ghost_link)
    .on_press(on_dismiss);

    container(
        row![open_area, close_btn]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([0, 16])
    .align_y(Alignment::Center)
    .style(|_theme: &Theme| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.068, 0.068, 0.082))),
        border: Border {
            color: theme::BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        ..Default::default()
    })
    .into()
}
