//! Page 0: Dashboard — Ultra-Clean Phantom Obsidian Pitch-Black (#000000).
//! Minimal containers, smooth glowing curves, editorial dividers, strict 3-color palette.

use atunner_core::legacy_mode::{build_legacy_mode_plan, diagnose_bottleneck, BottleneckKind};
use atunner_core::power::PowerProfile;
use iced::font::Weight;
use iced::widget::{button, column, container, mouse_area, row, space, text};
use iced::{mouse, Alignment, Color, Element, Font, Length};

use crate::pages::common;
use crate::state::{Message, UiState};
use crate::theme;
use crate::widgets::icons::{self, IconKind};

const FONT_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

const FONT_MONO_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::MONOSPACE
};

pub fn view(state: &UiState) -> Element<'_, Message> {
    let mut sections: Vec<Element<'_, Message>> = Vec::with_capacity(5);

    // 1. Update Banner (only when a newer GitHub Release exists)
    if let Some(ref up) = state.update_result {
        if up.update_available {
            let banner = container(
                row![
                    text(format!(
                        "Update v{} tersedia (saat ini v{})",
                        up.latest_version, up.current_version
                    ))
                    .size(13.0)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_PRIMARY)
                    .width(Length::Fill),
                    button(text("Download").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                        .padding(common::BTN_PRIMARY_PAD)
                        .style(theme::phantom_pill_primary_button)
                        .on_press(Message::OpenUpdateUrl(up.release_url.clone())),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([16, 22])
            .style(theme::phantom_card_active_style);

            sections.push(
                mouse_area(banner)
                    .on_press(Message::OpenUpdateUrl(up.release_url.clone()))
                    .interaction(mouse::Interaction::Pointer)
                    .into(),
            );
        }
    }

    // 2. Borderless Phantom Portfolio Hero (floating directly on #000000)
    sections.push(build_hero_header(state));

    // 3. Single Sleek Full-Width Smooth Oscilloscope Surface
    sections.push(build_oscilloscope_surface(state));

    // 4. Borderless 4-Column Editorial Live Metrics Strip with subtle hairlines
    sections.push(build_metrics_strip(state));

    // 5. Mode Lancar Harian / Legacy Rescue Card
    sections.push(build_legacy_mode_card(state));

    // 6. Mode Performa — 4 Ultra-Plump Phantom Tiles in 1 Row
    let preset_section = column![
        row![
            text("Mode Performa")
                .size(common::SECTION_TITLE_SIZE)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            space::horizontal(),
            text(compare_label(state))
                .size(12.0)
                .color(theme::TEXT_MUTED),
        ]
        .align_y(Alignment::Center),
        row![
            mode_tile(state, PowerProfile::BatteryEco),
            mode_tile(state, PowerProfile::BalancedDaily),
            mode_tile(state, PowerProfile::PerformanceGaming),
            mode_tile(state, PowerProfile::OverclockSustained),
        ]
        .spacing(16)
        .width(Length::Fill),
    ]
    .spacing(14)
    .width(Length::Fill);
    sections.push(preset_section.into());

    common::stagger_column(state.page_anim_t, sections)
}

fn build_legacy_mode_card(state: &UiState) -> Element<'_, Message> {
    let lm = &state.legacy_mode;
    let has_hdd = lm.has_hdd.unwrap_or(false);
    let plan = build_legacy_mode_plan(&state.hardware, has_hdd);

    let top_ram_app = state
        .task_manager
        .processes
        .iter()
        .max_by(|a, b| a.memory_mb.total_cmp(&b.memory_mb))
        .map(|p| (p.name.as_str(), p.memory_mb / 1024.0));

    let diag = diagnose_bottleneck(
        &state.telemetry,
        &state.hardware,
        has_hdd,
        state.task_manager.total_disk_mbs,
        top_ram_app,
    );

    let diag_color = match diag.kind {
        BottleneckKind::ThermalThrottling | BottleneckKind::RamPressure => theme::ACCENT_AMBER,
        BottleneckKind::DiskIoBusy => theme::TEXT_PRIMARY,
        BottleneckKind::Healthy => theme::ACCENT_PHANTOM,
    };

    let storage_badge = match lm.has_hdd {
        Some(true) => " • HDD",
        Some(false) => " • SSD",
        None => "",
    };

    let badge_text = format!("{}{}", state.hardware.tier_summary(), storage_badge);

    let mut actions = row![
        button(
            text(if lm.active {
                "Terapkan Ulang Mode Lancar"
            } else {
                "Aktifkan Mode Lancar Harian"
            })
            .size(common::BTN_TEXT_SIZE)
            .font(FONT_BOLD),
        )
        .padding(common::BTN_PRIMARY_PAD)
        .style(theme::phantom_pill_primary_button)
        .on_press_maybe((!state.is_busy).then_some(Message::ApplyLegacyMode)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if lm.snapshot.is_some() {
        actions = actions.push(
            button(text("Kembalikan Semula").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding([12, 18])
                .style(theme::phantom_pill_secondary_button)
                .on_press_maybe((!state.is_busy).then_some(Message::RestoreLegacyMode)),
        );
    }

    container(
        column![
            row![
                text("Mode Lancar Harian")
                    .size(common::SECTION_TITLE_SIZE)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
                container(
                    text(badge_text)
                        .size(11.0)
                        .font(FONT_BOLD)
                        .color(theme::ACCENT_PHANTOM),
                )
                .padding([4, 10])
                .style(theme::phantom_accent_pill_style),
                space::horizontal(),
                if lm.active {
                    text("AKTIF")
                        .size(11.5)
                        .font(FONT_BOLD)
                        .color(theme::ACCENT_PHANTOM)
                } else {
                    text("Siap digunakan").size(11.5).color(theme::TEXT_MUTED)
                },
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            text(diag.headline)
                .size(13.5)
                .font(FONT_BOLD)
                .color(diag_color),
            text(format!("{}  {}", diag.suggestion, plan.honest_advice))
                .size(12.0)
                .color(theme::TEXT_SECONDARY),
            actions,
        ]
        .spacing(10)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([20, 24])
    .style(if lm.active {
        theme::phantom_card_active_style
    } else {
        theme::phantom_surface_style
    })
    .into()
}

fn build_hero_header(state: &UiState) -> Element<'_, Message> {
    let snap = &state.telemetry;
    let active_mode = state
        .live_power
        .as_ref()
        .map(|p| p.detected_mode_label.as_str())
        .unwrap_or("Mendeteksi mode...");

    let left = column![
        row![
            text(format!("{:.2} GHz", snap.current_ghz()))
                .size(48.0)
                .font(FONT_MONO_BOLD)
                .color(theme::TEXT_PRIMARY),
            column![
                row![
                    container(
                        text(format!("{:.0}% LOAD", snap.load_percent))
                            .size(11.5)
                            .font(FONT_BOLD)
                            .color(theme::ACCENT_PHANTOM),
                    )
                    .padding([5, 12])
                    .style(theme::phantom_accent_pill_style),
                    row![
                        container(text("").size(1))
                            .width(Length::Fixed(6.0))
                            .height(Length::Fixed(6.0))
                            .style(theme::fill_bar_style(theme::ACCENT_PHANTOM)),
                        text(active_mode)
                            .size(12.5)
                            .font(FONT_BOLD)
                            .color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
                text(&state.hardware.platform_class)
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(5),
        ]
        .spacing(18)
        .align_y(Alignment::Center),
    ]
    .width(Length::Fill);

    let actions = row![
        button(
            row![
                icons::icon(IconKind::Balance, theme::TEXT_PRIMARY, 15.0),
                text("Auto-Setup").size(common::BTN_TEXT_SIZE).font(FONT_BOLD),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(common::BTN_SECONDARY_PAD)
        .style(theme::phantom_pill_secondary_button)
        .on_press_maybe((!state.is_busy).then_some(Message::RunSafeAutoSetup)),
        button(
            row![
                icons::icon(IconKind::Spark, theme::TEXT_ON_ACCENT, 15.0),
                text("Optimasi Cepat")
                    .size(common::BTN_TEXT_SIZE)
                    .font(FONT_BOLD),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(common::BTN_PRIMARY_PAD)
        .style(theme::phantom_pill_primary_button)
        .on_press_maybe((!state.is_busy).then_some(Message::RunQuickOptimize)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    row![left, actions]
        .spacing(20)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn build_oscilloscope_surface(state: &UiState) -> Element<'_, Message> {
    let legend = row![
        legend_dot(theme::ACCENT_PHANTOM, "CPU Load %".into()),
        legend_dot(
            theme::TEXT_PRIMARY,
            format!("Clock (0–{:.1} GHz)", state.oscilloscope.max_ghz()),
        ),
        legend_dot(theme::TEXT_SECONDARY, "Suhu °C".into()),
    ]
    .spacing(18)
    .align_y(Alignment::Center);

    container(
        column![state.oscilloscope.view(), legend]
            .spacing(12)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([20, 24])
    .style(theme::phantom_surface_style)
    .into()
}

fn build_metrics_strip(state: &UiState) -> Element<'_, Message> {
    let snap = &state.telemetry;
    let mem = &snap.memory;

    let temp_val = snap
        .temp_celsius
        .map(|t| format!("{t:.0}°C"))
        .unwrap_or_else(|| "--°C".into());
    let temp_sub = match snap.temp_celsius {
        Some(t) if t >= 85.0 => "Tinggi — jaga sirkulasi",
        Some(t) if t >= 70.0 => "Hangat normal",
        Some(_) => "Suhu optimal",
        None => "Sensor tidak tersedia",
    };

    let power_src = if !snap.has_battery {
        "AC • PC Desktop".to_string()
    } else if snap.is_on_ac {
        format!("AC • Baterai {}%", snap.battery_percent)
    } else {
        format!("Baterai • {}%", snap.battery_percent)
    };

    let auto_on = state.memory_form.auto_clean_enabled;
    let auto_val = if auto_on { "Aktif" } else { "Nonaktif" };
    let auto_sub = if auto_on {
        format!(
            ">= {}% tiap {} mnt",
            state.settings.auto_clean_threshold_percent,
            state.settings.auto_clean_interval_minutes
        )
    } else {
        "Pembersihan manual".into()
    };

    // Column 1: RAM with sleek pill bar
    let ram_col = column![
        row![
            text("MEMORI RAM")
                .size(10.5)
                .font(FONT_BOLD)
                .color(theme::TEXT_MUTED),
            space::horizontal(),
            text(format!("{}%", mem.load_percent))
                .size(12.0)
                .font(FONT_MONO_BOLD)
                .color(theme::ACCENT_PHANTOM),
        ]
        .align_y(Alignment::Center),
        row![
            text(format!("{:.1}", mem.used_gb()))
                .size(28.0)
                .font(FONT_MONO_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(format!("/ {:.1} GB", mem.total_gb()))
                .size(13.0)
                .font(Font::MONOSPACE)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        common::progress_bar(
            mem.load_percent as f32 / 100.0,
            theme::ACCENT_PHANTOM,
            6.0,
        ),
    ]
    .spacing(6)
    .width(Length::FillPortion(13));

    let temp_col = metric_column("SUHU CPU", temp_val, temp_sub.into(), theme::TEXT_PRIMARY);
    let power_col = metric_column(
        "DAYA SISTEM",
        format!("{:.1} W", snap.power_draw_watts),
        power_src,
        theme::TEXT_PRIMARY,
    );
    let cleaner_col = metric_column(
        "AUTO-CLEANER",
        auto_val.into(),
        auto_sub,
        if auto_on {
            theme::ACCENT_PHANTOM
        } else {
            theme::TEXT_SECONDARY
        },
    );

    row![
        ram_col,
        v_divider(),
        temp_col,
        v_divider(),
        power_col,
        v_divider(),
        cleaner_col,
    ]
    .spacing(22)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn v_divider<'a>() -> Element<'a, Message> {
    container(text("").size(1))
        .width(Length::Fixed(1.0))
        .height(Length::Fixed(48.0))
        .style(theme::vertical_divider_style)
        .into()
}

fn metric_column<'a>(
    label: &'a str,
    value: String,
    subtitle: String,
    value_color: Color,
) -> Element<'a, Message> {
    column![
        text(label)
            .size(10.5)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED),
        text(value)
            .size(28.0)
            .font(FONT_MONO_BOLD)
            .color(value_color),
        text(subtitle).size(12.0).color(theme::TEXT_SECONDARY),
    ]
    .spacing(4)
    .width(Length::FillPortion(10))
    .into()
}

fn mode_tile(state: &UiState, profile: PowerProfile) -> Element<'_, Message> {
    let preset = state.effective_presets.get(&profile);
    let (pl1, pl2, is_custom, win_epp) = preset
        .map(|p| (p.pl1_watts, p.pl2_watts, p.is_custom_override, p.win_epp))
        .unwrap_or((15, 25, false, 50));

    let is_desktop = !state.telemetry.has_battery;
    let (icon_kind, title, short_desc, perf_ratio) = match profile {
        PowerProfile::BatteryEco => (
            IconKind::Battery,
            if is_desktop { "Hemat Daya" } else { "Hemat Baterai" },
            if is_desktop { "Senyap & hemat listrik" } else { "Senyap & adem" },
            0.42f32,
        ),
        PowerProfile::BalancedDaily => (
            IconKind::Balance,
            "Harian Seimbang",
            "Kerja & coding",
            0.70,
        ),
        PowerProfile::PerformanceGaming => (
            IconKind::Spark,
            "Performa",
            "Gaming & iGPU",
            0.88,
        ),
        PowerProfile::OverclockSustained => (
            IconKind::Bolt,
            "Overclock",
            "Boost penuh",
            1.00,
        ),
    };

    let is_active = state
        .live_power
        .as_ref()
        .and_then(|p| p.matched_profile)
        == Some(profile);

    let icon_color = if is_active {
        theme::ACCENT_PHANTOM
    } else {
        theme::TEXT_PRIMARY
    };

    let top_row = row![
        icons::icon(icon_kind, icon_color, 21.0),
        space::horizontal(),
        button(text("Edit").size(11.5))
            .padding([4, 9])
            .style(theme::phantom_ghost_link)
            .on_press(Message::OpenPresetEditor(profile)),
    ]
    .align_y(Alignment::Center);

    let watt_line = if is_custom {
        format!("Custom {pl1}W / {pl2}W • EPP {win_epp}")
    } else {
        format!("{pl1}W / {pl2}W • EPP {win_epp}")
    };

    let bar_color = if is_active {
        theme::ACCENT_PHANTOM
    } else {
        theme::TEXT_SECONDARY
    };

    let btn_label = if is_active { "✓ Aktif" } else { "Terapkan" };

    let apply_btn = button(
        container(text(btn_label).size(13.0).font(FONT_BOLD))
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .width(Length::Fill)
    .padding([13, 14])
    .style(if is_active {
        theme::phantom_primary_button
    } else {
        theme::phantom_secondary_button
    })
    .on_press_maybe((!state.is_busy).then_some(Message::ApplyProfile(profile)));

    let content = column![
        top_row,
        column![
            text(title)
                .size(16.5)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(short_desc).size(12.0).color(theme::TEXT_SECONDARY),
        ]
        .spacing(3),
        column![
            common::tabular_text(watt_line, 11.2, theme::TEXT_MUTED),
            common::progress_bar(perf_ratio, bar_color, 6.0),
        ]
        .spacing(7),
        apply_btn,
    ]
    .spacing(15)
    .width(Length::Fill);

    let tile = container(content).width(Length::Fill).padding([20, 20]);
    if is_active {
        tile.style(theme::phantom_card_active_style).into()
    } else {
        tile.style(theme::phantom_surface_style).into()
    }
}

fn compare_label(state: &UiState) -> String {
    if state.before_compare.is_empty() {
        String::new()
    } else {
        let cur_mode = state
            .live_power
            .as_ref()
            .map(|p| p.detected_mode_label.as_str())
            .unwrap_or("...");
        format!(
            "Sebelum: {}  ->  Sesudah: {} ({:.2} GHz)",
            state.before_compare,
            cur_mode,
            state.telemetry.current_ghz()
        )
    }
}

fn legend_dot<'a>(color: Color, label: String) -> Element<'a, Message> {
    row![
        container(text("").size(1))
            .width(Length::Fixed(8.0))
            .height(Length::Fixed(8.0))
            .style(theme::fill_bar_style(color)),
        text(label).size(11.5).color(theme::TEXT_SECONDARY),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}
