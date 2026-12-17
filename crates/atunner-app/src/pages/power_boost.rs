//! Page 3: Power & Boost — AC <-> DC Auto-Switch + Adaptive Intel ThrottleStop / AMD RyzenAdj.
//! Phantom Obsidian Pitch-Black (#000000) Matte Chunky UI (strict 3-color, minimal containers).

use atunner_core::hardware::RyzenSkuClass;
use atunner_core::security::OfficialUrl;
use iced::widget::{button, column, container, row, space, text, text_input};
use iced::{Alignment, Element, Length};

use crate::pages::common::{self, FONT_BOLD};
use crate::state::{Message, UiState, VendorField};
use crate::theme;

pub fn view(state: &UiState) -> Element<'_, Message> {
    if state.hardware.is_amd() {
        view_amd_ryzenadj(state)
    } else if state.hardware.is_intel() {
        view_intel_throttlestop(state)
    } else {
        view_tier1_only(state)
    }
}

/// Borderless AC <-> DC Auto-Switch strip (moved here from Dashboard).
fn ac_dc_auto_switch_strip(state: &UiState) -> Element<'_, Message> {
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
    .into()
}

fn view_tier1_only(state: &UiState) -> Element<'_, Message> {
    let hw = &state.hardware;
    let body = common::group_card(
        "Tier-1 Universal Aktif",
        column![
            text(format!(
                "CPU terdeteksi: {}. ThrottleStop (Intel) dan RyzenAdj (AMD) tidak berlaku untuk prosesor ini.",
                if hw.cpu_name.trim().is_empty() {
                    "tidak diketahui"
                } else {
                    hw.cpu_name.as_str()
                }
            ))
            .size(12.5)
            .color(theme::TEXT_SECONDARY),
            text(
                "4 Mode Performa di Dashboard dan pengaturan Turbo, EPP, min/max CPU & iGPU di halaman CPU & Layar tetap bekerja penuh."
            )
            .size(12.5)
            .color(theme::TEXT_SECONDARY),
            button(text("Buka CPU & Layar").size(12.5).font(FONT_BOLD))
                .padding([12, 20])
                .style(theme::phantom_pill_primary_button)
                .on_press(Message::SelectPage(crate::state::Page::CpuDisplay)),
        ]
        .spacing(12)
        .into(),
    );

    column![
        common::page_header(
            "Power & Boost",
            "Kontrol otomatis daya AC/DC & batas daya prosesor.",
        ),
        ac_dc_auto_switch_strip(state),
        body,
    ]
    .spacing(22)
    .width(Length::Fill)
    .into()
}

