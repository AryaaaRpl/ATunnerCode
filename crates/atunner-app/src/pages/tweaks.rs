//! Page 4: System Tweaks — Native Win32 SCM, Registry, Task Scheduler COM & Snapshot Restore.

use iced::widget::{button, column, row, text};
use iced::{Element, Length};

use crate::pages::common;
use crate::state::{Message, TweaksField, UiState};
use crate::theme;

pub fn view(state: &UiState) -> Element<'_, Message> {
    let f = &state.tweaks_form;

    let auto_start_desc = if f.auto_start_loading {
        "Memeriksa jadwal Windows Task Scheduler di background (non-blocking)..."
    } else {
        "Mendaftarkan ATunnerCode ke Windows Task Scheduler COM (TASK_RUNLEVEL_HIGHEST) agar otomatis berjalan saat login tanpa terblokir UAC."
    };

    let btn_row = row![
        button(text("Terapkan Optimasi Terpilih").size(12.2))
            .padding([9, 18])
            .style(theme::accent_button(theme::ACCENT_RED, theme::ACCENT_RED))
            .on_press_maybe((!state.is_busy).then_some(Message::ApplyTweaks)),
        button(text("Kembalikan ke Default Windows (Snapshot)").size(12.2))
            .padding([9, 16])
            .style(theme::secondary_button)
            .on_press_maybe((!state.is_busy).then_some(Message::RestoreDefaults)),
    ]
    .spacing(10);

    let card = common::group_card(
        "Daftar Optimasi (Snapshot Awal Otomatis — 100% Dapat Dikembalikan ke Default)",
        column![
            common::toggle_row(
                "Matikan Telemetry Windows (DiagTrack)",
                "Menghentikan pengiriman data diagnostik di background via Win32 SCM agar CPU & disk lebih ringan.",
                f.disable_telemetry,
                |v| Message::TweaksChanged(TweaksField::Telemetry(v)),
                false,
            ),
            common::toggle_row(
                "Matikan SysMain (Superfetch)",
                "Mengurangi aktivitas baca/tulis SSD dan penggunaan RAM otomatis oleh Windows di background.",
                f.disable_sysmain,
                |v| Message::TweaksChanged(TweaksField::SysMain(v)),
                false,
            ),
            common::toggle_row(
                "Matikan Windows Power Throttling",
                "Mencegah Windows membatasi performa aplikasi latar belakang saat meeting, streaming audio, atau gaming.",
                f.disable_power_throttling,
                |v| Message::TweaksChanged(TweaksField::PowerThrottling(v)),
                false,
            ),
            common::toggle_row(
                "Optimasi Latensi Jaringan (Matikan TCP Nagle & Auto-Tuning Level 4)",
                "Menulis TCPNoDelay=1 & TcpAckFrequency=1 pada tiap interface jaringan, lalu mengatur MSFT_NetTCPSetting AutoTuningLevelLocal ke level 4 via WMI. Nilai awal dipulihkan lewat tombol Kembalikan ke Default.",
                f.optimize_tcp_nagle,
                |v| Message::TweaksChanged(TweaksField::TcpNagle(v)),
                false,
            ),
            common::toggle_row(
                "Aktifkan Windows Game Mode",
                "Memprioritaskan alokasi resource CPU dan GPU untuk aplikasi/game yang sedang aktif.",
                f.enable_game_mode,
                |v| Message::TweaksChanged(TweaksField::GameMode(v)),
                false,
            ),
            common::toggle_row(
                "Auto-Run on Startup (Jalankan Saat Windows Menyala)",
                auto_start_desc,
                f.auto_start_windows,
                Message::ToggleAutoStart,
                true,
            ),
            btn_row,
        ]
        .spacing(10)
        .into(),
    );

    let behavior_card = common::group_card(
        "Perilaku Aplikasi",
        column![
            common::toggle_row(
                "Minimalkan ke System Tray Saat Jendela Ditutup",
                "Jika aktif, tombol tutup (X) menyembunyikan jendela dan aplikasi tetap berjalan di tray. Jika nonaktif, aplikasi langsung keluar.",
                state.settings.minimize_to_tray,
                Message::ToggleMinimizeToTray,
                false,
            ),
            common::toggle_row(
                "Cek Update Otomatis Saat Aplikasi Dibuka",
                "Memeriksa GitHub Releases sekali saat startup (maksimal 1x per hari). Tidak ada unduhan otomatis.",
                state.settings.check_updates_on_startup,
                Message::ToggleCheckUpdates,
                true,
            ),
        ]
        .spacing(10)
        .into(),
    );

    column![
        common::page_header(
            "Optimasi Sistem, Service Background & Jaringan",
            "Semua perubahan dijalankan 100% melalui Win32 SCM, Registry, dan MTA COM (zero CLI background). Snapshot awal Windows disimpan otomatis di %APPDATA%\\ATunnerCode\\snapshot.json."
        ),
        card,
        behavior_card,
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}
