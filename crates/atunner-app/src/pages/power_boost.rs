//! Page 3: Power & Boost — Adaptive Intel ThrottleStop OR AMD RyzenAdj Tier-2 Panel.
//! Honest allowlisted official URLs + 3-step extract guide + native `rfd` picker (Bug #8 fix).

use atunner_core::hardware::RyzenSkuClass;
use atunner_core::security::OfficialUrl;
use iced::widget::{button, column, container, row, text, text_input};
use iced::{Alignment, Color, Element, Length};

use crate::pages::common;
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

/// Unknown CPU vendor: no Tier-2 tool (ThrottleStop / RyzenAdj) applies, so only explain Tier-1.
fn view_tier1_only(state: &UiState) -> Element<'_, Message> {
    let hw = &state.hardware;
    let notice = container(
        column![
            text("TIER-1 UNIVERSAL AKTIF • Vendor CPU tidak dikenali")
                .size(11.8)
                .color(theme::ACCENT_AMBER),
            text(format!(
                "CPU terdeteksi: {}. ThrottleStop (Intel) dan RyzenAdj (AMD) tidak dapat dipakai untuk prosesor ini, sehingga batas daya PL1/PL2 tingkat lanjut tidak tersedia.",
                if hw.cpu_name.trim().is_empty() {
                    "tidak diketahui"
                } else {
                    hw.cpu_name.as_str()
                }
            ))
            .size(11.6)
            .color(theme::TEXT_SECONDARY),
            text(
                "Yang tetap bekerja: 4 Mode Performa di Dashboard dan pengaturan Turbo, EPP, min/max CPU & iGPU di halaman 'CPU & Layar' (powrprof native)."
            )
            .size(11.6)
            .color(theme::TEXT_SECONDARY),
            button(text("Buka CPU & Layar").size(11.8))
                .padding([7, 13])
                .style(theme::accent_button(theme::ACCENT_BLUE, theme::ACCENT_BLUE))
                .on_press(Message::SelectPage(crate::state::Page::CpuDisplay)),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding([12, 14])
    .style(theme::notice_style(
        Color::from_rgb(0.10, 0.14, 0.20),
        Color::from_rgb(0.17, 0.26, 0.38),
    ));

    column![
        common::page_header(
            "Power Limit & Boost (Tier-1 Universal)",
            "Panel Tier-2 opsional hanya tersedia untuk CPU Intel (ThrottleStop) dan AMD Ryzen (RyzenAdj).",
        ),
        notice,
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}

fn view_intel_throttlestop(state: &UiState) -> Element<'_, Message> {
    let hw = &state.hardware;
    let f = &state.vendor_form;
    let base_tdp = hw.baseline_tdp_watts.max(15);
    let max_mult = hw.max_turbo_multiplier.max(42);

    let subtitle = format!(
        "Buka batas daya standar {}W ({}) sesuai kapasitas pendingin. Zero driver Ring-0 bawaan — ThrottleStop bersifat opsional dan dikelola sebagai utilitas eksternal.",
        base_tdp, hw.platform_class
    );

    let resolved = state
        .vendor_status
        .executable_path
        .as_ref()
        .map(|p| p.display().to_string());
    let status_badge = status_notice(
        state.vendor_status.available,
        &state.vendor_status.display_name,
        resolved,
        &format!(
            "Info Teknis ({}): Multiplier maksimum hardware {}x ({:.1} GHz). Format hex MSR 0x610 + Sync MMIO ditulis dengan backup ThrottleStop.ini.bak otomatis. Jika ThrottleStop tidak dipasang, 4 Mode Tier-1 di Dashboard tetap bekerja mandiri.",
            hw.platform_class,
            max_mult,
            hw.max_turbo_ghz()
        ),
    );

    let guide_box = container(
        column![
            text("Panduan Unduh & Ekstrak Resmi (Tanpa Auto-Download Palsu):")
                .size(12)
                .color(theme::TEXT_PRIMARY),
            text(
                "1) Klik tombol 'Buka Halaman Resmi ThrottleStop' di bawah (https://www.techpowerup.com).\n\
                 2) Unduh & ekstrak arsip ZIP ke folder permanen (mis. C:\\ThrottleStop\\).\n\
                 3) Klik 'Pilih ThrottleStop.exe...' untuk mengarahkan ATunnerCode ke file tersebut."
            )
            .size(11.4)
            .color(theme::TEXT_SECONDARY),
            row![
                button(text("Buka Halaman Resmi ThrottleStop + Panduan Ekstrak").size(11.8))
                    .padding([7, 13])
                    .style(theme::accent_button(theme::ACCENT_BLUE, theme::ACCENT_BLUE))
                    .on_press(Message::OpenOfficialUrl(OfficialUrl::ThrottleStopDownload)),
                button(text("Pilih ThrottleStop.exe...").size(11.8))
                    .padding([7, 13])
                    .style(theme::secondary_button)
                    .on_press(Message::PickVendorBinary),
            ]
            .spacing(10),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding([12, 14])
    .style(theme::inset_box_style);

    let path_row = row![
        text_input(
            "Contoh: C:\\ThrottleStop\\ThrottleStop.exe",
            &f.path_text
        )
        .on_input(|v| Message::VendorChanged(VendorField::Path(v)))
        .padding([7, 10])
        .size(12)
        .style(theme::dark_text_input)
        .width(Length::Fill),
        button(text("Cari File...").size(12))
            .padding([7, 14])
            .style(theme::secondary_button)
            .on_press(Message::PickVendorBinary),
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

    let quick_presets = column![
        row![
        quick_preset_btn(
            format!("Quiet {q_p1}W/{q_p2}W (EPP 168)"),
            Color::from_rgb(0.10, 0.22, 0.16),
            theme::ACCENT_GREEN,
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
            format!("Sweet {b_p1}W/{b_p2}W (EPP 90)"),
            Color::from_rgb(0.08, 0.18, 0.28),
            theme::ACCENT_BLUE,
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
        ]
        .spacing(8),
        row![
        quick_preset_btn(
            format!("Performa {g_p1}W/{g_p2}W (EPP 0)"),
            Color::from_rgb(0.23, 0.17, 0.08),
            theme::ACCENT_AMBER,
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
            format!("OC Cooler {o_p1}W/{o_p2}W (EPP 0)"),
            Color::from_rgb(0.23, 0.10, 0.11),
            theme::ACCENT_RED,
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
        .spacing(8),
    ]
    .spacing(8);

    let inputs = column![
        row![
            common::labeled_input(
                "Long Power PL1 Sustained (10–120 Watt)",
                &f.pl1_text,
                "25",
                |v| Message::VendorChanged(VendorField::Pl1(v)),
            ),
            common::labeled_input(
                "Short Power PL2 Boost (PL1–160 Watt)",
                &f.pl2_text,
                "44",
                |v| Message::VendorChanged(VendorField::Pl2(v)),
            ),
        ]
        .spacing(12),
        row![
            common::labeled_input(
                "SpeedShift Min Multiplier (1–60x)",
                &f.sst_min_text,
                "1",
                |v| Message::VendorChanged(VendorField::SstMin(v)),
            ),
            common::labeled_input(
                "SpeedShift Max Multiplier (1–60x)",
                &f.sst_max_text,
                "42",
                |v| Message::VendorChanged(VendorField::SstMax(v)),
            ),
        ]
        .spacing(12),
        common::labeled_input(
            "SpeedShift EPP Hardware (0 = OC, 90 = Harian, 168 = Quiet, maks 255)",
            &f.ts_epp_text,
            "90",
            |v| Message::VendorChanged(VendorField::TsEpp(v)),
        ),
    ]
    .spacing(10);

    let toggles = column![
        common::toggle_row(
            "Sync MMIO (Disarankan pada Laptop OEM)",
            "Menyamakan batas MMIO yang terkunci pabrik agar mengikuti nilai PL1/PL2 baru.",
            f.sync_mmio,
            |v| Message::VendorChanged(VendorField::SyncMmio(v)),
            false,
        ),
        common::toggle_row(
            "Clamp Power Limit (Matikan untuk Performa Maksimal)",
            "Jika aktif, CPU boleh diturunkan di bawah base clock saat menyentuh PL1/PL2. Disarankan OFF.",
            f.clamp_pl,
            |v| Message::VendorChanged(VendorField::ClampPl(v)),
            false,
        ),
        common::toggle_row(
            "Terapkan Preset Otomatis Saat Aplikasi Dibuka",
            "Saat startup, otomatis terapkan preset terakhir ke ThrottleStop bila file tersedia.",
            f.auto_apply_startup,
            |v| Message::VendorChanged(VendorField::AutoApplyStartup(v)),
            true,
        ),
    ]
    .spacing(8);

    let action_row = row![
        button(text("Terapkan & Restart ThrottleStop").size(12))
            .padding([9, 16])
            .style(theme::accent_button(theme::ACCENT_RED, theme::ACCENT_RED))
            .on_press_maybe(
                (!state.is_busy).then_some(Message::ApplyVendorTuning { restart_tool: true })
            ),
        button(text("Simpan ke ThrottleStop.ini Saja").size(12))
            .padding([9, 14])
            .style(theme::secondary_button)
            .on_press_maybe(
                (!state.is_busy).then_some(Message::ApplyVendorTuning {
                    restart_tool: false,
                })
            ),
        button(text("Kalibrasi Pendingin (15 Detik)").size(12))
            .padding([9, 14])
            .style(theme::outline_button(theme::ACCENT_GREEN))
            .on_press_maybe((!state.is_busy).then_some(Message::StartCalibration)),
    ]
    .spacing(10);

    let card = common::group_card(
        "Konfigurasi ThrottleStop (Format MSR 0x610 & SpeedShift)",
        column![
            guide_box,
            text("Lokasi File ThrottleStop.exe")
                .size(12.2)
                .color(theme::TEXT_PRIMARY),
            path_row,
            text("Preset Cepat Adaptif Hardware:")
                .size(12.2)
                .color(theme::TEXT_PRIMARY),
            quick_presets,
            inputs,
            toggles,
            action_row,
        ]
        .spacing(12)
        .into(),
    );

    column![
        common::page_header(
            "Power Limit PL1/PL2 & Boost (Intel ThrottleStop — Tier-2 Opsional)",
            subtitle
        ),
        status_badge,
        card,
    ]
    .spacing(14)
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
        "Atur STAPM / SLOW / FAST PPT & batas suhu TCTL untuk {} melalui utilitas eksternal ryzenadj.exe (tanpa driver kernel Ring-0 bawaan).",
        sku.label()
    );

    let resolved = state
        .vendor_status
        .executable_path
        .as_ref()
        .map(|p| p.display().to_string());
    let status_badge = status_notice(
        state.vendor_status.available,
        &state.vendor_status.display_name,
        resolved,
        &format!(
            "Batas Aman Hardware {}: STAPM {}–{}W • SLOW {}–{}W • FAST {}–{}W • TCTL {}–{}°C (default {}°C). Semua perintah dieksekusi dengan CREATE_NO_WINDOW, validasi path absolut, timeout 4 detik, dan Win32 Job Object.",
            sku.label(),
            s_min,
            s_max,
            sl_min,
            sl_max,
            f_min,
            f_max,
            t_min,
            t_max,
            t_def
        ),
    );

    let guide_box = container(
        column![
            text("Panduan Unduh & Pilih RyzenAdj Resmi:")
                .size(12)
                .color(theme::TEXT_PRIMARY),
            text(
                "1) Klik 'Buka GitHub Releases RyzenAdj' (https://github.com/FlyGoat/RyzenAdj/releases).\n\
                 2) Ekstrak arsip win64 ke folder lokal (mis. C:\\ryzenadj\\).\n\
                 3) Klik 'Pilih ryzenadj.exe...' agar ATunnerCode memvalidasi dan menyimpan lokasinya."
            )
            .size(11.4)
            .color(theme::TEXT_SECONDARY),
            row![
                button(text("Buka GitHub Releases RyzenAdj").size(11.8))
                    .padding([7, 13])
                    .style(theme::accent_button(theme::ACCENT_BLUE, theme::ACCENT_BLUE))
                    .on_press(Message::OpenOfficialUrl(OfficialUrl::RyzenAdjReleases)),
                button(text("Pilih ryzenadj.exe...").size(11.8))
                    .padding([7, 13])
                    .style(theme::secondary_button)
                    .on_press(Message::PickVendorBinary),
            ]
            .spacing(10),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding([12, 14])
    .style(theme::inset_box_style);

    let path_row = row![
        text_input("Contoh: C:\\ryzenadj\\ryzenadj.exe", &f.path_text)
            .on_input(|v| Message::VendorChanged(VendorField::Path(v)))
            .padding([7, 10])
            .size(12)
            .style(theme::dark_text_input)
            .width(Length::Fill),
        button(text("Cari File...").size(12))
            .padding([7, 14])
            .style(theme::secondary_button)
            .on_press(Message::PickVendorBinary),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let eco_s = s_min.max(12);
    let eco_f = f_min.max(eco_s + 5);
    let bal_s = ((s_min + s_max) / 2).clamp(s_min, s_max);
    let bal_f = ((f_min + f_max) / 2).clamp(bal_s, f_max);
    let perf_s = (s_max * 85 / 100).clamp(s_min, s_max);
    let perf_f = (f_max * 90 / 100).clamp(perf_s, f_max);
    // Button labels show the exact TCTL value each preset loads into the form.
    let eco_t = (t_min + 5).min(t_max);
    let perf_t = t_max.saturating_sub(2).max(t_min);

    let quick_presets = column![
        row![
        quick_preset_btn(
            format!("Quiet {eco_s}W/{eco_f}W ({eco_t}°C)"),
            Color::from_rgb(0.10, 0.22, 0.16),
            theme::ACCENT_GREEN,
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
            format!("Seimbang {bal_s}W/{bal_f}W ({t_def}°C)"),
            Color::from_rgb(0.08, 0.18, 0.28),
            theme::ACCENT_BLUE,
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
        ]
        .spacing(8),
        row![
        quick_preset_btn(
            format!("Performa {perf_s}W/{perf_f}W ({perf_t}°C)"),
            Color::from_rgb(0.23, 0.17, 0.08),
            theme::ACCENT_AMBER,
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
            format!("Max Safe {s_max}W/{f_max}W ({t_max}°C)"),
            Color::from_rgb(0.23, 0.10, 0.11),
            theme::ACCENT_RED,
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
        .spacing(8),
    ]
    .spacing(8);

    let inputs = column![
        row![
            common::labeled_input(
                "STAPM Sustained Limit (Watt)",
                &f.pl1_text,
                "25",
                |v| Message::VendorChanged(VendorField::Pl1(v)),
            ),
            common::labeled_input(
                "SLOW PPT Limit (Watt)",
                &f.slow_text,
                "30",
                |v| Message::VendorChanged(VendorField::Slow(v)),
            ),
        ]
        .spacing(12),
        row![
            common::labeled_input(
                "FAST PPT Boost Limit (Watt)",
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
        .spacing(12),
    ]
    .spacing(10);

    let auto_toggle = common::toggle_row(
        "Terapkan RyzenAdj Otomatis Saat Aplikasi Dibuka",
        "Saat startup, otomatis terapkan preset terakhir ke ryzenadj.exe jika path valid.",
        f.auto_apply_startup,
        |v| Message::VendorChanged(VendorField::AutoApplyStartup(v)),
        true,
    );

    let action_row = row![
        button(text("Terapkan RyzenAdj Sekarang").size(12))
            .padding([9, 16])
            .style(theme::accent_button(theme::ACCENT_RED, theme::ACCENT_RED))
            .on_press_maybe(
                (!state.is_busy).then_some(Message::ApplyVendorTuning { restart_tool: true })
            ),
        button(text("Kalibrasi Pendingin (15 Detik)").size(12))
            .padding([9, 14])
            .style(theme::outline_button(theme::ACCENT_GREEN))
            .on_press_maybe((!state.is_busy).then_some(Message::StartCalibration)),
    ]
    .spacing(10);

    let card = common::group_card(
        "Konfigurasi AMD RyzenAdj (STAPM / SLOW / FAST PPT & TCTL)",
        column![
            guide_box,
            text("Lokasi File ryzenadj.exe")
                .size(12.2)
                .color(theme::TEXT_PRIMARY),
            path_row,
            text("Preset Cepat Aman SKU Ryzen:")
                .size(12.2)
                .color(theme::TEXT_PRIMARY),
            quick_presets,
            inputs,
            auto_toggle,
            action_row,
        ]
        .spacing(12)
        .into(),
    );

    column![
        common::page_header(
            "Power Limit & TCTL Boost (AMD RyzenAdj — Tier-2 Opsional)",
            subtitle
        ),
        status_badge,
        card,
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}

fn status_notice<'a>(
    available: bool,
    adapter_name: &'a str,
    resolved_path: Option<String>,
    detail: &str,
) -> Element<'a, Message> {
    let (bg, border, badge_color, badge_label) = if available {
        (
            theme::LIVE_PILL_BG,
            theme::LIVE_PILL_BORDER,
            theme::ACCENT_GREEN,
            format!("TERHUBUNG • {adapter_name}"),
        )
    } else {
        (
            Color::from_rgb(0.10, 0.14, 0.20),
            Color::from_rgb(0.17, 0.26, 0.38),
            theme::ACCENT_AMBER,
            format!("BELUM DIPILIH (Tier-1 Aktif) • {adapter_name}"),
        )
    };

    let mut body = column![
        text(badge_label).size(11.8).color(badge_color),
        text(detail.to_string())
            .size(11.6)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(4);

    if let Some(p) = resolved_path {
        body = body.push(common::tabular_text(
            format!("Path terdeteksi: {p}"),
            11.0,
            theme::ACCENT_BLUE,
        ));
    }

    container(body)
        .width(Length::Fill)
        .padding([11, 14])
        .style(theme::notice_style(bg, border))
        .into()
}

fn quick_preset_btn<'a>(
    label: String,
    bg: Color,
    border: Color,
    field: VendorField,
) -> Element<'a, Message> {
    button(text(label).size(11.2))
        .width(Length::Fill)
        .padding([6, 10])
        .style(theme::accent_button(bg, border))
        .on_press(Message::VendorChanged(field))
        .into()
}
