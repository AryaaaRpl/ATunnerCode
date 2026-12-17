//! Page 6: Activity & AI — Phantom Obsidian Pitch-Black (#000000) Matte Chunky UI.

use atunner_core::screentime::{format_duration, CAT_GAMING, CAT_IDLE, CAT_MEDIA, CAT_OTHER, CAT_WORK};
use iced::widget::{button, column, container, row, space, text, text_input, toggler};
use iced::{Alignment, Color, Element, Length};

use crate::pages::common::{self, FONT_BOLD, FONT_MONO_BOLD};
use crate::state::{Message, UiState};
use crate::theme;
use crate::widgets::icons::{self, IconKind};

pub fn view(state: &UiState) -> Element<'_, Message> {
    let today = &state.screen_time_today;
    let sum7d = &state.screen_time_7d;
    let ai = &state.activity_ai;

    // 1. Borderless Hero Header + Quick Refresh/Reset
    let header = row![
        column![
            text("Activity & AI")
                .size(26.0)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text("Screen Time lokal • Gemini AI BYOK")
                .size(12.5)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(5)
        .width(Length::Fill),
        row![
            button(text("Reset Hari Ini").size(12.0).font(FONT_BOLD))
                .padding([11, 16])
                .style(theme::phantom_pill_secondary_button)
                .on_press(Message::ResetScreenTime),
            button(text("Refresh").size(12.5).font(FONT_BOLD))
                .padding([11, 20])
                .style(theme::phantom_pill_primary_button)
                .on_press(Message::RefreshActivity),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    // 2. Borderless 3-Column Editorial Summary Strip directly on #000000 (zero boxes!)
    let power_ratio = if today.today.total_seconds > 0 {
        let ac_pct =
            ((f64::from(today.today.ac_seconds) * 100.0) / f64::from(today.today.total_seconds))
                .round() as u32;
        let bat_pct = 100u32.saturating_sub(ac_pct);
        format!("{ac_pct}% AC / {bat_pct}% Bat")
    } else {
        "0% AC / 0% Bat".into()
    };

    let summary_strip = row![
        editorial_metric(
            "SCREEN TIME HARI INI",
            format_duration(today.today.total_seconds),
            format!("Aktif: {} ({})", today.current_process, today.current_category),
            theme::TEXT_PRIMARY,
        ),
        common::v_divider(52.0),
        editorial_metric(
            "DOMINAN 7 HARI",
            sum7d.dominant_category.clone(),
            sum7d.text.clone(),
            theme::ACCENT_PHANTOM,
        ),
        common::v_divider(52.0),
        editorial_metric(
            "POLA DAYA",
            power_ratio,
            "Proporsi AC vs Baterai hari ini".into(),
            theme::TEXT_PRIMARY,
        ),
    ]
    .spacing(24)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    // 3. Clean 2-Column Split: Categories | Top Apps (zero nested inner boxes!)
    let cats: [(&str, Color); 5] = [
        (CAT_WORK, theme::ACCENT_PHANTOM),
        (CAT_MEDIA, theme::TEXT_PRIMARY),
        (CAT_GAMING, theme::TEXT_SECONDARY),
        (CAT_IDLE, theme::TEXT_MUTED),
        (CAT_OTHER, theme::TEXT_SECONDARY),
    ];
    let total_sec = today.today.total_seconds.max(1);
    let mut cat_col = column![].spacing(12).width(Length::Fill);
    for (cat_name, color) in cats {
        let sec = today
            .today
            .category_seconds
            .get(cat_name)
            .copied()
            .unwrap_or(0);
        let ratio = (sec as f32 / total_sec as f32).clamp(0.0, 1.0);
        cat_col = cat_col.push(
            column![
                row![
                    text(cat_name).size(12.5).color(theme::TEXT_PRIMARY),
                    space::horizontal(),
                    text(format_duration(sec))
                        .size(12.0)
                        .font(FONT_MONO_BOLD)
                        .color(color),
                ]
                .align_y(Alignment::Center),
                common::progress_bar(ratio, color, 7.0),
            ]
            .spacing(5),
        );
    }
    let cat_card = common::group_card("Distribusi Kategori", cat_col.into());

    let mut apps_col = column![].spacing(10).width(Length::Fill);
    if today.top_apps.is_empty() {
        apps_col = apps_col.push(
            text("Belum ada aplikasi tercatat hari ini. Tracker mencatat otomatis tiap 5 detik.")
                .size(12.0)
                .color(theme::TEXT_MUTED),
        );
    } else {
        for (idx, app) in today.top_apps.iter().enumerate() {
            apps_col = apps_col.push(
                row![
                    column![
                        text(&app.process_name)
                            .size(12.8)
                            .font(FONT_BOLD)
                            .color(theme::TEXT_PRIMARY),
                        text(&app.category).size(11.2).color(theme::TEXT_MUTED),
                    ]
                    .spacing(1)
                    .width(Length::Fill),
                    text(format_duration(app.seconds))
                        .size(12.5)
                        .font(FONT_MONO_BOLD)
                        .color(theme::ACCENT_PHANTOM),
                ]
                .align_y(Alignment::Center),
            );
            if idx + 1 < today.top_apps.len() {
                apps_col = apps_col.push(common::divider());
            }
        }
    }
    let apps_card = common::group_card("Aplikasi Teratas", apps_col.into());

    let split = row![
        container(cat_card).width(Length::Fill),
        container(apps_card).width(Length::Fill),
    ]
    .spacing(16)
    .width(Length::Fill);

    // 4. Borderless Tracker Toggle directly on #000000
    let tracker_toggle = row![
        toggler(ai.screen_time_enabled)
            .on_toggle(Message::ToggleScreenTime)
            .size(20.0)
            .style(theme::dark_toggler),
        text("Tracker lokal (5 detik)")
            .size(12.8)
            .color(theme::TEXT_PRIMARY)
            .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    // 5. Gemini AI Smart Preset Advisor Surface (strict 3-color matte, no nested boxes)
    let key_placeholder = if ai.has_saved_key {
        "API Key tersimpan (DPAPI) — ketik untuk mengganti"
    } else {
        "Gemini API Key (AIza...)"
    };

    let key_row = row![
        text_input(key_placeholder, &ai.gemini_key_input)
            .secure(true)
            .on_input(Message::GeminiKeyChanged)
            .on_submit(Message::SaveGeminiKey)
            .padding([10, 14])
            .size(12.5)
            .style(theme::dark_text_input)
            .width(Length::Fill),
        button(text("Simpan Key").size(12.0).font(FONT_BOLD))
            .padding([11, 16])
            .style(theme::phantom_pill_secondary_button)
            .on_press(Message::SaveGeminiKey),
        button(
            row![
                icons::icon(IconKind::Spark, theme::TEXT_ON_ACCENT, 14.0),
                text("Minta Saran AI").size(12.5).font(FONT_BOLD),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([11, 20])
        .style(theme::phantom_pill_primary_button)
        .on_press_maybe((!state.is_busy).then_some(Message::RequestAiAdvice)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut ai_body = column![
        key_row,
    ]
    .spacing(14);

    if let Some(ref rec) = ai.latest_rec {
        let stats_strip = row![
            ai_stat_col("MODE DISARANKAN", rec.recommended_mode.clone(), theme::ACCENT_PHANTOM),
            common::v_divider(38.0),
            ai_stat_col(
                "PL1 / PL2",
                format!("{}W / {}W", rec.suggested_pl1_watts, rec.suggested_pl2_watts),
                theme::TEXT_PRIMARY,
            ),
            common::v_divider(38.0),
            ai_stat_col("EPP", rec.suggested_epp.to_string(), theme::TEXT_PRIMARY),
            common::v_divider(38.0),
            ai_stat_col(
                "AUTO-CLEAN",
                format!(">= {}%", rec.ram_auto_clean_threshold_pct),
                theme::TEXT_PRIMARY,
            ),
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let mut notes_col = column![].spacing(6).width(Length::Fill);
        for note in &rec.safety_notes {
            notes_col = notes_col.push(
                row![
                    text("•")
                        .size(12.5)
                        .font(FONT_BOLD)
                        .color(theme::ACCENT_PHANTOM),
                    text(note).size(12.0).color(theme::TEXT_SECONDARY),
                ]
                .spacing(8)
                .align_y(Alignment::Start),
            );
        }

        let apply_footer = row![
            button(text("Terapkan Saran AI").size(12.5).font(FONT_BOLD))
                .padding([12, 22])
                .style(theme::phantom_pill_primary_button)
                .on_press_maybe((!state.is_busy).then_some(Message::ApplyAiAdvice)),
            space::horizontal(),
        ]
        .align_y(Alignment::Center);

        ai_body = ai_body.push(common::divider());
        ai_body = ai_body.push(stats_strip);
        ai_body = ai_body.push(
            text(&rec.reasoning_id)
                .size(12.5)
                .color(theme::TEXT_SECONDARY),
        );
        ai_body = ai_body.push(notes_col);
        ai_body = ai_body.push(apply_footer);
    } else {
        ai_body = ai_body.push(
            text(&ai.ai_status_text)
                .size(12.0)
                .color(if ai.ai_error {
                    theme::ACCENT_PHANTOM
                } else {
                    theme::TEXT_MUTED
                }),
        );
    }

    let ai_card = common::group_card("Gemini AI Advisor", ai_body.into());

    column![header, summary_strip, split, tracker_toggle, ai_card]
        .spacing(24)
        .width(Length::Fill)
        .into()
}

fn editorial_metric<'a>(
    label: &'a str,
    value: String,
    sub: String,
    color: Color,
) -> Element<'a, Message> {
    column![
        text(label)
            .size(10.5)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED),
        text(value).size(24.0).font(FONT_MONO_BOLD).color(color),
        text(sub).size(11.8).color(theme::TEXT_SECONDARY),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

fn ai_stat_col<'a>(label: &'a str, value: String, color: Color) -> Element<'a, Message> {
    column![
        text(label)
            .size(10.0)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED),
        text(value).size(16.0).font(FONT_MONO_BOLD).color(color),
    ]
    .spacing(3)
    .width(Length::Fill)
    .into()
}
