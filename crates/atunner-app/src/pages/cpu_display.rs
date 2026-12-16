//! Page 2: CPU & Display — Custom AC Tuning (powrprof), 15s Thermal Calibration & Dynamic Intel DPST.

use iced::widget::{button, column, pick_list, row, slider, text, text_input};
use iced::{Alignment, Element, Length};

use crate::pages::common;
use crate::state::{BoostModeOption, CpuField, IgpuModeOption, Message, UiState};
use crate::theme;

pub fn view(state: &UiState) -> Element<'_, Message> {
    let f = &state.cpu_form;
    let hw = &state.hardware;

    let cpu_title = if hw.is_intel() {
        format!("Tuning CPU & {}", hw.gpu_summary.replace("Intel(R) ", ""))
    } else {
        format!("Tuning CPU ({}) & iGPU", hw.platform_class)
    };
    let subtitle = format!(
        "Atur agresivitas Turbo Boost (Max {:.1} GHz), frekuensi min/max, EPP, manajemen daya iGPU, dan stabilitas kecerahan layar.",
        hw.max_turbo_ghz()
    );

    let boost_row = row![
        common::setting_label(
            "Mode Turbo Boost CPU",
            "Menentukan agresivitas clock prosesor. Pilih 'Efficient Enabled' untuk harian atau 'Aggressive' dengan pendingin optimal."
        ),
        pick_list(BoostModeOption::ALL, Some(f.boost_mode), |opt| {
            Message::CpuChanged(CpuField::BoostMode(opt))
        })
        .width(Length::Fixed(260.0))
        .padding([7, 10])
        .text_size(12.2)
        .style(theme::dark_pick_list),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let epp_row = row![
        common::setting_label(
            "SpeedShift / CPPC EPP (0 = Ngebut, 100 = Hemat)",
            "Mengatur seberapa cepat CPU merespons beban kerja. 0 = clock maksimal instan."
        ),
        row![
            slider(0..=100, f.epp_val, |v| {
                Message::CpuChanged(CpuField::Epp(v))
            })
            .step(5u32)
            .width(Length::Fixed(200.0))
            .style(theme::dark_slider),
            common::tabular_text(format!("{:>3}%", f.epp_val), 13.0, theme::ACCENT_BLUE),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let min_row = row![
        common::setting_label(
            "Batas Minimal CPU (%)",
            "Set ke 100% saat mode Overclock agar clock CPU selalu siaga di frekuensi tinggi (default: 5%)."
        ),
        text_input("5", &f.min_cpu_text)
            .on_input(|v| Message::CpuChanged(CpuField::MinCpu(v)))
            .width(Length::Fixed(90.0))
            .padding([7, 10])
            .style(theme::dark_text_input),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let max_row = row![
        common::setting_label(
            "Batas Maksimal CPU (%)",
            "100% membuka penuh Turbo Boost; turunkan ke 85–95% jika ingin menjaga suhu tetap rendah."
        ),
        text_input("100", &f.max_cpu_text)
            .on_input(|v| Message::CpuChanged(CpuField::MaxCpu(v)))
            .width(Length::Fixed(90.0))
            .padding([7, 10])
            .style(theme::dark_text_input),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let igpu_row = row![
        common::setting_label(
            "Manajemen Daya iGPU",
            "Mengatur prioritas daya grafis terintegrasi untuk rendering UI, video HD, dan game ringan."
        ),
        pick_list(IgpuModeOption::ALL, Some(f.igpu_mode), |opt| {
            Message::CpuChanged(CpuField::IgpuMode(opt))
        })
        .width(Length::Fixed(260.0))
        .padding([7, 10])
        .text_size(12.2)
        .style(theme::dark_pick_list),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let dpst_status_text = match f.dpst_enabled {
        Some(true) => "Status saat ini: Aktif",
        Some(false) => "Status saat ini: Nonaktif (Disarankan)",
        None => "Status: Adapter Intel iGPU tidak terdeteksi",
    };

    let apply_row = row![
        button(text("Terapkan Pengaturan CPU & iGPU").size(12.5))
            .padding([9, 18])
            .style(theme::accent_button(theme::ACCENT_BLUE, theme::ACCENT_BLUE))
            .on_press_maybe((!state.is_busy).then_some(Message::ApplyCustomAc)),
        button(text("Kalibrasi Pendingin (15 Detik)").size(12.5))
            .padding([9, 16])
            .style(theme::outline_button(theme::ACCENT_GREEN))
            .on_press_maybe((!state.is_busy).then_some(Message::StartCalibration)),
    ]
    .spacing(10);

    let ceiling_note = if state.settings.thermal_ceiling_watts >= 12 {
        format!(
            "Thermal Ceiling terkalibrasi: {}W (digunakan otomatis untuk membatasi preset agar tidak throttling).",
            state.settings.thermal_ceiling_watts
        )
    } else {
        "Belum dikalibrasi — jalankan 'Kalibrasi Pendingin (15 Detik)' untuk menemukan batas daya stabil laptop Anda.".into()
    };

    let card = common::group_card(
        "Pengaturan Halus (Tier-1 Universal • Native powrprof • Saat AC)",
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
                "Pendinginan Aktif (Kipas Prioritas)",
                "Kipas akan berputar maksimal lebih dulu sebelum CPU menurunkan kecepatan (thermal throttling).",
                f.active_cooling,
                |v| Message::CpuChanged(CpuField::ActiveCooling(v)),
                false,
            ),
            if f.dpst_enabled.is_some() {
                common::toggle_row(
                    "Intel DPST (Auto-Contrast Layar — Dynamic Display Enumeration)",
                    "DPST sering membuat layar berubah terang/redup sendiri. Matikan agar warna & kecerahan layar stabil (butuh restart).",
                    f.dpst_enabled.unwrap_or(false),
                    Message::ToggleDpst,
                    true,
                )
            } else {
                common::toggle_row_disabled(
                    "Intel DPST (Auto-Contrast Layar) — Tidak Tersedia",
                    "Adapter Intel iGPU dengan DPST tidak terdeteksi di perangkat ini, jadi pengaturan ini dinonaktifkan.",
                    false,
                    true,
                )
            },
            text(dpst_status_text)
                .size(11.5)
                .color(theme::ACCENT_AMBER),
            text(ceiling_note).size(11.5).color(theme::TEXT_SECONDARY),
            apply_row,
        ]
        .spacing(10)
        .into(),
    );

    column![
        common::page_header(cpu_title, subtitle),
        card,
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}