fn view_intel_throttlestop(state: &UiState) -> Element<'_, Message> {
    let hw = &state.hardware;
    let f = &state.vendor_form;
    let base_tdp = hw.baseline_tdp_watts.max(15);
    let max_mult = hw.max_turbo_multiplier.max(42);

    let subtitle = format!("{}W Baseline • {}", base_tdp, hw.platform_class);

    let header = row![
        column![
            text("Power & Boost")
                .size(26.0)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(subtitle).size(12.8).color(theme::TEXT_SECONDARY),
        ]
        .spacing(5)
        .width(Length::Fill),
        row![
            button(text("Kalibrasi 15 Detik").size(12.5).font(FONT_BOLD))
                .padding([12, 18])
                .style(theme::phantom_pill_secondary_button)
                .on_press_maybe((!state.is_busy).then_some(Message::StartCalibration)),
            button(text("Terapkan & Restart").size(13.0).font(FONT_BOLD))
                .padding([12, 22])
                .style(theme::phantom_pill_primary_button)
                .on_press_maybe(
                    (!state.is_busy).then_some(Message::ApplyVendorTuning { restart_tool: true })
                ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let resolved = state
        .vendor_status
        .executable_path
        .as_ref()
        .map(|p| p.display().to_string());
    let status_line = status_strip(
        state.vendor_status.available,
        &state.vendor_status.display_name,
        resolved,
        &format!("Max {}x ({:.1} GHz) • MSR 0x610 + Sync MMIO", max_mult, hw.max_turbo_ghz()),
    );

    let path_row = row![
        text_input(
            "Contoh: C:\\ThrottleStop\\ThrottleStop.exe",
            &f.path_text
        )
        .on_input(|v| Message::VendorChanged(VendorField::Path(v)))
        .padding([10, 14])
        .size(12.5)
        .style(theme::dark_text_input)
        .width(Length::Fill),
        button(text("Pilih File...").size(12.0).font(FONT_BOLD))
            .padding([10, 16])
            .style(theme::phantom_pill_secondary_button)
            .on_press(Message::PickVendorBinary),
        button(text("Unduh Resmi").size(12.0).font(FONT_BOLD))
            .padding([10, 16])
            .style(theme::phantom_pill_secondary_button)
            .on_press(Message::OpenOfficialUrl(OfficialUrl::ThrottleStopDownload)),
    ]
    .spacing(10)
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
            common::labeled_input(
                "Long Power PL1 Sustained (Watt)",
                &f.pl1_text,
                "25",
                |v| Message::VendorChanged(VendorField::Pl1(v)),
            ),
            common::labeled_input(
                "Short Power PL2 Boost (Watt)",
                &f.pl2_text,
                "44",
                |v| Message::VendorChanged(VendorField::Pl2(v)),
            ),
        ]
        .spacing(14),
        row![
            common::labeled_input(
                "SpeedShift Min Multiplier",
                &f.sst_min_text,
                "1",
                |v| Message::VendorChanged(VendorField::SstMin(v)),
            ),
            common::labeled_input(
                "SpeedShift Max Multiplier",
                &f.sst_max_text,
                "42",
                |v| Message::VendorChanged(VendorField::SstMax(v)),
            ),
            common::labeled_input(
                "SpeedShift EPP (0–255)",
                &f.ts_epp_text,
                "90",
                |v| Message::VendorChanged(VendorField::TsEpp(v)),
            ),
        ]
        .spacing(14),
    ]
    .spacing(12);

    let toggles = column![
        common::toggle_row(
            "Sync MMIO",
            "Samakan batas MMIO pabrik dengan PL1/PL2",
            f.sync_mmio,
            |v| Message::VendorChanged(VendorField::SyncMmio(v)),
            false,
        ),
        common::toggle_row(
            "Clamp Power Limit",
            "Disarankan OFF untuk performa maksimal",
            f.clamp_pl,
            |v| Message::VendorChanged(VendorField::ClampPl(v)),
            false,
        ),
        common::toggle_row(
            "Auto-Apply Saat Startup",
            "Terapkan preset terakhir saat aplikasi dibuka",
            f.auto_apply_startup,
            |v| Message::VendorChanged(VendorField::AutoApplyStartup(v)),
            true,
        ),
    ]
    .spacing(10);

    let save_only = row![
        button(text("Simpan ke ThrottleStop.ini Saja").size(12.0).font(FONT_BOLD))
            .padding([11, 18])
            .style(theme::phantom_pill_secondary_button)
            .on_press_maybe(
                (!state.is_busy).then_some(Message::ApplyVendorTuning {
                    restart_tool: false,
                })
            ),
        space::horizontal(),
    ];

    let card = common::group_card(
        "Intel ThrottleStop (Tier-2 Opsional)",
        column![
            status_line,
            common::divider(),
            path_row,
            quick_presets,
            inputs,
            common::divider(),
            toggles,
            save_only,
        ]
        .spacing(16)
        .into(),
    );

    column![header, ac_dc_auto_switch_strip(state), card]
        .spacing(22)
        .width(Length::Fill)
        .into()
}

