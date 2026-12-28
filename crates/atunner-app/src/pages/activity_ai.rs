//! Page 6: Aktivitas (Screen Time Lokal) — Ultra-Clean Phantom Obsidian Pitch-Black (#000000).
//! Zero AI bloat, zero mismatched cards, strict 3-color palette, single clean app-usage surface.

use atunner_core::screentime::{format_duration, CAT_GAMING, CAT_IDLE, CAT_MEDIA, CAT_OTHER, CAT_WORK};
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Color, Element, Length};

use crate::pages::common::{self, FONT_BOLD, FONT_MONO_BOLD};
use crate::state::{Message, UiState};
use crate::theme;

pub fn view(state: &UiState) -> Element<'_, Message> {
    let today = &state.screen_time_today;
    let sum7d = &state.screen_time_7d;
    let ai = &state.activity_ai;

    // 1. Clean Header: Title + Active App Pill + Reset / Refresh
    let header = row![
        row![
            text("Aktivitas")
                .size(common::PAGE_TITLE_SIZE)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            container(
                text(format!("Aktif: {}", today.current_process))
                    .size(11.5)
                    .font(FONT_BOLD)
                    .color(theme::ACCENT_PHANTOM),
            )
            .padding([5, 12])
            .style(theme::phantom_accent_pill_style),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill),
        row![
            button(text("Reset").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding(common::BTN_SECONDARY_PAD)
                .style(theme::phantom_pill_secondary_button)
                .on_press(Message::ResetScreenTime),
            button(text("Refresh").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding(common::BTN_PRIMARY_PAD)
                .style(theme::phantom_pill_primary_button)
                .on_press(Message::RefreshActivity),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    // 2. Borderless Hero Readout + Compact Inline Stats + Single Category Breakdown Bar
    let power_val = if !state.telemetry.has_battery {
        "100% AC".to_string()
    } else if today.today.total_seconds > 0 {
        let ac_pct =
            ((f64::from(today.today.ac_seconds) * 100.0) / f64::from(today.today.total_seconds))
                .round() as u32;
        let bat_pct = 100u32.saturating_sub(ac_pct);
        if bat_pct == 0 {
            "100% AC".to_string()
        } else {
            format!("{ac_pct}% AC • {bat_pct}% Bat")
        }
    } else {
        "--".to_string()
    };

    let hero_metrics = row![
        column![
            text("HARI INI")
                .size(10.5)
                .font(FONT_BOLD)
                .color(theme::TEXT_MUTED),
            text(format_duration(today.today.total_seconds))
                .size(40.0)
                .font(FONT_MONO_BOLD)
                .color(theme::TEXT_PRIMARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        row![
            compact_stat("DOMINAN 7 HARI", sum7d.dominant_category.clone(), theme::ACCENT_PHANTOM),
            common::v_divider(38.0),
            compact_stat("POLA DAYA", power_val, theme::TEXT_PRIMARY),
        ]
        .spacing(24)
        .align_y(Alignment::Center),
    ]
    .spacing(20)
    .align_y(Alignment::End)
    .width(Length::Fill);

    // Build single sleek multi-segment bar + 1-line legend for active categories
    let total_sec = today.today.total_seconds.max(1);
    let cats: [(&str, Color); 5] = [
        (CAT_WORK, theme::ACCENT_PHANTOM),
        (CAT_MEDIA, theme::TEXT_PRIMARY),
        (CAT_GAMING, Color::from_rgb(0.75, 0.72, 0.96)),
        (CAT_OTHER, theme::TEXT_SECONDARY),
        (CAT_IDLE, Color::from_rgb(0.32, 0.32, 0.37)),
    ];

    let mut seg_bar = row![].height(Length::Fixed(8.0)).width(Length::Fill);
    let mut legend = row![].spacing(18).align_y(Alignment::Center);
    let mut any_seg = false;

    for (cat_name, color) in cats {
        let sec = today
            .today
            .category_seconds
            .get(cat_name)
            .copied()
            .unwrap_or(0);
        if sec == 0 {
            continue;
        }
        any_seg = true;
        let units = ((sec as f64 / total_sec as f64) * 1000.0).round().max(8.0) as u16;
        seg_bar = seg_bar.push(
            container(text("").size(1))
                .width(Length::FillPortion(units))
                .height(Length::Fill)
                .style(theme::fill_bar_style(color)),
        );

        let pct = ((sec as f64 / total_sec as f64) * 100.0).round() as u32;
        legend = legend.push(
            row![
                container(text("").size(1))
                    .width(Length::Fixed(8.0))
                    .height(Length::Fixed(8.0))
                    .style(theme::fill_bar_style(color)),
                text(cat_name).size(12.0).color(theme::TEXT_SECONDARY),
                text(format!("{} ({pct}%)", format_duration(sec)))
                    .size(11.5)
                    .font(FONT_MONO_BOLD)
                    .color(theme::TEXT_PRIMARY),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    let bar_el: Element<'_, Message> = if any_seg {
        container(seg_bar)
            .width(Length::Fill)
            .height(Length::Fixed(8.0))
            .style(theme::track_style)
            .into()
    } else {
        common::progress_bar(0.0, theme::ACCENT_PHANTOM, 8.0)
    };

    let mut hero_section = column![hero_metrics, bar_el]
        .spacing(12)
        .width(Length::Fill);
    if any_seg {
        hero_section = hero_section.push(legend);
    }

    // 3. Single Unified Clean Surface: Aplikasi Teratas (with proportional bars)
    let mut apps_col = column![].spacing(10).width(Length::Fill);
    if today.top_apps.is_empty() {
        apps_col = apps_col.push(
            text("Belum ada data aplikasi tercatat hari ini.")
                .size(12.5)
                .color(theme::TEXT_MUTED),
        );
    } else {
        let max_app_sec = today
            .top_apps
            .iter()
            .map(|a| a.seconds)
            .max()
            .unwrap_or(1)
            .max(1);
        let visible_count = today.top_apps.len().min(8);

        for (i, app) in today.top_apps.iter().take(visible_count).enumerate() {
            let ratio = (app.seconds as f32 / max_app_sec as f32).clamp(0.02, 1.0);
            let accent = if i == 0 {
                theme::ACCENT_PHANTOM
            } else {
                Color::from_rgb(0.42, 0.42, 0.48)
            };

            let app_row = row![
                column![
                    text(&app.process_name)
                        .size(13.0)
                        .font(FONT_BOLD)
                        .color(theme::TEXT_PRIMARY),
                    text(&app.category)
                        .size(11.2)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(2)
                .width(Length::FillPortion(34)),
                container(common::progress_bar(ratio, accent, 6.0))
                    .width(Length::FillPortion(48))
                    .align_y(Alignment::Center),
                container(
                    text(format_duration(app.seconds))
                        .size(12.5)
                        .font(FONT_MONO_BOLD)
                        .color(if i == 0 {
                            theme::ACCENT_PHANTOM
                        } else {
                            theme::TEXT_PRIMARY
                        }),
                )
                .width(Length::FillPortion(18))
                .align_x(Alignment::End),
            ]
            .spacing(16)
            .align_y(Alignment::Center)
            .width(Length::Fill);

            apps_col = apps_col.push(app_row);
            if i + 1 < visible_count {
                apps_col = apps_col.push(common::divider());
            }
        }
    }

    let apps_card = common::group_card("Aplikasi Teratas", apps_col.into());

    // 4. Clean Borderless Footer Toggle directly on #000000
    let tracker_toggle = common::toggle_row(
        "Rekam Screen Time Lokal",
        "Disimpan 100% lokal di perangkat ini tanpa dikirim ke cloud",
        ai.screen_time_enabled,
        Message::ToggleScreenTime,
        true,
    );

    common::stagger_column(
        state.page_anim_t,
        vec![
            header.into(),
            hero_section.into(),
            apps_card,
            tracker_toggle,
        ],
    )
}

fn compact_stat<'a>(label: &'a str, value: String, color: Color) -> Element<'a, Message> {
    column![
        text(label)
            .size(10.5)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED),
        text(value)
            .size(15.0)
            .font(FONT_BOLD)
            .color(color),
    ]
    .spacing(4)
    .align_x(Alignment::End)
    .into()
}
