//! Page 5: Kesehatan — Phantom Obsidian Pitch-Black (#000000) Visual KPI Layout.
//! Zero monospace text dumps, equal-height visual cards, strict 3-color matte, zero shadows.

use atunner_core::health::ThermalStatusLevel;
use atunner_sys_win::junk_win::{format_size_bytes, JunkCategory};
use iced::widget::{button, column, container, row, space, text, text_input, toggler};
use iced::{Alignment, Element, Length};

use crate::pages::common::{self, FONT_BOLD, FONT_MONO_BOLD};
use crate::state::{BatteryField, Message, UiState};
use crate::theme;
use crate::widgets::icons::{self, IconKind};

pub fn view(state: &UiState) -> Element<'_, Message> {
    let rep = state.health_report.as_ref();

    // 1. Borderless Hero Health Score + Action Pills directly on #000000
    let jc = &state.junk_cleaner;
    let selected_bytes: u64 = jc
        .scan
        .as_ref()
        .map(|s| {
            JunkCategory::ALL
                .iter()
                .filter(|c| jc.selected.contains(c))
                .map(|c| s.bytes_for(*c))
                .sum()
        })
        .unwrap_or(0);

    let (score_num, score_ratio, clean_btn_label) = match rep {
        Some(r) => {
            let lbl = if jc.scan.is_some() {
                format!("Bersihkan Sampah ({})", format_size_bytes(selected_bytes))
            } else {
                format!("Bersihkan Temp ({:.0} MB)", r.temp_junk_mb)
            };
            (
                format!("{}", r.score),
                (r.score as f32 / 100.0).clamp(0.0, 1.0),
                lbl,
            )
        }
        None => ("--".into(), 0.0, "Bersihkan Sampah".into()),
    };

    let hero_left = row![
        text(score_num)
            .size(50.0)
            .font(FONT_MONO_BOLD)
            .color(theme::TEXT_PRIMARY),
        text("/ 100")
            .size(20.0)
            .font(FONT_MONO_BOLD)
            .color(theme::TEXT_MUTED),
        container(
            text("HEALTH SCORE")
                .size(11.0)
                .font(FONT_BOLD)
                .color(theme::ACCENT_PHANTOM),
        )
        .padding([5, 12])
        .style(theme::phantom_accent_pill_style),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let can_clean_junk = !state.is_busy && !jc.selected.is_empty();
    let hero_actions = row![
        button(text(clean_btn_label).size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
            .padding(common::BTN_SECONDARY_PAD)
            .style(theme::phantom_pill_secondary_button)
            .on_press_maybe(can_clean_junk.then_some(Message::CleanSelectedJunk)),
        button(
            text(if state.health_loading {
                "Memindai..."
            } else {
                "Pindai Ulang"
            })
            .size(common::BTN_TEXT_SIZE)
            .font(FONT_BOLD),
        )
        .padding(common::BTN_PRIMARY_PAD)
        .style(theme::phantom_pill_primary_button)
        .on_press_maybe(
            (!state.is_busy && !state.health_loading).then_some(Message::RefreshHealth(true)),
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut hero_col = column![
        row![hero_left, hero_actions]
            .spacing(20)
            .align_y(Alignment::Center),
        common::progress_bar(score_ratio, theme::ACCENT_PHANTOM, 7.0),
    ]
    .spacing(12)
    .width(Length::Fill);

    // Clean short recommendation lines (borderless)
    if let Some(r) = rep {
        if !r.recommendations.is_empty() {
            let mut rec_col = column![].spacing(4);
            for rec in r.recommendations.iter().take(2) {
                rec_col = rec_col.push(
                    row![
                        text("•")
                            .size(12.5)
                            .font(FONT_BOLD)
                            .color(theme::ACCENT_PHANTOM),
                        text(rec).size(12.2).color(theme::TEXT_SECONDARY),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
            }
            hero_col = hero_col.push(rec_col);
        }
    }

    // 2. Three Equal-Height Visual KPI Cards (Zero monospace text dumps!)
    let batt_card = build_battery_kpi_card(rep);
    let storage_card = build_storage_kpi_card(rep);
    let thermal_card = build_thermal_kpi_card(state, rep);

    let kpi_grid = row![batt_card, storage_card, thermal_card]
        .spacing(16)
        .width(Length::Fill);

    // 3. Compact Balanced Battery Care Strip (zero awkward empty gap)
    let bf = &state.battery_form;
    let batt_care_title = if bf.status.hardware_supported {
        "Battery Charge Threshold (OEM Hardware)"
    } else {
        "Battery Care Alert (20%–80%)"
    };

    let batt_care_sub = if bf.status.hardware_supported {
        bf.status.backend_name.as_str()
    } else if !bf.loaded {
        "Mendeteksi dukungan Charge Threshold..."
    } else {
        "Tidak didukung hardware • notifikasi Charge Threshold dinonaktifkan"
    };

    let batt_care_surface = container(
        row![
            toggler(bf.enabled)
                .on_toggle(|v| Message::BatteryChanged(BatteryField::Enabled(v)))
                .size(20.0)
                .style(theme::dark_toggler),
            column![
                text(batt_care_title)
                    .size(14.5)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
                text(batt_care_sub)
                    .size(11.8)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(2)
            .width(Length::Fill),
            row![
                text("Min").size(11.5).color(theme::TEXT_MUTED),
                text_input("25", &bf.start_pct_text)
                    .on_input(|v| Message::BatteryChanged(BatteryField::StartPct(v)))
                    .width(Length::Fixed(62.0))
                    .padding([9, 10])
                    .style(theme::dark_text_input),
                text("Max").size(11.5).color(theme::TEXT_MUTED),
                text_input("80", &bf.stop_pct_text)
                    .on_input(|v| Message::BatteryChanged(BatteryField::StopPct(v)))
                    .width(Length::Fixed(62.0))
                    .padding([9, 10])
                    .style(theme::dark_text_input),
                button(text("Simpan").size(12.5).font(FONT_BOLD))
                    .padding([10, 18])
                    .style(theme::phantom_pill_primary_button)
                    .on_press_maybe((!state.is_busy).then_some(Message::ApplyBatteryThreshold)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([18, 22])
    .style(theme::phantom_surface_style);

    // 4. Clean Borderless Service Transparency Audit directly on #000000
    let mut audit_section = column![
        text("Transparansi Service")
            .size(common::SECTION_TITLE_SIZE)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
    ]
    .spacing(12)
    .width(Length::Fill);

    if let Some(r) = rep {
        for chunk in r.service_audit.chunks(2) {
            let mut r_row = row![].spacing(32).width(Length::Fill);
            for (k, v) in chunk {
                let is_active_val = v.contains("Running") || v.contains("Enabled") || v.contains("Aktif");
                let item = row![
                    text(k).size(12.5).color(theme::TEXT_PRIMARY),
                    space::horizontal(),
                    text(v)
                        .size(11.8)
                        .font(FONT_MONO_BOLD)
                        .color(if is_active_val {
                            theme::ACCENT_PHANTOM
                        } else {
                            theme::TEXT_MUTED
                        }),
                ]
                .align_y(Alignment::Center)
                .width(Length::Fill);
                r_row = r_row.push(item);
            }
            if chunk.len() == 1 {
                r_row = r_row.push(space::horizontal().width(Length::Fill));
            }
            audit_section = audit_section.push(r_row);
            audit_section = audit_section.push(common::divider());
        }
    } else {
        audit_section = audit_section.push(
            text("Memuat audit service...")
                .size(12.0)
                .color(theme::TEXT_MUTED),
        );
    }

    let junk_card = build_deep_junk_card(state);

    let mut sections: Vec<Element<'_, Message>> =
        vec![hero_col.into(), kpi_grid.into(), junk_card];
    if state.telemetry.has_battery {
        sections.push(batt_care_surface.into());
    }
    sections.push(audit_section.into());
    common::stagger_column(state.page_anim_t, sections)
}

fn build_deep_junk_card(state: &UiState) -> Element<'_, Message> {
    let jc = &state.junk_cleaner;
    let total_found_txt = if jc.scanning {
        "Memindai...".to_string()
    } else if let Some(ref scan) = jc.scan {
        format_size_bytes(scan.total_bytes)
    } else {
        "--".to_string()
    };

    let selected_bytes: u64 = jc
        .scan
        .as_ref()
        .map(|s| {
            JunkCategory::ALL
                .iter()
                .filter(|c| jc.selected.contains(c))
                .map(|c| s.bytes_for(*c))
                .sum()
        })
        .unwrap_or(0);

    let header = row![
        column![
            row![
                text("Pembersih Sampah & Cache")
                    .size(common::SECTION_TITLE_SIZE)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
                container(
                    text(total_found_txt)
                        .size(11.5)
                        .font(FONT_MONO_BOLD)
                        .color(theme::ACCENT_PHANTOM),
                )
                .padding([4, 10])
                .style(theme::phantom_accent_pill_style),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .width(Length::Fill),
        row![
            button(
                text(if jc.scanning { "Memindai..." } else { "Pindai" })
                    .size(12.0)
                    .font(FONT_BOLD),
            )
            .padding([9, 15])
            .style(theme::phantom_pill_secondary_button)
            .on_press_maybe((!jc.scanning && !state.is_busy).then_some(Message::ScanJunk)),
            button(
                text(if jc.scan.is_some() && selected_bytes > 0 {
                    format!("Bersihkan ({})", format_size_bytes(selected_bytes))
                } else {
                    "Bersihkan Terpilih".to_string()
                })
                .size(12.0)
                .font(FONT_BOLD),
            )
            .padding([9, 16])
            .style(theme::phantom_pill_primary_button)
            .on_press_maybe(
                (!state.is_busy && !jc.selected.is_empty()).then_some(Message::CleanSelectedJunk),
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let mut rows = column![header, common::divider()]
        .spacing(12)
        .width(Length::Fill);

    for (idx, &cat) in JunkCategory::ALL.iter().enumerate() {
        let checked = jc.selected.contains(&cat);
        let size_txt = if jc.scanning && jc.scan.is_none() {
            "...".to_string()
        } else if let Some(ref scan) = jc.scan {
            format_size_bytes(scan.bytes_for(cat))
        } else {
            "--".to_string()
        };
        let bytes_val = jc.scan.as_ref().map(|s| s.bytes_for(cat)).unwrap_or(0);

        let item_row = row![
            toggler(checked)
                .on_toggle(move |v| Message::ToggleJunkCategory(cat, v))
                .size(19.0)
                .style(theme::dark_toggler),
            column![
                text(cat.title())
                    .size(13.0)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
                text(cat.description())
                    .size(11.4)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(2)
            .width(Length::Fill),
            text(size_txt)
                .size(12.5)
                .font(FONT_MONO_BOLD)
                .color(if bytes_val >= 10 * 1_048_576 && checked {
                    theme::ACCENT_PHANTOM
                } else {
                    theme::TEXT_SECONDARY
                }),
        ]
        .spacing(14)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        rows = rows.push(item_row);
        if idx + 1 < JunkCategory::ALL.len() {
            rows = rows.push(common::divider());
        }
    }

    if let Some(ref summary) = jc.last_cleaned_summary {
        rows = rows.push(
            text(summary)
                .size(11.8)
                .color(theme::ACCENT_PHANTOM),
        );
    }

    container(rows)
        .width(Length::Fill)
        .padding(common::CARD_PAD)
        .style(theme::phantom_surface_style)
        .into()
}

fn build_battery_kpi_card(
    rep: Option<&atunner_core::health::HealthReport>,
) -> Element<'static, Message> {
    let (badge, hero_val, ratio, k1, v1, k2, v2) = match rep {
        Some(r) if r.design_capacity_mwh > 0 => {
            let health_pct = (100.0_f64 - r.battery_wear_pct).clamp(0.0, 100.0);
            let badge = if r.battery_wear_pct <= 15.0 {
                "Prima"
            } else if r.battery_wear_pct <= 30.0 {
                "Baik"
            } else {
                "Wear Tinggi"
            };
            (
                badge.to_string(),
                format!("{health_pct:.0}%"),
                (health_pct / 100.0) as f32,
                "Kapasitas",
                format!(
                    "{:.1} / {:.1} Wh",
                    r.full_charge_capacity_mwh as f64 / 1000.0,
                    r.design_capacity_mwh as f64 / 1000.0
                ),
                "Siklus & Wear",
                format!("{}x  •  {:.1}%", r.cycle_count, r.battery_wear_pct),
            )
        }
        Some(_) => (
            "Desktop".into(),
            "AC".into(),
            1.0,
            "Status",
            "Tanpa baterai".into(),
            "Sumber",
            "AC langsung".into(),
        ),
        None => (
            "Memuat".into(),
            "--".into(),
            0.0,
            "Kapasitas",
            "--".into(),
            "Siklus",
            "--".into(),
        ),
    };

    kpi_card(
        "Baterai",
        IconKind::Battery,
        badge,
        hero_val,
        "Kesehatan sel",
        ratio,
        (k1, v1),
        (k2, v2),
    )
}

fn build_storage_kpi_card(
    rep: Option<&atunner_core::health::HealthReport>,
) -> Element<'static, Message> {
    let (badge, hero_val, ratio, k1, v1, k2, v2) = match rep {
        Some(r) => {
            let used_ratio = (1.0_f32 - (r.system_drive_free_pct as f32 / 100.0_f32)).clamp(0.0, 1.0);
            let smart_val = if r.ssd_smart_supported {
                format!("{}°C • Wear {}%", r.ssd_temp_c, r.ssd_wear_pct)
            } else {
                "Butuh Admin".into()
            };
            (
                format!("{:.0}% bebas", r.system_drive_free_pct),
                format!("{:.1} GB", r.system_drive_free_gb),
                used_ratio,
                "Total Drive C:",
                format!("{:.0} GB • Temp {:.0} MB", r.system_drive_total_gb, r.temp_junk_mb),
                "SMART & Uptime",
                format!("{smart_val} • {:.1}h", r.uptime_days),
            )
        }
        None => (
            "Memuat".into(),
            "--".into(),
            0.0,
            "Total Drive",
            "--".into(),
            "SMART",
            "--".into(),
        ),
    };

    kpi_card(
        "Storage & OS",
        IconKind::Memory,
        badge,
        hero_val,
        "Ruang kosong tersedia",
        ratio,
        (k1, v1),
        (k2, v2),
    )
}

fn build_thermal_kpi_card(
    state: &UiState,
    rep: Option<&atunner_core::health::HealthReport>,
) -> Element<'static, Message> {
    let (badge, hero_val, ratio, k1, v1, k2, v2) = match rep {
        Some(r) => {
            let live_opt = state.telemetry.temp_celsius.or(r.acpi_temp_c);
            let hero = live_opt
                .map(|t| format!("{t:.0}°C"))
                .unwrap_or_else(|| "--°C".into());
            let ratio = live_opt.map(|t| (t as f32 / 100.0).clamp(0.0, 1.0)).unwrap_or(0.0);
            let badge = match r.thermal_status_level {
                ThermalStatusLevel::Optimal => "Optimal",
                ThermalStatusLevel::Warm => "Hangat",
                ThermalStatusLevel::Repaste => "Cek Pasta",
            };
            let idle_s = r
                .idle_avg_temp_c
                .map(|t| format!("{t:.0}°C"))
                .unwrap_or_else(|| "--".into());
            let peak_s = r
                .peak_temp_c
                .map(|t| format!("{t:.0}°C"))
                .unwrap_or_else(|| "--".into());
            (
                badge.to_string(),
                hero,
                ratio,
                "Idle / Peak",
                format!("{idle_s}  /  {peak_s}"),
                "Event 37 / Stress",
                format!("{}x  •  >=88°C {}x", r.throttle_events_7d, r.high_temp_stress_count),
            )
        }
        None => (
            "Memuat".into(),
            "--°C".into(),
            0.0,
            "Idle / Peak",
            "--".into(),
            "Throttling",
            "--".into(),
        ),
    };

    kpi_card(
        "Termal CPU",
        IconKind::Cpu,
        badge,
        hero_val,
        "Suhu sensor aktif",
        ratio,
        (k1, v1),
        (k2, v2),
    )
}

#[allow(clippy::too_many_arguments)]
fn kpi_card(
    title: &'static str,
    icon_kind: IconKind,
    badge: String,
    hero_value: String,
    hero_caption: &'static str,
    bar_ratio: f32,
    row1: (&'static str, String),
    row2: (&'static str, String),
) -> Element<'static, Message> {
    container(
        column![
            row![
                icons::icon(icon_kind, theme::ACCENT_PHANTOM, 18.0),
                text(title)
                    .size(14.5)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
                space::horizontal(),
                container(
                    text(badge)
                        .size(10.8)
                        .font(FONT_BOLD)
                        .color(theme::ACCENT_PHANTOM),
                )
                .padding([4, 10])
                .style(theme::phantom_accent_pill_style),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            column![
                text(hero_value)
                    .size(32.0)
                    .font(FONT_MONO_BOLD)
                    .color(theme::TEXT_PRIMARY),
                text(hero_caption).size(11.5).color(theme::TEXT_MUTED),
            ]
            .spacing(2),
            common::progress_bar(bar_ratio, theme::ACCENT_PHANTOM, 6.0),
            common::divider(),
            column![
                row![
                    text(row1.0).size(11.5).color(theme::TEXT_MUTED),
                    space::horizontal(),
                    text(row1.1)
                        .size(11.8)
                        .font(FONT_MONO_BOLD)
                        .color(theme::TEXT_PRIMARY),
                ]
                .align_y(Alignment::Center),
                row![
                    text(row2.0).size(11.5).color(theme::TEXT_MUTED),
                    space::horizontal(),
                    text(row2.1)
                        .size(11.8)
                        .font(FONT_MONO_BOLD)
                        .color(theme::TEXT_SECONDARY),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(6),
        ]
        .spacing(14)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([20, 22])
    .style(theme::phantom_surface_style)
    .into()
}
