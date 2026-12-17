//! Collapsible bottom log strip and scrollable ring-buffer viewer.

use std::collections::VecDeque;

use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Font, Length};

use crate::theme;

pub const MAX_LOG_LINES: usize = 250;

pub fn view<'a, Message: Clone + 'a>(
    logs: &'a VecDeque<String>,
    expanded: bool,
    on_toggle: Message,
    on_clear: Message,
) -> Element<'a, Message> {
    let latest_raw = logs
        .back()
        .map(String::as_str)
        .unwrap_or("Siap — memantau sistem di background.");
    let latest_single: String = latest_raw
        .lines()
        .next()
        .unwrap_or(latest_raw)
        .trim()
        .chars()
        .take(110)
        .collect();
    let latest = if latest_raw.contains('\n') || latest_raw.chars().count() > 110 {
        format!("{latest_single}…")
    } else {
        latest_single
    };

    let header = row![
        text(latest)
            .size(11.0)
            .color(theme::TEXT_MUTED)
            .width(Length::Fill),
        button(
            text(if expanded { "Tutup Log" } else { "Log" })
                .size(11.0)
                .color(theme::ACCENT_PHANTOM),
        )
        .padding([4, 10])
        .style(theme::phantom_ghost_link)
        .on_press(on_toggle),
        button(text("Bersihkan").size(11.0).color(theme::TEXT_MUTED))
            .padding([4, 10])
            .style(theme::phantom_ghost_link)
            .on_press(on_clear),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut root = column![header].spacing(6);

    if expanded {
        let mut lines = column![].spacing(2).width(Length::Fill);
        if logs.is_empty() {
            lines = lines.push(
                text("Belum ada catatan log pada sesi ini.")
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(theme::TEXT_MUTED),
            );
        } else {
            // Newest entry first so fresh lines are visible without scrolling.
            for line in logs.iter().rev() {
                lines = lines.push(
                    text(line)
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(theme::TEXT_SECONDARY),
                );
            }
        }
        let log_box = container(
            scrollable(lines)
                .height(Length::Fixed(104.0))
                .style(theme::dark_scrollable),
        )
        .width(Length::Fill)
        .padding([6, 10])
        .style(theme::inset_box_style);

        root = root.push(log_box);
    }

    container(root)
        .width(Length::Fill)
        .padding([8, 32])
        .style(theme::topbar_style)
        .into()
}
