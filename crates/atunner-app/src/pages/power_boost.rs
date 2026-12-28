//! Page 3: Power & Boost — Ultra-Clean Phantom Obsidian Pitch-Black (#000000) Matte UI.
//! Minimal containers, zero duplicate controls, clean lock overlay when Tier-2 tool is absent.

use atunner_core::hardware::RyzenSkuClass;
use atunner_core::security::OfficialUrl;
use iced::border::Radius;
use iced::widget::{button, column, container, opaque, row, space, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::pages::common::{self, FONT_BOLD};
use crate::state::{Message, UiState, VendorField};
use crate::theme;
use crate::widgets::icons::{self, IconKind};

pub fn view(state: &UiState) -> Element<'_, Message> {
    if state.hardware.is_amd() && state.hardware.ryzen_sku.is_some() {
        view_amd_ryzenadj(state)
    } else if state.hardware.is_intel() {
        view_intel_throttlestop(state)
    } else {
        view_tier1_only(state)
    }
}

fn ac_dc_auto_switch_strip(state: &UiState) -> Option<Element<'_, Message>> {
    if !state.telemetry.has_battery {
        return None;
    }
    Some(
        column![
            common::toggle_row(
                "Otomatis Hemat Baterai (AC <-> DC)",
                "Beralih ke Hemat Baterai saat charger dicabut",
                state.settings.auto_switch_on_battery,
                Message::ToggleAutoSwitchBattery,
                true,
            ),
            common::divider(),
        ]
        .spacing(16)
        .width(Length::Fill)
        .into(),
    )
}

fn view_tier1_only(state: &UiState) -> Element<'_, Message> {
    let hw = &state.hardware;
    let body = common::group_card(
        "Tier-1 Universal",
        column![
            text(format!(
                "{} berjalan penuh lewat Windows PowerProf (Dashboard & CPU & Layar).",
                if hw.cpu_name.trim().is_empty() {
                    "Prosesor ini"
                } else {
                    hw.cpu_name.as_str()
                }
            ))
            .size(12.5)
            .color(theme::TEXT_SECONDARY),
            button(text("Buka CPU & Layar").size(12.5).font(FONT_BOLD))
                .padding([11, 20])
                .style(theme::phantom_pill_primary_button)
                .on_press(Message::SelectPage(crate::state::Page::CpuDisplay)),
        ]
        .spacing(14)
        .into(),
    );

    let mut sections: Vec<Element<'_, Message>> =
        vec![common::page_header("Power & Boost", "Kontrol daya prosesor")];
    if let Some(strip) = ac_dc_auto_switch_strip(state) {
        sections.push(strip);
    }
    sections.push(body);
    common::stagger_column(state.page_anim_t, sections)
}