fn view_amd_ryzenadj(state: &UiState) -> Element<'_, Message> {
    let hw = &state.hardware;
    let f = &state.vendor_form;
    let sku = hw.ryzen_sku.unwrap_or(RyzenSkuClass::RyzenU);
    let b = sku.safe_bounds();
    let (s_min, s_max) = b.stapm;
    let (sl_min, sl_max) = b.slow;
    let (f_min, f_max) = b.fast;
    let (t_min, t_max) = b.tctl;
    let t_def = b.default_tctl_c;

    let subtitle = format!(
        "STAPM / SLOW / FAST PPT & TCTL ({}) + otomatis AC/DC — tanpa driver Ring-0 bawaan.",
        sku.label()
    );

    let header = row![
        column![
            text("Power & Boost")
                .size(26.0)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(subtitle).size(12.8).color(theme::TEXT_SECONDARY),
        ]
        .spacing(5)
        .width(Length::Fill),
        row![
            button(text("Kalibrasi 15 Detik").size(12.5).font(FONT_BOLD))
                .padding([12, 18])
                .style(theme::phantom_pill_secondary_button)
                .on_press_maybe((!state.is_busy).then_some(Message::StartCalibration)),
            button(text("Terapkan RyzenAdj").size(13.0).font(FONT_BOLD))
                .padding([12, 22])
                .style(theme::phantom_pill_primary_button)
                .on_press_maybe(
                    (!state.is_busy).then_some(Message::ApplyVendorTuning { restart_tool: true })
                ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let resolved = state
        .vendor_status
        .executable_path
        .as_ref()
        .map(|p| p.display().to_string());
    let status_line = status_strip(
        state.vendor_status.available,
        &state.vendor_status.display_name,
        resolved,
        &format!(
            "Batas Aman {}: STAPM {s_min}–{s_max}W • SLOW {sl_min}–{sl_max}W • FAST {f_min}–{f_max}W • TCTL {t_min}–{t_max}°C",
            sku.label()
        ),
    );

    let path_row = row![
        text_input("Contoh: C:\\ryzenadj\\ryzenadj.exe", &f.path_text)
            .on_input(|v| Message::VendorChanged(VendorField::Path(v)))
            .padding([10, 14])
            .size(12.5)
            .style(theme::dark_text_input)
            .width(Length::Fill),
        button(text("Pilih File...").size(12.0).font(FONT_BOLD))
            .padding([10, 16])
            .style(theme::phantom_pill_secondary_button)
            .on_press(Message::PickVendorBinary),
        button(text("Unduh Resmi").size(12.0).font(FONT_BOLD))
            .padding([10, 16])
            .style(theme::phantom_pill_secondary_button)
            .on_press(Message::OpenOfficialUrl(OfficialUrl::RyzenAdjReleases)),
    ]
    .spacing(10)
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
            common::labeled_input(
                "STAPM Sustained (Watt)",
                &f.pl1_text,
                "25",
                |v| Message::VendorChanged(VendorField::Pl1(v)),
            ),
            common::labeled_input(
                "SLOW PPT (Watt)",
                &f.slow_text,
                "30",
                |v| Message::VendorChanged(VendorField::Slow(v)),
            ),
        ]
        .spacing(14),
        row![
            common::labeled_input(
                "FAST PPT Boost (Watt)",
                &f.pl2_text,
                "35",
                |v| Message::VendorChanged(VendorField::Pl2(v)),
            ),
            common::labeled_input(
                "TCTL Temp Limit (°C)",
                &f.tctl_text,
                "85",
                |v| Message::VendorChanged(VendorField::Tctl(v)),
            ),
        ]
        .spacing(14),
    ]
    .spacing(12);

    let auto_toggle = common::toggle_row(
        "Auto-Apply RyzenAdj Saat Startup",
        "Otomatis terapkan preset terakhir ke ryzenadj.exe saat aplikasi dibuka.",
        f.auto_apply_startup,
        |v| Message::VendorChanged(VendorField::AutoApplyStartup(v)),
        true,
    );

    let card = common::group_card(
        "AMD RyzenAdj (Tier-2 Opsional)",
        column![
            status_line,
            common::divider(),
            path_row,
            quick_presets,
            inputs,
            common::divider(),
            auto_toggle,
        ]
        .spacing(16)
        .into(),
    );

    column![header, ac_dc_auto_switch_strip(state), card]
        .spacing(22)
        .width(Length::Fill)
        .into()
}

fn status_strip<'a>(
    available: bool,
    adapter_name: &'a str,
    resolved_path: Option<String>,
    detail: &str,
) -> Element<'a, Message> {
    let badge = container(
        text(if available {
            format!("TERHUBUNG • {adapter_name}")
        } else {
            format!("TIER-1 AKTIF • {adapter_name}")
        })
        .size(11.0)
        .font(FONT_BOLD)
        .color(if available {
            theme::ACCENT_PHANTOM
        } else {
            theme::TEXT_SECONDARY
        }),
    )
    .padding([5, 12])
    .style(if available {
        theme::phantom_accent_pill_style
    } else {
        theme::phantom_pill_style
    });

    let mut col = column![
        badge,
        text(detail.to_string())
            .size(12.0)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(6);

    if let Some(p) = resolved_path {
        col = col.push(common::tabular_text(
            format!("Path: {p}"),
            11.2,
            theme::ACCENT_PHANTOM,
        ));
    }

    col.into()
}

fn quick_preset_btn<'a>(label: String, field: VendorField) -> Element<'a, Message> {
    button(
        container(text(label).size(12.0).font(FONT_BOLD))
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .width(Length::Fill)
    .padding([11, 12])
    .style(theme::phantom_secondary_button)
    .on_press(Message::VendorChanged(field))
    .into()
}
