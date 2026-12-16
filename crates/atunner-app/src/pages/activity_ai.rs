//! Page 6: Activity & Insights (Privacy-First Screen Time) + BYOK Gemini AI Smart Preset Advisor.

use atunner_core::screentime::{format_duration, CAT_GAMING, CAT_IDLE, CAT_MEDIA, CAT_OTHER, CAT_WORK};
use iced::widget::{button, column, container, row, space, text, text_input, toggler};
use iced::{Alignment, Color, Element, Length};

use crate::pages::common;
use crate::state::{Message, UiState};
use crate::theme;
use crate::widgets::icons::{self, IconKind};

pub fn view(state: &UiState) -> Element<'_, Message> {
    let today = &state.screen_time_today;
    let sum7d = &state.screen_time_7d;
    let ai = &state.activity_ai;

    // 1. Top 3 Summary Cards
    let power_ratio = if today.today.total_seconds > 0 {
        let ac_pct =
            ((f64::from(today.today.ac_seconds) * 100.0) / f64::from(today.today.total_seconds))
                .round() as u32;
        let bat_pct = 100u32.saturating_sub(ac_pct);
        format!("{ac_pct}% AC / {bat_pct}% Bat")
    } else {
        "0% AC / 0% Bat".into()
    };

    let top_grid = row![
        summary_card(
            "Total Screen Time Hari Ini",
            format_duration(today.today.total_seconds),
            theme::ACCENT_VOLT,
            format!(
                "Aktif: {} ({})",
                today.current_process, today.current_category
            ),
            true,
        ),
        summary_card(
            "Konteks Dominan & Saran",
            sum7d.dominant_category.clone(),
            theme::ACCENT_BLUE,
            sum7d.text.clone(),
            false,
        ),
        summary_card(
            "Pola Daya (AC vs Baterai)",
            power_ratio,
            theme::ACCENT_GREEN,
            "Proporsi pemakaian daya hari ini".into(),
            true,
        ),
    ]
    .spacing(10)
    .width(Length::Fill);

    // 2. Split: Category Breakdown | Top Apps
    let cats: [(&str, Color); 5] = [
        (CAT_WORK, theme::ACCENT_BLUE),
        (CAT_MEDIA, theme::ACCENT_VOLT),
        (CAT_GAMING, theme::ACCENT_AMBER),
        (CAT_IDLE, theme::TEXT_MUTED),
        (CAT_OTHER, theme::ACCENT_GREEN),
    ];
    let total_sec = today.today.total_seconds.max(1);
    let mut cat_col = column![].spacing(10).width(Length::Fill);
    for (cat_name, color) in cats {
        let sec = today.today.category_seconds.get(cat_name).copied().unwrap_or(0);
        let ratio = (sec as f32 / total_sec as f32).clamp(0.0, 1.0);
        cat_col = cat_col.push(
            column![
                row![
                    text(cat_name).size(11.8).color(theme::TEXT_PRIMARY),
                    space::horizontal(),
                    common::tabular_text(format_duration(sec), 11.8, color),
                ]
                .align_y(Alignment::Center),
                common::progress_bar(ratio, color, 6.0),
            ]
            .spacing(4),
        );
    }
    let cat_card = common::group_card("Distribusi Kategori Hari Ini", cat_col.into());

    let mut apps_col = column![].spacing(6).width(Length::Fill);
    if today.top_apps.is_empty() {
        apps_col = apps_col.push(
            text(
                "Belum ada aplikasi tercatat hari ini. Gunakan laptop beberapa detik dan tracker akan mencatat otomatis."
            )
            .size(11.5)
            .color(theme::TEXT_MUTED),
        );
    } else {
        for app in &today.top_apps {
            let item = container(
                row![
                    text(format!("{}  •  {}", app.process_name, app.category))
                        .size(11.5)
                        .color(theme::TEXT_PRIMARY),
                    space::horizontal(),
                    common::tabular_text(format_duration(app.seconds), 11.5, theme::ACCENT_VOLT),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .style(theme::inset_box_style);
            apps_col = apps_col.push(item);
        }
    }
    let apps_card = common::group_card("Aplikasi Teratas Hari Ini", apps_col.into());

    let split = row![
        container(cat_card).width(Length::Fill),
        container(apps_card).width(Length::Fill),
    ]
    .spacing(12)
    .width(Length::Fill);

    // 3. Tracker Controls
    let ctrl_card = common::group_card(
        "Kontrol Privacy-First Tracker",
        row![
            toggler(ai.screen_time_enabled)
                .on_toggle(Message::ToggleScreenTime)
                .size(20.0)
                .style(theme::dark_toggler),
            text("Aktifkan Tracker Lokal (5 detik, simpan ke %APPDATA%\\ATunnerCode\\screentime.json)")
                .size(12)
                .color(theme::TEXT_PRIMARY)
                .width(Length::Fill),
            button(text("Refresh").size(11.5))
                .padding([6, 12])
                .style(theme::accent_button(theme::ACCENT_BLUE, theme::ACCENT_BLUE))
                .on_press(Message::RefreshActivity),
            button(text("Reset Hari Ini").size(11.5))
                .padding([6, 12])
                .style(theme::secondary_button)
                .on_press(Message::ResetScreenTime),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into(),
    );

    // 4. Gemini AI Smart Preset Advisor (BYOK + DPAPI Encrypted)
    let key_placeholder = if ai.has_saved_key {
        "API Key tersimpan terenkripsi (DPAPI) — ketik key baru untuk mengganti, atau kosongkan + Simpan untuk menghapus"
    } else {
        "Masukkan Gemini API Key Anda (AIza...) — disimpan terenkripsi Windows DPAPI"
    };

    let key_row = row![
        text_input(key_placeholder, &ai.gemini_key_input)
            .secure(true)
            .on_input(Message::GeminiKeyChanged)
            .on_submit(Message::SaveGeminiKey)
            .padding([8, 10])
            .size(12)
            .style(theme::dark_text_input)
            .width(Length::Fill),
        button(text("Simpan Key (DPAPI)").size(11.5))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::SaveGeminiKey),
        button(text("Minta Rekomendasi AI").size(11.5))
            .padding([8, 14])
            .style(theme::accent_button(theme::ACCENT_VOLT, theme::ACCENT_VOLT))
            .on_press_maybe((!state.is_busy).then_some(Message::RequestAiAdvice)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut ai_body = column![
        text(
            "Masukkan Gemini API Key Anda sendiri (disimpan terenkripsi di Windows DPAPI dengan entropy v2, tidak dikirim ke server lain). AI membaca ringkasan Screen Time + profil hardware untuk memberi rekomendasi preset aman."
        )
        .size(11.5)
        .color(theme::TEXT_SECONDARY),
        key_row,
    ]
    .spacing(10);

    if let Some(ref rec) = ai.latest_rec {
        let stats_strip = row![
            ai_stat_pill(
                "MODE DISARANKAN",
                rec.recommended_mode.clone(),
                theme::ACCENT_VOLT,
                false,
            ),
            ai_stat_pill(
                "BATAS DAYA (PL1/PL2)",
                format!("{}W / {}W", rec.suggested_pl1_watts, rec.suggested_pl2_watts),
                theme::ACCENT_BLUE,
                true,
            ),
            ai_stat_pill(
                "SHIFTER EPP",
                rec.suggested_epp.to_string(),
                theme::ACCENT_GREEN,
                true,
            ),
            ai_stat_pill(
                "AUTO-CLEAN RAM",
                format!(">= {}%", rec.ram_auto_clean_threshold_pct),
                theme::ACCENT_AMBER,
                true,
            ),
        ]
        .spacing(8)
        .width(Length::Fill);

        let reason_box = container(
            column![
                row![
                    icons::icon(IconKind::Spark, theme::ACCENT_VOLT, 13.0),
                    text("Analisis Konteks AI")
                        .size(11.5)
                        .color(theme::TEXT_PRIMARY),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text(&rec.reasoning_id)
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(5),
        )
        .width(Length::Fill)
        .padding([10, 12])
        .style(theme::sidebar_style);

        let mut notes_col = column![].spacing(5).width(Length::Fill);
        for note in &rec.safety_notes {
            let note_row = container(
                row![
                    container(text("").size(1))
                        .width(Length::Fixed(6.0))
                        .height(Length::Fixed(6.0))
                        .style(theme::fill_bar_style(theme::ACCENT_AMBER)),
                    text(note).size(11.2).color(theme::TEXT_SECONDARY),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 10])
            .style(theme::card_elevated_style);
            notes_col = notes_col.push(note_row);
        }

        let apply_footer = row![
            button(text("Terapkan Saran AI ke Sistem").size(12))
                .padding([8, 16])
                .style(theme::accent_button(theme::ACCENT_VOLT, theme::ACCENT_VOLT))
                .on_press_maybe((!state.is_busy).then_some(Message::ApplyAiAdvice)),
            space::horizontal(),
            text("Divalidasi Safety Guardrails (PL1/PL2/EPP + Preset + RAM Threshold)")
                .size(10.8)
                .color(theme::TEXT_MUTED),
        ]
        .align_y(Alignment::Center);

        let structured = container(
            column![stats_strip, reason_box, notes_col, apply_footer]
                .spacing(10)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding(14)
        .style(theme::inset_box_style);

        ai_body = ai_body.push(structured);
    } else {
        ai_body = ai_body.push(
            text(&ai.ai_status_text)
                .size(11.8)
                .color(if ai.ai_error {
                    theme::ACCENT_AMBER
                } else {
                    theme::TEXT_SECONDARY
                }),
        );
    }

    let ai_card = common::group_card(
        "Gemini AI Smart Preset Advisor (BYOK • Terenkripsi DPAPI)",
        ai_body.into(),
    );

    column![
        common::page_header(
            "Activity & Insights (Privacy-First Screen Time)",
            "Pelacak aktivitas lokal berbasis nama proses & waktu idle (GetForegroundWindow + GetLastInputInfo setiap 5 detik). Tidak ada keylogger, tidak ada screenshot, dan tidak membaca URL/judul tab."
        ),
        top_grid,
        split,
        ctrl_card,
        ai_card,
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}

fn summary_card<'a>(
    label: &'a str,
    value: String,
    color: Color,
    sub: String,
    tabular: bool,
) -> Element<'a, Message> {
    let val_el: Element<'a, Message> = if tabular {
        common::tabular_text(value, 19.0, color)
    } else {
        text(value).size(18).color(color).into()
    };
    container(
        column![
            text(label).size(11.5).color(theme::TEXT_SECONDARY),
            val_el,
            text(sub).size(11.2).color(theme::TEXT_SECONDARY),
        ]
        .spacing(4),
    )
    .width(Length::Fill)
    .padding([13, 15])
    .style(theme::card_style)
    .into()
}

fn ai_stat_pill<'a>(
    label: &'a str,
    value: String,
    color: Color,
    tabular: bool,
) -> Element<'a, Message> {
    let val_el: Element<'a, Message> = if tabular {
        common::tabular_text(value, 14.5, color)
    } else {
        text(value).size(14.5).color(color).into()
    };
    container(
        column![
            text(label).size(9.5).color(theme::TEXT_MUTED),
            val_el,
        ]
        .spacing(3),
    )
    .width(Length::Fill)
    .padding([8, 10])
    .style(theme::sidebar_style)
    .into()
}