fn view_intel_throttlestop(state: &UiState) -> Element<'_, Message> {
    let hw = &state.hardware;
    let f = &state.vendor_form;
    let available = state.vendor_status.available;
    let base_tdp = hw.baseline_tdp_watts.max(15);
    let max_mult = hw.max_turbo_multiplier.max(42);

    let mut header_actions = row![
        button(text("Kalibrasi 15 Detik").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
            .padding(common::BTN_SECONDARY_PAD)
            .style(theme::phantom_pill_secondary_button)
            .on_press_maybe((!state.is_busy).then_some(Message::StartCalibration)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if available {
        header_actions = header_actions.push(
            button(text("Terapkan & Restart").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding(common::BTN_PRIMARY_PAD)
                .style(theme::phantom_pill_primary_button)
                .on_press_maybe(
                    (!state.is_busy).then_some(Message::ApplyVendorTuning { restart_tool: true }),
                ),
        );
    }

    let header = row![
        text("Power & Boost")
            .size(common::PAGE_TITLE_SIZE)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY)
            .width(Length::Fill),
        header_actions,
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let q_p1 = base_tdp;
    let q_p2 = (base_tdp as f64 * 1.65).round() as u32;
    let b_p1 = if base_tdp <= 15 { 25 } else { base_tdp };
    let b_p2 = if base_tdp <= 15 {
        44
    } else {
        (base_tdp as f64 * 1.95).round() as u32
    };
    let g_p1 = if base_tdp <= 15 {
        35
    } else {
        (base_tdp as f64 * 1.35).round() as u32
    };
    let g_p2 = if base_tdp <= 15 {
        44
    } else {
        (base_tdp as f64 * 2.25).round() as u32
    };
    let o_p1 = if base_tdp <= 15 {
        44
    } else {
        (base_tdp as f64 * 1.62).round() as u32
    };
    let o_p2 = if base_tdp <= 15 {
        51
    } else {
        (base_tdp as f64 * 2.35).round() as u32
    };

    let quick_presets = row![
        quick_preset_btn(
            format!("Quiet {q_p1}W/{q_p2}W"),
            available,
            VendorField::LoadQuickPreset {
                pl1: q_p1,
                pl2: q_p2,
                slow: (q_p1 + q_p2) / 2,
                sst_min: 1,
                sst_max: max_mult,
                tctl: 85,
                epp: 168,
            },
        ),
        quick_preset_btn(
            format!("Sweet {b_p1}W/{b_p2}W"),
            available,
            VendorField::LoadQuickPreset {
                pl1: b_p1,
                pl2: b_p2,
                slow: (b_p1 + b_p2) / 2,
                sst_min: 1,
                sst_max: max_mult,
                tctl: 85,
                epp: 90,
            },
        ),
        quick_preset_btn(
            format!("Performa {g_p1}W/{g_p2}W"),
            available,
            VendorField::LoadQuickPreset {
                pl1: g_p1,
                pl2: g_p2,
                slow: (g_p1 + g_p2) / 2,
                sst_min: 12,
                sst_max: max_mult,
                tctl: 90,
                epp: 0,
            },
        ),
        quick_preset_btn(
            format!("OC {o_p1}W/{o_p2}W"),
            available,
            VendorField::LoadQuickPreset {
                pl1: o_p1,
                pl2: o_p2,
                slow: (o_p1 + o_p2) / 2,
                sst_min: 30.min(max_mult),
                sst_max: max_mult,
                tctl: 92,
                epp: 0,
            },
        ),
    ]
    .spacing(10)
    .width(Length::Fill);

    let inputs = column![
        row![
            common::labeled_input_enabled(
                "PL1 Sustained (Watt)",
                &f.pl1_text,
                "25",
                available,
                |v| Message::VendorChanged(VendorField::Pl1(v)),
            ),
            common::labeled_input_enabled(
                "PL2 Boost (Watt)",
                &f.pl2_text,
                "44",
                available,
                |v| Message::VendorChanged(VendorField::Pl2(v)),
            ),
        ]
        .spacing(14),
        row![
            common::labeled_input_enabled(
                "SpeedShift Min",
                &f.sst_min_text,
                "1",
                available,
                |v| Message::VendorChanged(VendorField::SstMin(v)),
            ),
            common::labeled_input_enabled(
                "SpeedShift Max",
                &f.sst_max_text,
                "42",
                available,
                |v| Message::VendorChanged(VendorField::SstMax(v)),
            ),
            common::labeled_input_enabled(
                "SpeedShift EPP (0–255)",
                &f.ts_epp_text,
                "90",
                available,
                |v| Message::VendorChanged(VendorField::TsEpp(v)),
            ),
        ]
        .spacing(14),
    ]
    .spacing(12);

    let toggles = column![
        toggle_or_locked(
            "Sinkronisasi MMIO",
            "Menyamakan batas daya bawaan perangkat dengan pengaturan PL1 dan PL2",
            f.sync_mmio,
            available,
            |v| Message::VendorChanged(VendorField::SyncMmio(v)),
            false,
        ),
        toggle_or_locked(
            "Clamp Power Limit",
            "Disarankan nonaktif agar performa prosesor tidak dibatasi secara paksa",
            f.clamp_pl,
            available,
            |v| Message::VendorChanged(VendorField::ClampPl(v)),
            false,
        ),
        toggle_or_locked(
            "Terapkan Otomatis Saat Startup",
            "Mengaktifkan konfigurasi daya terakhir secara otomatis saat aplikasi dibuka",
            f.auto_apply_startup,
            available,
            |v| Message::VendorChanged(VendorField::AutoApplyStartup(v)),
            true,
        ),
    ]
    .spacing(10);

    let mut inner_col = column![quick_presets, inputs, common::divider(), toggles]
        .spacing(16)
        .width(Length::Fill);

    if available {
        let resolved = state
            .vendor_status
            .executable_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| f.path_text.clone());

        let footer_row = row![
            text(resolved).size(11.2).color(theme::TEXT_MUTED).width(Length::Fill),
            button(text("Ganti File").size(11.5))
                .padding([5, 10])
                .style(theme::phantom_ghost_link)
                .on_press(Message::PickVendorBinary),
            button(text("Simpan .ini Saja").size(11.5).font(FONT_BOLD))
                .padding([8, 14])
                .style(theme::phantom_pill_secondary_button)
                .on_press_maybe(
                    (!state.is_busy).then_some(Message::ApplyVendorTuning {
                        restart_tool: false,
                    }),
                ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        inner_col = inner_col.push(common::divider()).push(footer_row);
    }

    let section = tier2_surface(
        "Intel ThrottleStop",
        "ThrottleStop.exe",
        available,
        OfficialUrl::ThrottleStopDownload,
        inner_col.into(),
    );

    let mut sections: Vec<Element<'_, Message>> = vec![header.into()];
    if let Some(strip) = ac_dc_auto_switch_strip(state) {
        sections.push(strip);
    }
    sections.push(section);
    common::stagger_column(state.page_anim_t, sections)
}

fn view_amd_ryzenadj(state: &UiState) -> Element<'_, Message> {
    let hw = &state.hardware;
    let f = &state.vendor_form;
    let available = state.vendor_status.available;
    let sku = hw.ryzen_sku.unwrap_or(RyzenSkuClass::RyzenU);
    let b = sku.safe_bounds();
    let (s_min, s_max) = b.stapm;
    let (_sl_min, sl_max) = b.slow;
    let (f_min, f_max) = b.fast;
    let (t_min, t_max) = b.tctl;
    let t_def = b.default_tctl_c;

    let mut header_actions = row![
        button(text("Kalibrasi 15 Detik").size(12.5).font(FONT_BOLD))
            .padding([11, 18])
            .style(theme::phantom_pill_secondary_button)
            .on_press_maybe((!state.is_busy).then_some(Message::StartCalibration)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if available {
        header_actions = header_actions.push(
            button(text("Terapkan RyzenAdj").size(12.5).font(FONT_BOLD))
                .padding([11, 22])
                .style(theme::phantom_pill_primary_button)
                .on_press_maybe(
                    (!state.is_busy).then_some(Message::ApplyVendorTuning { restart_tool: true }),
                ),
        );
    }

    let header = row![
        column![
            text("Power & Boost")
                .size(26.0)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(format!(
                "{} • STAPM {s_min}–{s_max}W • TCTL {t_min}–{t_max}°C",
                sku.label()
            ))
            .size(12.5)
            .color(theme::TEXT_MUTED),
        ]
        .spacing(4)
        .width(Length::Fill),
        header_actions,
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let eco_s = s_min.max(12);
    let eco_f = f_min.max(eco_s + 5);
    let bal_s = ((s_min + s_max) / 2).clamp(s_min, s_max);
    let bal_f = ((f_min + f_max) / 2).clamp(bal_s, f_max);
    let perf_s = (s_max * 85 / 100).clamp(s_min, s_max);
    let perf_f = (f_max * 90 / 100).clamp(perf_s, f_max);
    let eco_t = (t_min + 5).min(t_max);
    let perf_t = t_max.saturating_sub(2).max(t_min);

    let quick_presets = row![
        quick_preset_btn(
            format!("Quiet {eco_s}W/{eco_f}W"),
            available,
            VendorField::LoadQuickPreset {
                pl1: eco_s,
                pl2: eco_f,
                slow: (eco_s + eco_f) / 2,
                sst_min: 1,
                sst_max: 43,
                tctl: eco_t,
                epp: 168,
            },
        ),
        quick_preset_btn(
            format!("Seimbang {bal_s}W/{bal_f}W"),
            available,
            VendorField::LoadQuickPreset {
                pl1: bal_s,
                pl2: bal_f,
                slow: (bal_s + bal_f) / 2,
                sst_min: 1,
                sst_max: 43,
                tctl: t_def,
                epp: 90,
            },
        ),
        quick_preset_btn(
            format!("Performa {perf_s}W/{perf_f}W"),
            available,
            VendorField::LoadQuickPreset {
                pl1: perf_s,
                pl2: perf_f,
                slow: (perf_s + perf_f) / 2,
                sst_min: 12,
                sst_max: 45,
                tctl: perf_t,
                epp: 0,
            },
        ),
        quick_preset_btn(
            format!("Max Safe {s_max}W/{f_max}W"),
            available,
            VendorField::LoadQuickPreset {
                pl1: s_max,
                pl2: f_max,
                slow: sl_max.min(f_max).max(s_max),
                sst_min: 20,
                sst_max: 48,
                tctl: t_max,
                epp: 0,
            },
        ),
    ]
    .spacing(10)
    .width(Length::Fill);

    let inputs = column![
        row![
            common::labeled_input_enabled(
                "STAPM Sustained (Watt)",
                &f.pl1_text,
                "25",
                available,
                |v| Message::VendorChanged(VendorField::Pl1(v)),
            ),
            common::labeled_input_enabled(
                "SLOW PPT (Watt)",
                &f.slow_text,
                "30",
                available,
                |v| Message::VendorChanged(VendorField::Slow(v)),
            ),
        ]
        .spacing(14),
        row![
            common::labeled_input_enabled(
                "FAST PPT Boost (Watt)",
                &f.pl2_text,
                "35",
                available,
                |v| Message::VendorChanged(VendorField::Pl2(v)),
            ),
            common::labeled_input_enabled(
                "TCTL Temp Limit (°C)",
                &f.tctl_text,
                "85",
                available,
                |v| Message::VendorChanged(VendorField::Tctl(v)),
            ),
        ]
        .spacing(14),
    ]
    .spacing(12);

    let auto_toggle = toggle_or_locked(
        "Auto-Apply Saat Startup",
        "Terapkan preset terakhir saat aplikasi dibuka",
        f.auto_apply_startup,
        available,
        |v| Message::VendorChanged(VendorField::AutoApplyStartup(v)),
        true,
    );

    let mut inner_col = column![quick_presets, inputs, common::divider(), auto_toggle]
        .spacing(16)
        .width(Length::Fill);

    if available {
        let resolved = state
            .vendor_status
            .executable_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| f.path_text.clone());

        let footer_row = row![
            text(resolved).size(11.2).color(theme::TEXT_MUTED).width(Length::Fill),
            button(text("Ganti File").size(11.5))
                .padding([5, 10])
                .style(theme::phantom_ghost_link)
                .on_press(Message::PickVendorBinary),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        inner_col = inner_col.push(common::divider()).push(footer_row);
    }

    let section = tier2_surface(
        "AMD RyzenAdj",
        "ryzenadj.exe",
        available,
        OfficialUrl::RyzenAdjReleases,
        inner_col.into(),
    );

    let mut sections: Vec<Element<'_, Message>> = vec![header.into()];
    if let Some(strip) = ac_dc_auto_switch_strip(state) {
        sections.push(strip);
    }
    sections.push(section);
    common::stagger_column(state.page_anim_t, sections)
}

/// Single clean surface: either fully interactive, or cleanly veiled with a minimal lock overlay.
fn tier2_surface<'a>(
    title: &'a str,
    tool_exe: &'a str,
    unlocked: bool,
    download_url: OfficialUrl,
    inner: Element<'a, Message>,
) -> Element<'a, Message> {
    let base_surface = container(
        column![
            row![
                text(title)
                    .size(15.5)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
                space::horizontal(),
                text(if unlocked { "Aktif" } else { "Opsional" })
                    .size(11.5)
                    .color(if unlocked {
                        theme::ACCENT_PHANTOM
                    } else {
                        theme::TEXT_MUTED
                    }),
            ]
            .align_y(Alignment::Center),
            inner,
        ]
        .spacing(16)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([22, 24])
    .style(theme::phantom_surface_style);

    if unlocked {
        return base_surface.into();
    }

    let lock_overlay = opaque(
        container(
            column![
                icons::icon(IconKind::Lock, theme::ACCENT_PHANTOM, 30.0),
                text(format!("Butuh {tool_exe}"))
                    .size(17.0)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
                text("Kontrol batas Watt (PL1/PL2) memerlukan aplikasi eksternal.")
                    .size(12.5)
                    .color(theme::TEXT_SECONDARY),
                row![
                    button(text("Pilih File...").size(12.5).font(FONT_BOLD))
                        .padding([11, 22])
                        .style(theme::phantom_pill_primary_button)
                        .on_press(Message::PickVendorBinary),
                    button(text("Unduh Resmi").size(12.5).font(FONT_BOLD))
                        .padding([11, 18])
                        .style(theme::phantom_pill_secondary_button)
                        .on_press(Message::OpenOfficialUrl(download_url)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(24)
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.84))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.06),
                width: 1.0,
                radius: Radius::from(26.0),
            },
            ..Default::default()
        }),
    );

    stack![base_surface, lock_overlay]
        .width(Length::Fill)
        .into()
}

fn toggle_or_locked<'a>(
    title: &'a str,
    desc: &'a str,
    checked: bool,
    unlocked: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
    is_last: bool,
) -> Element<'a, Message> {
    if unlocked {
        common::toggle_row(title, desc, checked, on_toggle, is_last)
    } else {
        common::toggle_row_disabled(title, desc, checked, is_last)
    }
}

fn quick_preset_btn<'a>(label: String, unlocked: bool, field: VendorField) -> Element<'a, Message> {
    button(
        container(text(label).size(12.0).font(FONT_BOLD))
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .width(Length::Fill)
    .padding([11, 12])
    .style(theme::phantom_secondary_button)
    .on_press_maybe(unlocked.then_some(Message::VendorChanged(field)))
    .into()
}
