//! Page 4: Optimasi OS — Phantom Obsidian Pitch-Black (#000000) Matte Chunky UI.

use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};

use crate::pages::common::{self, FONT_BOLD};
use crate::state::{Message, TweaksField, UiState};
use crate::theme;

pub fn view(state: &UiState) -> Element<'_, Message> {
    let f = &state.tweaks_form;

    let auto_start_desc = if f.auto_start_loading {
        "Memeriksa Task Scheduler..."
    } else {
        "Jalankan otomatis saat login Windows"
    };

    // 1. Clean Hero Header + Action Pills
    let header = row![
        text("Optimasi OS")
            .size(common::PAGE_TITLE_SIZE)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY)
            .width(Length::Fill),
        row![
            button(text("Kembalikan Default").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding(common::BTN_SECONDARY_PAD)
                .style(theme::phantom_pill_secondary_button)
                .on_press_maybe((!state.is_busy).then_some(Message::RestoreDefaults)),
            button(text("Terapkan Optimasi").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding(common::BTN_PRIMARY_PAD)
                .style(theme::phantom_pill_primary_button)
                .on_press_maybe((!state.is_busy).then_some(Message::ApplyTweaks)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    // 2. Single Clean Surface for OS & Network Tweaks
    let tweaks_surface = common::group_card(
        "Layanan & Jaringan",
        column![
            common::toggle_row(
                "Nonaktifkan Telemetri (DiagTrack)",
                "Menghentikan pengiriman data diagnostik Windows di latar belakang",
                f.disable_telemetry,
                |v| Message::TweaksChanged(TweaksField::Telemetry(v)),
                false,
            ),
            common::toggle_row(
                "Nonaktifkan SysMain (Superfetch)",
                "Mengurangi aktivitas baca/tulis penyimpanan dan memori di latar belakang",
                f.disable_sysmain,
                |v| Message::TweaksChanged(TweaksField::SysMain(v)),
                false,
            ),
            common::toggle_row(
                "Nonaktifkan Power Throttling",
                "Mencegah Windows membatasi performa aplikasi yang berjalan di latar belakang",
                f.disable_power_throttling,
                |v| Message::TweaksChanged(TweaksField::PowerThrottling(v)),
                false,
            ),
            common::toggle_row(
                "Optimasi Latensi Jaringan",
                "Mempercepat respons koneksi jaringan untuk aktivitas daring dan gim",
                f.optimize_tcp_nagle,
                |v| Message::TweaksChanged(TweaksField::TcpNagle(v)),
                false,
            ),
            common::toggle_row(
                "Windows Game Mode",
                "Memprioritaskan sumber daya prosesor dan grafis untuk aplikasi yang aktif",
                f.enable_game_mode,
                |v| Message::TweaksChanged(TweaksField::GameMode(v)),
                false,
            ),
            common::toggle_row(
                "Jalankan Saat Startup",
                auto_start_desc,
                f.auto_start_windows,
                Message::ToggleAutoStart,
                true,
            ),
        ]
        .spacing(12)
        .into(),
    );

    // 3. Borderless App Behavior Section directly on #000000
    let behavior_section = column![
        text("Aplikasi")
            .size(common::SECTION_TITLE_SIZE)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        common::toggle_row(
            "Minimalkan ke System Tray",
            "Menyembunyikan aplikasi ke area notifikasi saat tombol tutup ditekan",
            state.settings.minimize_to_tray,
            Message::ToggleMinimizeToTray,
            false,
        ),
        common::toggle_row(
            "Periksa Pembaruan Otomatis",
            "Memeriksa ketersediaan versi terbaru saat aplikasi dibuka",
            state.settings.check_updates_on_startup,
            Message::ToggleCheckUpdates,
            true,
        ),
    ]
    .spacing(12)
    .width(Length::Fill);

    common::stagger_column(
        state.page_anim_t,
        vec![header.into(), tweaks_surface, behavior_section.into()],
    )
}
