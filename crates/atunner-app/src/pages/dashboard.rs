//! Page 0: Dashboard — Pitwall Telemetry, 2D Oscilloscope, 4 Adaptive Mode Cards & Quick Optimize.

use atunner_core::power::PowerProfile;
use iced::widget::{button, column, container, mouse_area, row, space, text};
use iced::{mouse, Alignment, Color, Element, Length};

use crate::pages::common;
use crate::state::{Message, UiState};
use crate::theme;
use crate::widgets::icons::{self, IconKind};

pub fn view(state: &UiState) -> Element<'_, Message> {
    let mut root = column![].spacing(12).width(Length::Fill);

    // 1. Update Banner (shown only when a newer GitHub Release exists)
    if let Some(ref up) = state.update_result {
        if up.update_available {
            let banner = container(
                row![
                    text(format!(
                        "Update Tersedia: v{} (Saat ini v{}) — Klik untuk membuka halaman rilis di GitHub.",
                        up.latest_version, up.current_version
                    ))
                    .size(12)
                    .color(theme::TEXT_PRIMARY)
                    .width(Length::Fill),
                    button(text("Download Update (GitHub)").size(11.5))
                        .padding([6, 12])
                        .style(theme::accent_button(theme::ACCENT_VOLT, theme::ACCENT_VOLT))
                        .on_press(Message::OpenUpdateUrl(up.release_url.clone())),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([9, 14])
            .style(theme::notice_style(
                theme::UPDATE_BANNER_BG,
                theme::ACCENT_BLUE,
            ));
            root = root.push(
                mouse_area(banner)
                    .on_press(Message::OpenUpdateUrl(up.release_url.clone()))
                    .interaction(mouse::Interaction::Pointer),
            );
        }
    }

    // 2. Dashboard Header + 1-Click Auto-Setup Aman
    let header = row![
        column![
            text("Pitwall Telemetry & Preset")
                .size(19)
                .color(theme::TEXT_PRIMARY),
            text(format!(
                "Platform: {}  •  Kontrol daya & memori real-time",
                state.hardware.platform_class
            ))
            .size(11.8)
            .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text("Auto-Setup Aman (1-Klik Pemula)").size(11.5))
            .padding([7, 13])
            .style(theme::outline_button(theme::ACCENT_GREEN))
            .on_press_maybe((!state.is_busy).then_some(Message::RunSafeAutoSetup)),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    root = root.push(header);

    // 3. Hero Split: Oscilloscope (Left 165) | 3 Stacked Telemetry Readouts (Right 100)
    let hero = row![
        container(build_oscilloscope_card(state)).width(Length::FillPortion(165)),
        container(build_right_metrics(state)).width(Length::FillPortion(100)),
    ]
    .spacing(10)
    .width(Length::Fill);
    root = root.push(hero);

    // 4. 2x2 Mode Preset Matrix
    root = root.push(
        text("Mode Performa & Perbandingan CPU")
            .size(13.5)
            .color(theme::TEXT_PRIMARY),
    );

    let row1 = row![
        mode_card(state, PowerProfile::BatteryEco),
        mode_card(state, PowerProfile::BalancedDaily),
    ]
    .spacing(12)
    .width(Length::Fill);

    let row2 = row![
        mode_card(state, PowerProfile::PerformanceGaming),
        mode_card(state, PowerProfile::OverclockSustained),
    ]
    .spacing(12)
    .width(Length::Fill);

    root = root.push(column![row1, row2].spacing(12).width(Length::Fill));

    // 5. AC <-> DC Auto-Switch Toggle Card
    let ac_dc_card = container(common::toggle_row(
        "Otomatis Hemat Baterai Saat Charger Dicabut (AC <-> DC)",
        "Menjaga keawetan baterai: otomatis beralih ke Hemat Baterai ketika charger dicabut, dan kembali ke mode kerja saat charger dicolok lagi.",
        state.settings.auto_switch_on_battery,
        Message::ToggleAutoSwitchBattery,
        true,
    ))
    .width(Length::Fill)
    .padding([12, 18])
    .style(theme::card_style);
    root = root.push(ac_dc_card);

    // 6. Quick 1-Click Optimize Strip
    let quick_card = container(
        row![
            column![
                text("Optimasi Instan 1-Klik")
                    .size(14)
                    .color(theme::TEXT_PRIMARY),
                text(
                    "Langsung bersihkan tumpukan cache RAM dan aktifkan Mode Harian Seimbang dengan satu klik."
                )
                .size(12)
                .color(theme::TEXT_SECONDARY),
            ]
            .spacing(3)
            .width(Length::Fill),
            button(text("Optimasi Cepat Sekarang").size(12))
                .padding([10, 18])
                .style(theme::accent_button(theme::ACCENT_RED, theme::ACCENT_RED))
                .on_press_maybe((!state.is_busy).then_some(Message::RunQuickOptimize)),
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([14, 18])
    .style(theme::card_style);
    root = root.push(quick_card);

    root.into()
}

fn build_oscilloscope_card(state: &UiState) -> Element<'_, Message> {
    let snap = &state.telemetry;
    let temp_txt = snap
        .temp_celsius
        .map(|t| format!("{t:.1}°C"))
        .unwrap_or_else(|| "--°C".into());
    let src_txt = if !snap.has_battery {
        "AC (tanpa baterai)".to_string()
    } else if snap.is_on_ac {
        format!("AC ({}%)", snap.battery_percent)
    } else {
        format!("Baterai ({}%)", snap.battery_percent)
    };

    let live_line = format!(
        "Frekuensi: {:.2} GHz  •  Load: {:.0}%  •  Suhu: {}  •  Daya: {:.1}W ({})  •  {}",
        snap.current_ghz(),
        snap.load_percent,
        temp_txt,
        snap.power_draw_watts,
        snap.power_draw_source.label(),
        src_txt
    );

    let axis_top = row![
        text("% Utilization").size(10.5).color(theme::TEXT_MUTED),
        space::horizontal(),
        text("100%").size(10.5).color(theme::TEXT_MUTED),
    ];

    let axis_bot = row![
        text("60 samples").size(10.5).color(theme::TEXT_MUTED),
        space::horizontal(),
        text("0").size(10.5).color(theme::TEXT_MUTED),
    ];

    let compare_txt = if state.before_compare.is_empty() {
        "Pilih preset untuk perbandingan Sebelum -> Sesudah".to_string()
    } else {
        let cur_mode = state
            .live_power
            .as_ref()
            .map(|p| p.detected_mode_label.as_str())
            .unwrap_or("Memeriksa...");
        format!(
            "Sebelum: {}  ->  Sesudah: {} ({:.2} GHz)",
            state.before_compare,
            cur_mode,
            snap.current_ghz()
        )
    };

    let legend = row![
        legend_dot(theme::ACCENT_BLUE, "Load (%)".into()),
        legend_dot(
            theme::ACCENT_VOLT,
            format!("Clock (0–{:.1}G)", state.oscilloscope.max_ghz()),
        ),
        legend_dot(theme::ACCENT_AMBER, "Suhu (0–100°C)".into()),
        space::horizontal(),
        common::tabular_text(compare_txt, 10.8, theme::TEXT_SECONDARY),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    container(
        column![
            text("CPU & Thermal Oscilloscope (GHz, Beban % & Suhu °C)")
                .size(13)
                .color(theme::TEXT_PRIMARY),
            common::tabular_text(live_line, 11.2, theme::ACCENT_VOLT),
            axis_top,
            state.oscilloscope.view(),
            axis_bot,
            legend,
        ]
        .spacing(5)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([12, 14])
    .style(theme::card_style)
    .into()
}

fn legend_dot<'a>(color: Color, label: String) -> Element<'a, Message> {
    row![
        container(text("").size(1))
            .width(Length::Fixed(8.0))
            .height(Length::Fixed(8.0))
            .style(theme::fill_bar_style(color)),
        text(label).size(10.8).color(theme::TEXT_MUTED),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
    .into()
}

fn build_right_metrics(state: &UiState) -> Element<'_, Message> {
    let mem = &state.telemetry.memory;
    let ram_color = theme::ram_status_color(mem.load_percent);

    let ram_card = container(
        column![
            text("Kondisi RAM").size(11.5).color(theme::TEXT_SECONDARY),
            common::tabular_text(
                format!("{:.1} / {:.1} GB", mem.used_gb(), mem.total_gb()),
                15.0,
                ram_color,
            ),
            text(format!(
                "{}% terpakai • {:.1} GB bebas",
                mem.load_percent,
                mem.available_gb()
            ))
            .size(10.8)
            .color(theme::TEXT_SECONDARY),
            common::progress_bar(mem.load_percent as f32 / 100.0, ram_color, 5.0),
        ]
        .spacing(4),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(theme::card_style);

    let (power_title, power_sub, power_color) = match &state.live_power {
        Some(lp) => {
            let accent = match lp.matched_profile {
                Some(PowerProfile::BatteryEco) => theme::ACCENT_GREEN,
                Some(PowerProfile::PerformanceGaming) => theme::ACCENT_AMBER,
                Some(PowerProfile::OverclockSustained) => theme::ACCENT_RED,
                _ => theme::ACCENT_BLUE,
            };
            (
                lp.detected_mode_label.clone(),
                lp.summary_detail(),
                accent,
            )
        }
        None => (
            "Mendeteksi...".into(),
            "Membaca pengaturan power...".into(),
            theme::ACCENT_VOLT,
        ),
    };

    let power_card = container(
        column![
            text("Power Plan Aktif")
                .size(11.5)
                .color(theme::TEXT_SECONDARY),
            text(power_title).size(14).color(power_color),
            text(power_sub).size(10.8).color(theme::TEXT_SECONDARY),
        ]
        .spacing(3),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(theme::card_style);

    let auto_on = state.memory_form.auto_clean_enabled;
    let auto_sub = if auto_on {
        format!(
            ">= {}% tiap {} mnt • {}",
            state.settings.auto_clean_threshold_percent,
            state.settings.auto_clean_interval_minutes,
            state.last_auto_clean_label
        )
    } else {
        "Pembersihan manual saja".into()
    };

    let auto_card = container(
        column![
            text("Auto-Cleaner & Notif")
                .size(11.5)
                .color(theme::TEXT_SECONDARY),
            text(if auto_on {
                "Aktif (Background)"
            } else {
                "Nonaktif"
            })
            .size(14)
            .color(if auto_on {
                theme::ACCENT_GREEN
            } else {
                theme::TEXT_MUTED
            }),
            text(auto_sub).size(10.8).color(theme::TEXT_SECONDARY),
        ]
        .spacing(3),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(theme::card_style);

    column![ram_card, power_card, auto_card]
        .spacing(8)
        .width(Length::Fill)
        .into()
}

fn mode_card(state: &UiState, profile: PowerProfile) -> Element<'_, Message> {
    let preset = state.effective_presets.get(&profile);
    let (pl1, pl2, is_custom, win_epp) = preset
        .map(|p| (p.pl1_watts, p.pl2_watts, p.is_custom_override, p.win_epp))
        .unwrap_or((15, 25, false, 50));

    let (icon_kind, accent, tag_prefix, title, desc, btn_prefix, perf_ratio, eff_ratio) =
        match profile {
            PowerProfile::BatteryEco => (
                IconKind::Battery,
                theme::ACCENT_GREEN,
                "Quiet ",
                "Hemat Baterai (Quiet)",
                format!("PL1 {pl1}W / PL2 {pl2}W • WinEPP {win_epp} • Kipas senyap & suhu adem."),
                "Terapkan Hemat",
                0.45f32,
                0.95f32,
            ),
            PowerProfile::BalancedDaily => (
                IconKind::Balance,
                theme::ACCENT_BLUE,
                "Sweet ",
                "Harian Seimbang",
                format!("PL1 {pl1}W / PL2 {pl2}W • WinEPP {win_epp} • Kerja, browsing & coding mulus."),
                "Terapkan Seimbang",
                0.72,
                0.72,
            ),
            PowerProfile::PerformanceGaming => (
                IconKind::Spark,
                theme::ACCENT_AMBER,
                "Turbo ",
                "Performa / Gaming",
                format!("PL1 {pl1}W / PL2 {pl2}W • WinEPP {win_epp} • iGPU Max & Active Cooling."),
                "Terapkan Performa",
                0.88,
                0.40,
            ),
            PowerProfile::OverclockSustained => (
                IconKind::Bolt,
                theme::ACCENT_RED,
                "OC ",
                "Overclock Performa (Cooler Optimal)",
                format!("PL1 {pl1}W / PL2 {pl2}W • Min/Max 100% • WinEPP {win_epp} & ASPM Off."),
                "Aktifkan Overclock",
                1.00,
                0.20,
            ),
        };

    let tag_text = format!(
        "{}{}W/{}W",
        if is_custom { "Custom " } else { tag_prefix },
        pl1,
        pl2
    );

    let is_active = state
        .live_power
        .as_ref()
        .and_then(|p| p.matched_profile)
        == Some(profile);

    let top_row = row![
        icons::icon(icon_kind, accent, 18.0),
        space::horizontal(),
        button(text("Edit").size(10.5).color(theme::TEXT_SECONDARY))
            .padding([3, 9])
            .style(theme::secondary_button)
            .on_press(Message::OpenPresetEditor(profile)),
        container(common::tabular_text(tag_text, 10.5, accent))
            .padding([3, 8])
            .style(theme::inset_box_style),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let measured = match state.measured_profile_ghz.get(&profile) {
        Some((ghz, load)) => format!("Terukur saat aktif: {ghz:.2} GHz ({load:.0}% load)"),
        None => "Terukur di sesi ini: belum diuji".into(),
    };

    let mini_perf = row![
        text("Target Clock / Boost")
            .size(10.5)
            .color(theme::TEXT_MUTED)
            .width(Length::Fixed(134.0)),
        common::progress_bar(perf_ratio, accent, 5.0),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mini_eff = row![
        text("Efisiensi Baterai / Suhu")
            .size(10.5)
            .color(theme::TEXT_MUTED)
            .width(Length::Fixed(134.0)),
        common::progress_bar(eff_ratio, theme::ACCENT_GREEN, 5.0),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let apply_btn = button(text(format!("{btn_prefix} ({pl1}W/{pl2}W)")).size(12))
        .width(Length::Fill)
        .padding([7, 12])
        .style(theme::accent_button(accent, accent))
        .on_press_maybe((!state.is_busy).then_some(Message::ApplyProfile(profile)));

    let content = column![
        top_row,
        text(title).size(13.5).color(theme::TEXT_PRIMARY),
        text(desc).size(11.2).color(theme::TEXT_SECONDARY),
        mini_perf,
        mini_eff,
        common::tabular_text(measured, 10.8, theme::TEXT_MUTED),
        apply_btn,
    ]
    .spacing(6)
    .width(Length::Fill);

    let card = container(content).width(Length::Fill).padding([12, 14]);
    if is_active {
        card.style(theme::card_highlighted_style(accent)).into()
    } else {
        card.style(theme::card_style).into()
    }
}
