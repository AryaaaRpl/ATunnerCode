//! Page 2: CPU & Layar — Phantom Obsidian Pitch-Black (#000000) Matte Chunky UI.

use iced::widget::{button, column, pick_list, row, slider, text, text_input};
use iced::{Alignment, Element, Length};

use crate::pages::common::{self, FONT_BOLD, FONT_MONO_BOLD};
use crate::state::{BoostModeOption, CpuField, IgpuModeOption, Message, UiState};
use crate::theme;

pub fn view(state: &UiState) -> Element<'_, Message> {
    let f = &state.cpu_form;
    let hw = &state.hardware;

    let cpu_title = if hw.is_intel() {
        format!("CPU & {}", hw.gpu_summary.replace("Intel(R) ", ""))
    } else {
        format!("CPU ({}) & iGPU", hw.platform_class)
    };

    // 1. Clean Hero Header + Action Pills
    let header = row![
        text(cpu_title)
            .size(common::PAGE_TITLE_SIZE)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY)
            .width(Length::Fill),
        row![
            button(text("Kalibrasi 15 Detik").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding(common::BTN_SECONDARY_PAD)
                .style(theme::phantom_pill_secondary_button)
                .on_press_maybe((!state.is_busy).then_some(Message::StartCalibration)),
            button(text("Terapkan").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding(common::BTN_PRIMARY_PAD)
                .style(theme::phantom_pill_primary_button)
                .on_press_maybe((!state.is_busy).then_some(Message::ApplyCustomAc)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    // 2. Single Clean Tuning Surface
    let boost_row = row![
        common::setting_label(
            "Mode Turbo Boost",
            "Mengatur peningkatan kecepatan otomatis prosesor saat beban tinggi",
        ),
        pick_list(BoostModeOption::ALL, Some(f.boost_mode), |opt| {
            Message::CpuChanged(CpuField::BoostMode(opt))
        })
        .width(Length::Fixed(270.0))
        .padding([10, 14])
        .text_size(12.5)
        .style(theme::dark_pick_list),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let epp_row = row![
        common::setting_label(
            "Prioritas Performa (EPP)",
            "Nilai rendah untuk performa maksimal, nilai tinggi untuk efisiensi daya",
        ),
        row![
            slider(0..=100, f.epp_val, |v| {
                Message::CpuChanged(CpuField::Epp(v))
            })
            .step(5u32)
            .width(Length::Fixed(210.0))
            .style(theme::dark_slider),
            text(format!("{:>3}%", f.epp_val))
                .size(14.5)
                .font(FONT_MONO_BOLD)
                .color(theme::ACCENT_PHANTOM),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let min_row = row![
        common::setting_label(
            "Batas Minimum CPU (%)",
            "Kecepatan terendah prosesor saat sistem tidak sibuk (standar 5%)",
        ),
        text_input("5", &f.min_cpu_text)
            .on_input(|v| Message::CpuChanged(CpuField::MinCpu(v)))
            .width(Length::Fixed(96.0))
            .padding([10, 14])
            .style(theme::dark_text_input),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let max_row = row![
        common::setting_label(
            "Batas Maksimum CPU (%)",
            "Kecepatan tertinggi prosesor (85–95% membantu menjaga suhu lebih rendah)",
        ),
        text_input("100", &f.max_cpu_text)
            .on_input(|v| Message::CpuChanged(CpuField::MaxCpu(v)))
            .width(Length::Fixed(96.0))
            .padding([10, 14])
            .style(theme::dark_text_input),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let igpu_row = row![
        common::setting_label(
            "Manajemen Daya Grafis (iGPU)",
            "Mengatur keseimbangan daya dan performa grafis terintegrasi",
        ),
        pick_list(IgpuModeOption::ALL, Some(f.igpu_mode), |opt| {
            Message::CpuChanged(CpuField::IgpuMode(opt))
        })
        .width(Length::Fixed(270.0))
        .padding([10, 14])
        .text_size(12.5)
        .style(theme::dark_pick_list),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let surface = common::group_card(
        "Kontrol CPU & Grafis",
        column![
            boost_row,
            common::divider(),
            epp_row,
            common::divider(),
            min_row,
            common::divider(),
            max_row,
            common::divider(),
            igpu_row,
            common::divider(),
            common::toggle_row(
                "Pendinginan Aktif",
                "Memaksimalkan putaran kipas sebelum kecepatan prosesor diturunkan",
                f.active_cooling,
                |v| Message::CpuChanged(CpuField::ActiveCooling(v)),
                false,
            ),
            if f.dpst_enabled.is_some() {
                common::toggle_row(
                    "Intel DPST (Kontras Otomatis)",
                    "Menonaktifkan perubahan kontras layar otomatis (memerlukan restart)",
                    f.dpst_enabled.unwrap_or(false),
                    Message::ToggleDpst,
                    true,
                )
            } else {
                common::toggle_row_disabled(
                    "Intel DPST (Kontras Otomatis)",
                    "Fitur ini tidak tersedia pada perangkat Anda",
                    false,
                    true,
                )
            },
        ]
        .spacing(14)
        .into(),
    );

    let mut sections: Vec<Element<'_, Message>> = vec![header.into(), surface];
    if state.settings.thermal_ceiling_watts >= 12 {
        sections.push(
            text(format!(
                "Batas termal terkalibrasi: {}W",
                state.settings.thermal_ceiling_watts
            ))
            .size(12.0)
            .color(theme::TEXT_MUTED)
            .into(),
        );
    }
    common::stagger_column(state.page_anim_t, sections)
}
