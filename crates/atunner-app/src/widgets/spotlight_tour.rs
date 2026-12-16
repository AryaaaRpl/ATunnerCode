//! 5-Step Spotlight Onboarding Tour overlay (parity with legacy MainWindow.cs §7.5).

use iced::widget::{button, column, container, opaque, row, space, text};
use iced::{Alignment, Element, Length};

use crate::modal_focus;
use crate::theme;

struct TourStepInfo {
    title: &'static str,
    body: &'static str,
    focus_hint: &'static str,
}

const STEPS: [TourStepInfo; 5] = [
    TourStepInfo {
        title: "Pantau CPU & Suhu Secara Langsung",
        body: "Grafik ini menunjukkan beban CPU (%), kecepatan prosesor (GHz), dan suhu (°C). Jika laptop terasa panas atau kecepatan turun terus, Anda langsung mengetahuinya di sini.",
        focus_hint: "Fokus: Kartu CPU & Thermal Oscilloscope di Dashboard",
    },
    TourStepInfo {
        title: "Pilih Mode Sesuai Aktivitas Anda",
        body: "Tidak perlu paham angka Watt! Pilih 'Hemat Baterai' untuk ngetik/kuliah, 'Harian Seimbang' untuk kerja & coding, atau 'Performa / Gaming' saat main game & edit video.",
        focus_hint: "Fokus: 4 Kartu Mode Performa di Dashboard (bisa dikustomisasi lewat tombol Edit)",
    },
    TourStepInfo {
        title: "Auto-Setup Aman (1-Klik Pemula)",
        body: "Baru pertama kali pakai? Klik tombol ini agar ATunnerCode otomatis mengatur mode Seimbang, Auto-Clean RAM aman SSD, pengingat baterai 25%–80%, dan Screen Time lokal.",
        focus_hint: "Fokus: Tombol hijau 'Auto-Setup Aman (1-Klik Pemula)' di kanan atas Dashboard",
    },
    TourStepInfo {
        title: "Bersihkan RAM Tanpa Menutup Aplikasi",
        body: "Laptop mulai patah-patah karena banyak tab? Klik 'Bersihkan RAM' kapan saja untuk membuang sampah memori tanpa menutup kerjaan yang sedang terbuka.",
        focus_hint: "Fokus: Tombol 'Bersihkan RAM' di bar atas, sidebar kiri, atau System Tray",
    },
    TourStepInfo {
        title: "Cek Umur Laptop, Repasta & Gemini AI",
        body: "Buka menu Kesehatan untuk cek apakah laptop waktunya bersih debu/repasta, atau buka menu Activity & AI agar Gemini AI pilihkan mode terbaik!",
        focus_hint: "Fokus: Menu 'Kesehatan' & 'Activity & AI' di sidebar kiri",
    },
];

pub fn view<'a, Message: Clone + 'a>(
    step_index: usize,
    on_prev: Message,
    on_next: Message,
    on_finish: Message,
) -> Element<'a, Message> {
    let idx = step_index.min(STEPS.len() - 1);
    let step = &STEPS[idx];
    let is_last = idx + 1 >= STEPS.len();

    let header = row![
        text(format!("PANDUAN PEMULA • {} / {}", idx + 1, STEPS.len()))
            .size(11)
            .color(theme::ACCENT_VOLT),
        space::horizontal(),
        text("Tekan Esc untuk menutup")
            .size(11)
            .color(theme::TEXT_MUTED),
    ]
    .align_y(Alignment::Center);

    let focus_pill = container(
        text(step.focus_hint)
            .size(11.5)
            .color(theme::ACCENT_BLUE),
    )
    .padding([6, 10])
    .width(Length::Fill)
    .style(theme::inset_box_style);

    let mut right_actions = row![].spacing(8);
    if idx > 0 {
        right_actions = right_actions.push(
            button(text("Kembali").size(12))
                .padding([6, 12])
                .style(theme::secondary_button)
                .on_press(on_prev),
        );
    }
    right_actions = right_actions.push(
        button(text(if is_last { "Selesai" } else { "Lanjut" }).size(12))
            .padding([6, 16])
            .style(theme::accent_button(theme::ACCENT_VOLT, theme::ACCENT_VOLT))
            .on_press(if is_last { on_finish.clone() } else { on_next }),
    );

    let actions = row![
        button(text("Lewati").size(12))
            .padding([6, 12])
            .style(theme::accent_button(theme::BG_CARD, theme::BORDER_SUBTLE))
            .on_press(on_finish),
        space::horizontal(),
        right_actions,
    ]
    .align_y(Alignment::Center);

    let card = container(
        column![
            header,
            text(step.title).size(16).color(theme::TEXT_PRIMARY),
            text(step.body).size(12.5).color(theme::TEXT_SECONDARY),
            focus_pill,
            actions,
        ]
        .spacing(12),
    )
    .width(Length::Fixed(440.0))
    .padding(20)
    .style(theme::card_elevated_style);

    opaque(
        container(card)
            .id(modal_focus::scope_id())
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::modal_backdrop_style),
    )
}
