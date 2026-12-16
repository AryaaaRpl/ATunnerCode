//! Page 1: Memory Cleaner, Safe SSD Auto-Clean & Notification Settings.

use atunner_core::memory::{CleanTrigger, MemoryArea};
use iced::widget::{button, column, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::pages::common;
use crate::state::{MemoryField, Message, UiState};
use crate::theme;

pub fn view(state: &UiState) -> Element<'_, Message> {
    let f = &state.memory_form;

    let action_bar = row![
        button(text("Bersihkan RAM Sekarang").size(12.5))
            .padding([9, 18])
            .style(theme::accent_button(theme::ACCENT_RED, theme::ACCENT_RED))
            .on_press_maybe(
                (!state.is_busy).then_some(Message::RunMemoryClean(CleanTrigger::Manual))
            ),
        button(text("Pilih Rekomendasi Aman").size(12.5))
            .padding([9, 16])
            .style(theme::secondary_button)
            .on_press(Message::MemoryChanged(MemoryField::SelectRecommendedSafe)),
    ]
    .spacing(10);

    // Group 1: Background Automation
    let row_interval = row![
        common::setting_label(
            "Jeda Minimal Antar Pembersihan (Menit)",
            "Mencegah pembersihan terjadi terlalu sering berturut-turut (1–120 menit)."
        ),
        text_input("5", &f.interval_text)
            .on_input(|v| Message::MemoryChanged(MemoryField::Interval(v)))
            .width(Length::Fixed(86.0))
            .padding([7, 10])
            .style(theme::dark_text_input),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let row_threshold = row![
        common::setting_label(
            "Ambang Batas RAM (%)",
            "Otomatis membersihkan RAM ketika penggunaan mencapai persentase ini (30–95%, disarankan 75%)."
        ),
        text_input("75", &f.threshold_text)
            .on_input(|v| Message::MemoryChanged(MemoryField::Threshold(v)))
            .width(Length::Fixed(86.0))
            .padding([7, 10])
            .style(theme::dark_text_input),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let exclusions = column![
        text("Daftar Proses yang Dilindungi (tidak ikut dipangkas, pisahkan dengan koma):")
            .size(11.8)
            .color(theme::TEXT_SECONDARY),
        text_input("Idle, System, ATunnerCode, ...", &f.exclusions_csv)
            .on_input(|v| Message::MemoryChanged(MemoryField::Exclusions(v)))
            .padding([8, 10])
            .size(12)
            .style(theme::dark_text_input),
    ]
    .spacing(6);

    let auto_card = common::group_card(
        "Otomatisasi di Background",
        column![
            common::toggle_row(
                "Aktifkan Pembersihan Otomatis",
                "Berjalan diam-diam di background dan membersihkan RAM otomatis saat pemakaian melewati batas ambang.",
                f.auto_clean_enabled,
                |v| Message::MemoryChanged(MemoryField::AutoClean(v)),
                false,
            ),
            common::toggle_row(
                "Mode Aman SSD & Anti-Stutter (Disarankan)",
                "Saat Auto-Clean di bawah 85% RAM, hanya bersihkan cache (Standby/Modified/Combined) tanpa memangkas WorkingSet agar SSD awet & bebas stutter.",
                f.safe_ssd_mode,
                |v| Message::MemoryChanged(MemoryField::SafeSsd(v)),
                false,
            ),
            row_interval,
            row_threshold,
            common::divider(),
            exclusions,
        ]
        .spacing(10)
        .into(),
    );

    // Group 2: Notifications
    let notif_btns = row![
        button(text("Simpan Pengaturan Auto-Clean & Notifikasi").size(12))
            .padding([8, 16])
            .style(theme::accent_button(theme::ACCENT_BLUE, theme::ACCENT_BLUE))
            .on_press(Message::SaveMemorySettings),
        button(text("Tes Notifikasi Sekarang").size(12))
            .padding([8, 16])
            .style(theme::secondary_button)
            .on_press(Message::TestNotification),
    ]
    .spacing(10);

    let notif_card = common::group_card(
        "Sistem Notifikasi Pembersihan RAM",
        column![
            common::toggle_row(
                "Beritahu Saat Auto-Clean Background Berjalan",
                "Menampilkan notifikasi setiap kali pembersihan otomatis dipicu di background agar Anda tahu aplikasi bekerja sesuai jadwal.",
                f.notify_auto,
                |v| Message::MemoryChanged(MemoryField::NotifyAuto(v)),
                false,
            ),
            common::toggle_row(
                "Beritahu Saat Pembersihan Manual / System Tray",
                "Menampilkan ringkasan jumlah MB RAM yang berhasil dibebaskan setelah pembersihan manual.",
                f.notify_manual,
                |v| Message::MemoryChanged(MemoryField::NotifyManual(v)),
                false,
            ),
            common::toggle_row(
                "Popup Toast Modern ATunnerCode (Pojok Kanan Bawah)",
                "Notifikasi borderless gelap dengan logo ATunnerCode; otomatis disembunyikan saat layar fullscreen.",
                f.use_toast,
                |v| Message::MemoryChanged(MemoryField::UseToast(v)),
                false,
            ),
            common::toggle_row(
                "Notifikasi Bawaan Windows (System Tray Balloon)",
                "Opsi cadangan bila Popup Toast dimatikan.",
                f.use_tray_balloon,
                |v| Message::MemoryChanged(MemoryField::UseTrayBalloon(v)),
                true,
            ),
            text(&f.last_clean_summary)
                .size(12)
                .color(theme::ACCENT_AMBER),
            notif_btns,
        ]
        .spacing(10)
        .into(),
    );

    // Group 3: 8 Native NT Memory Areas
    let area_card = common::group_card(
        "Area Memori yang Dibersihkan (Native NT API)",
        column![
            area_toggle(
                "Working Set (Memori Aplikasi)",
                "Memangkas RAM berlebih dari aplikasi yang sedang terbuka agar memori tersedia lebih lega.",
                f.areas,
                MemoryArea::WORKING_SET,
                false,
            ),
            area_toggle(
                "Standby List — Paling Efektif",
                "Menghapus cache file lama di RAM tanpa menutup aplikasi yang sedang berjalan.",
                f.areas,
                MemoryArea::STANDBY_LIST,
                false,
            ),
            area_toggle(
                "Standby List (Prioritas Rendah)",
                "Versi lebih ringan yang hanya membersihkan cache prioritas rendah.",
                f.areas,
                MemoryArea::STANDBY_LIST_LOW_PRIORITY,
                false,
            ),
            area_toggle(
                "Modified Page List",
                "Menyimpan data tertunda ke SSD lalu membebaskan halamannya dari RAM.",
                f.areas,
                MemoryArea::MODIFIED_PAGE_LIST,
                false,
            ),
            area_toggle(
                "Combined Page List",
                "Menggabungkan halaman memori identik di RAM untuk menghemat kapasitas.",
                f.areas,
                MemoryArea::COMBINED_PAGE_LIST,
                false,
            ),
            area_toggle(
                "System File Cache",
                "Membersihkan cache sistem file Windows yang membesar saat menyalin file.",
                f.areas,
                MemoryArea::SYSTEM_FILE_CACHE,
                false,
            ),
            area_toggle(
                "Modified File Cache (Flush Drive)",
                "Menulis buffer disk yang tertunda langsung ke SSD.",
                f.areas,
                MemoryArea::MODIFIED_FILE_CACHE,
                false,
            ),
            area_toggle(
                "Registry Cache",
                "Merapikan cache registry Windows di memori.",
                f.areas,
                MemoryArea::REGISTRY_CACHE,
                true,
            ),
        ]
        .spacing(8)
        .into(),
    );

    column![
        common::page_header(
            "Pembersih RAM, Otomatisasi & Notifikasi",
            "Mesin pembersih memori native NtSetSystemInformation (64-bit aligned). Atur pembersihan otomatis beserta notifikasi desktop agar Anda tahu persis kapan RAM dibersihkan di background."
        ),
        action_bar,
        auto_card,
        notif_card,
        area_card,
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}

fn area_toggle<'a>(
    title: &'a str,
    desc: &'a str,
    current: MemoryArea,
    flag: MemoryArea,
    is_last: bool,
) -> Element<'a, Message> {
    common::toggle_row(
        title,
        desc,
        current.contains(flag),
        move |v| Message::MemoryChanged(MemoryField::ToggleArea(flag, v)),
        is_last,
    )
}
