//! Page 5: Hardware Health & Transparency — Health Score, Battery IOCTL, SSD SMART, Repasta, OEM Threshold & Service Audit.

use atunner_core::health::ThermalStatusLevel;
use iced::widget::{button, column, container, row, space, text, text_input, toggler};
use iced::{Alignment, Element, Length};

use crate::pages::common;
use crate::state::{BatteryField, Message, UiState};
use crate::theme;
use crate::widgets::icons::{self, IconKind};

pub fn view(state: &UiState) -> Element<'_, Message> {
    let hw = &state.hardware;
    let rep = state.health_report.as_ref();

    // 1. Top Hero Diagnostics Score Card
    let (score_txt, score_color, advice_txt) = match rep {
        Some(r) => (
            format!("{}/100", r.score),
            theme::health_score_color(r.score),
            r.recommendations.join("\n"),
        ),
        None => (
            "--/100".into(),
            theme::ACCENT_GREEN,
            if state.health_loading {
                "Memindai kesehatan baterai, SMART SSD, Event ID 37 & OS...".into()
            } else {
                "Klik 'Pindai Ulang' untuk memeriksa kesehatan perangkat keras.".into()
            },
        ),
    };

    let score_box = container(
        column![
            common::tabular_text(score_txt, 22.0, score_color),
            text("HEALTH SCORE").size(9.5).color(theme::TEXT_MUTED),
        ]
        .spacing(2)
        .align_x(Alignment::Center),
    )
    .width(Length::Fixed(116.0))
    .padding([12, 10])
    .style(theme::inset_box_style);

    let hw_chips = row![
        common::hw_chip(format!("Platform: {}", hw.platform_class)),
        common::hw_chip(format!(
            "CPU: {}C/{}T • Max {:.1} GHz",
            hw.physical_cores,
            hw.logical_processors,
            hw.max_turbo_ghz()
        )),
        common::hw_chip(format!("Baseline TDP: {}W • OS 64-bit", hw.baseline_tdp_watts)),
    ]
    .spacing(8);

    let score_card = container(
        row![
            score_box,
            column![
                text("Ringkasan Diagnostik & Saran Perawatan")
                    .size(14)
                    .color(theme::TEXT_PRIMARY),
                text(advice_txt).size(11.8).color(theme::TEXT_SECONDARY),
                hw_chips,
            ]
            .spacing(6)
            .width(Length::Fill),
            button(text(if state.health_loading {
                "Memindai..."
            } else {
                "Pindai Ulang"
            })
            .size(12))
            .padding([8, 14])
            .style(theme::accent_button(theme::ACCENT_VOLT, theme::ACCENT_VOLT))
            .on_press_maybe((!state.is_busy && !state.health_loading).then_some(Message::RefreshHealth(true))),
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(16)
    .style(theme::card_style);

    // 2. Three-Column Pitwall Diagnostics Grid
    let batt_body = match rep {
        Some(r) if r.design_capacity_mwh > 0 => {
            let status = if r.battery_wear_pct <= 15.0 {
                "Prima"
            } else if r.battery_wear_pct <= 30.0 {
                "Baik (Wajar)"
            } else {
                "Perlu Kalibrasi / Ganti"
            };
            format!(
                "ID Baterai: {}\nKapasitas: {} / {} mWh\nWear Level: {:.1}% ({})\nSiklus Cas: {}x\nTips: Jaga di 20%–80% untuk awet.",
                r.battery_id,
                r.full_charge_capacity_mwh,
                r.design_capacity_mwh,
                r.battery_wear_pct,
                status,
                r.cycle_count
            )
        }
        Some(_) => "Data baterai tidak terdeteksi (Desktop / tanpa baterai).".into(),
        None => "Memuat via Battery IOCTL...".into(),
    };

    let batt_card = health_card(
        "Baterai & Daya",
        IconKind::Battery,
        theme::ACCENT_GREEN,
        column![common::tabular_text(batt_body, 11.5, theme::TEXT_SECONDARY)].into(),
    );

    let (ssd_body, os_body) = match rep {
        Some(r) => {
            let smart = if r.ssd_smart_supported {
                format!(
                    "Suhu SSD: {}°C  •  Wear: {}%\nJam Nyala: {} jam",
                    r.ssd_temp_c, r.ssd_wear_pct, r.ssd_power_on_hours
                )
            } else {
                "SMART SSD: Butuh Admin / NVMe driver.".into()
            };
            let s = format!(
                "Drive Sistem: {:.1} GB bebas / {:.1} GB ({:.1}%)\n{}",
                r.system_drive_free_gb, r.system_drive_total_gb, r.system_drive_free_pct, smart
            );
            let o = format!(
                "Uptime Windows: {:.1} hari\nSampah Temp: {:.1} MB\nPending Reboot: {}",
                r.uptime_days,
                r.temp_junk_mb,
                if r.reboot_required {
                    "Ya (Perlu Restart)"
                } else {
                    "Tidak"
                }
            );
            (s, o)
        }
        None => ("Memuat...".into(), "Memuat...".into()),
    };

    let storage_card = health_card(
        "Storage & Kebersihan OS",
        IconKind::Memory,
        theme::ACCENT_BLUE,
        column![
            common::tabular_text(ssd_body, 11.5, theme::TEXT_SECONDARY),
            common::tabular_text(os_body, 11.5, theme::TEXT_SECONDARY),
            button(text("Bersihkan Sampah Temp").size(11.5))
                .padding([6, 12])
                .style(theme::accent_button(theme::ACCENT_RED, theme::ACCENT_RED))
                .on_press_maybe((!state.is_busy).then_some(Message::CleanTemp)),
        ]
        .spacing(8)
        .into(),
    );

    let (thermal_body, thermal_pill_color, thermal_pill_txt) = match rep {
        Some(r) => {
            let live_t = state
                .telemetry
                .temp_celsius
                .or(r.acpi_temp_c)
                .map(|t| format!("{t:.1}°C"))
                .unwrap_or_else(|| "Tidak diekspos BIOS".into());
            let idle_t = r
                .idle_avg_temp_c
                .map(|t| format!("{t:.1}°C"))
                .unwrap_or_else(|| "--".into());
            let peak_t = r
                .peak_temp_c
                .map(|t| format!("{t:.1}°C"))
                .unwrap_or_else(|| "--".into());
            let bridge_txt = if state.vendor_status.available {
                format!("Terhubung ({})", state.vendor_status.display_name)
            } else {
                "Tier-1 Universal (Windows)".into()
            };
            let body = format!(
                "Suhu Live: {live_t}  •  Idle: {idle_t}  •  Peak: {peak_t}\nEvent ID 37 (7 hari): {}x  •  AC Throttle: {}x\nStress >=88°C: {}x  •  Power: {bridge_txt}\nCPU Max Spec: {:.1} GHz ({}W)",
                r.throttle_events_7d,
                r.context_throttle_count,
                r.high_temp_stress_count,
                hw.max_turbo_ghz(),
                hw.baseline_tdp_watts
            );
            let col = match r.thermal_status_level {
                ThermalStatusLevel::Repaste => theme::ACCENT_RED,
                ThermalStatusLevel::Warm => theme::ACCENT_AMBER,
                ThermalStatusLevel::Optimal => theme::ACCENT_GREEN,
            };
            let pill = if r.repaste_checklist.is_empty() {
                r.thermal_status_label.clone()
            } else {
                format!("{}\n{}", r.thermal_status_label, r.repaste_checklist)
            };
            (body, col, pill)
        }
        None => ("Memuat...".into(), theme::ACCENT_GREEN, "MEMERIKSA...".into()),
    };

    let thermal_pill = container(text(thermal_pill_txt).size(10.8).color(thermal_pill_color))
        .width(Length::Fill)
        .padding([6, 9])
        .style(theme::notice_style(theme::BG_INPUT, thermal_pill_color));

    let thermal_card = health_card(
        "Termal, CPU & Throttling",
        IconKind::Cpu,
        theme::ACCENT_AMBER,
        column![
            common::tabular_text(thermal_body, 11.5, theme::TEXT_SECONDARY),
            thermal_pill,
        ]
        .spacing(8)
        .into(),
    );

    let diag_grid = row![batt_card, storage_card, thermal_card]
        .spacing(10)
        .width(Length::Fill);

    // 3. Battery Charge Threshold / Smart Care Card
    let bf = &state.battery_form;
    let bt_info = format!(
        "Backend: {}  •  {}",
        bf.status.backend_name, bf.status.notes
    );
    let batt_thresh_card = common::group_card(
        if bf.status.hardware_supported {
            "Battery Charge Threshold (ThinkPad / OEM Hardware)"
        } else {
            "Battery Care Alert (20%–80% Longevity Guard)"
        },
        column![
            text(bt_info).size(11.8).color(theme::TEXT_SECONDARY),
            row![
                toggler(bf.enabled)
                    .on_toggle(|v| Message::BatteryChanged(BatteryField::Enabled(v)))
                    .size(20.0)
                    .style(theme::dark_toggler),
                text("Aktifkan Threshold / Smart Alert")
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            row![
                text("Mulai Cas (%):").size(11.5).color(theme::TEXT_SECONDARY),
                text_input("25", &bf.start_pct_text)
                    .on_input(|v| Message::BatteryChanged(BatteryField::StartPct(v)))
                    .width(Length::Fixed(64.0))
                    .padding([6, 8])
                    .style(theme::dark_text_input),
                text("Berhenti Cas (%):")
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
                text_input("80", &bf.stop_pct_text)
                    .on_input(|v| Message::BatteryChanged(BatteryField::StopPct(v)))
                    .width(Length::Fixed(64.0))
                    .padding([6, 8])
                    .style(theme::dark_text_input),
                space::horizontal(),
                button(text("Terapkan Batas Baterai").size(11.5))
                    .padding([7, 13])
                    .style(theme::accent_button(theme::ACCENT_GREEN, theme::ACCENT_GREEN))
                    .on_press_maybe((!state.is_busy).then_some(Message::ApplyBatteryThreshold)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .into(),
    );

    // 4. Service Transparency Audit Card
    let mut audit_col = column![
        text(
            "ATunnerCode tidak memasang driver kernel Ring-0 tersembunyi dan tidak mengirim telemetri keluar. Status nyata service & modul yang diaudit:"
        )
        .size(11.8)
        .color(theme::TEXT_SECONDARY),
    ]
    .spacing(8);

    if let Some(r) = rep {
        for chunk in r.service_audit.chunks(2) {
            let mut r_row = row![].spacing(10).width(Length::Fill);
            for (k, v) in chunk {
                let item = container(
                    row![
                        text(k).size(11.5).color(theme::TEXT_PRIMARY),
                        space::horizontal(),
                        text(v).size(11.5).color(theme::ACCENT_VOLT),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 12])
                .style(theme::inset_box_style);
                r_row = r_row.push(item);
            }
            if chunk.len() == 1 {
                r_row = r_row.push(space::horizontal().width(Length::Fill));
            }
            audit_col = audit_col.push(r_row);
        }
    } else {
        audit_col = audit_col.push(text("Memuat audit service...").size(11.5).color(theme::TEXT_MUTED));
    }

    let audit_card = common::group_card(
        "Transparansi Service & Akses Sistem",
        audit_col.into(),
    );

    column![
        common::page_header(
            "Kesehatan Perangkat Keras & Transparansi Sistem",
            "Pemantauan berbasis kondisi nyata (Battery IOCTL, SSD SMART, Event ID 37, & Kebersihan OS) tanpa driver kernel Ring-0."
        ),
        score_card,
        diag_grid,
        batt_thresh_card,
        audit_card,
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}

fn health_card<'a>(
    title: &'a str,
    icon_kind: IconKind,
    accent: iced::Color,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    container(
        column![
            row![
                icons::icon(icon_kind, accent, 15.0),
                text(title).size(13).color(theme::TEXT_PRIMARY),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
            body,
        ]
        .spacing(8)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(14)
    .style(theme::card_style)
    .into()
}
