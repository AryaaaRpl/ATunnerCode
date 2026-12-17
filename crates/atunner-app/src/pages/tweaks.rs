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

    // 1. Borderless Hero Header + Action Pills
    let header = row![
        column![
            text("Optimasi OS")
                .size(26.0)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text("Snapshot otomatis • Dapat dikembalikan kapan saja")
                .size(12.5)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(4)
        .width(Length::Fill),
        row![
            button(text("Kembalikan Default").size(12.5).font(FONT_BOLD))
                .padding([12, 18])
                .style(theme::phantom_pill_secondary_button)
                .on_press_maybe((!state.is_busy).then_some(Message::RestoreDefaults)),
            button(text("Terapkan Optimasi").size(13.0).font(FONT_BOLD))
                .padding([12, 22])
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
        "Service & Jaringan",
        column![
            common::toggle_row(
                "Matikan Telemetry (DiagTrack)",
                "Hentikan diagnostik Windows di background",
                f.disable_telemetry,
                |v| Message::TweaksChanged(TweaksField::Telemetry(v)),
                false,
            ),
            common::toggle_row(
                "Matikan SysMain (Superfetch)",
                "Kurangi baca/tulis SSD & RAM background",
                f.disable_sysmain,
                |v| Message::TweaksChanged(TweaksField::SysMain(v)),
                false,
            ),
            common::toggle_row(
                "Matikan Power Throttling",
                "Cegah limitasi performa aplikasi background",
                f.disable_power_throttling,
                |v| Message::TweaksChanged(TweaksField::PowerThrottling(v)),
                false,
            ),
            common::toggle_row(
                "Optimasi Latensi Jaringan",
                "TCPNoDelay & Auto-Tuning level 4",
                f.optimize_tcp_nagle,
                |v| Message::TweaksChanged(TweaksField::TcpNagle(v)),
                false,
            ),
            common::toggle_row(
                "Windows Game Mode",
                "Prioritas CPU/GPU untuk aplikasi aktif",
                f.enable_game_mode,
                |v| Message::TweaksChanged(TweaksField::GameMode(v)),
                false,
            ),
            common::toggle_row(
                "Auto-Run on Startup",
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
            .size(16.0)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        common::toggle_row(
            "Minimalkan ke System Tray",
            "Tombol tutup menyembunyikan jendela ke tray",
            state.settings.minimize_to_tray,
            Message::ToggleMinimizeToTray,
            false,
        ),
        common::toggle_row(
            "Cek Update Saat Startup",
            "Periksa rilis GitHub maksimal 1x per hari",
            state.settings.check_updates_on_startup,
            Message::ToggleCheckUpdates,
            true,
        ),
    ]
    .spacing(12)
    .width(Length::Fill);

    column![header, tweaks_surface, behavior_section]
        .spacing(24)
        .width(Length::Fill)
        .into()
}
