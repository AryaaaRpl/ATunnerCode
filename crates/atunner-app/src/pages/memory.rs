//! Page 1: Pembersih RAM — Phantom Obsidian Pitch-Black (#000000) Matte Chunky UI.

use atunner_core::memory::{CleanTrigger, MemoryArea};
use iced::widget::{button, column, container, row, space, text, text_input};
use iced::{Alignment, Element, Length};

use crate::pages::common::{self, FONT_BOLD, FONT_MONO_BOLD};
use crate::state::{MemoryField, Message, UiState};
use crate::theme;

pub fn view(state: &UiState) -> Element<'_, Message> {
    let f = &state.memory_form;
    let mem = &state.telemetry.memory;

    // 1. Borderless Phantom Hero Header + Live RAM Readout
    let hero = row![
        column![
            text("Pembersih RAM")
                .size(26.0)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            row![
                text(format!("{:.1} / {:.1} GB", mem.used_gb(), mem.total_gb()))
                    .size(20.0)
                    .font(FONT_MONO_BOLD)
                    .color(theme::TEXT_PRIMARY),
                container(
                    text(format!("{}% TERPAKAI", mem.load_percent))
                        .size(11.0)
                        .font(FONT_BOLD)
                        .color(theme::ACCENT_PHANTOM),
                )
                .padding([5, 11])
                .style(theme::phantom_accent_pill_style),
                text(format!("•  {:.1} GB bebas", mem.available_gb()))
                    .size(12.5)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(6)
        .width(Length::Fill),
        row![
            button(text("Rekomendasi Aman").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding(common::BTN_SECONDARY_PAD)
                .style(theme::phantom_pill_secondary_button)
                .on_press(Message::MemoryChanged(MemoryField::SelectRecommendedSafe)),
            button(text("Bersihkan RAM").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
                .padding(common::BTN_PRIMARY_PAD)
                .style(theme::phantom_pill_primary_button)
                .on_press_maybe(
                    (!state.is_busy).then_some(Message::RunMemoryClean(CleanTrigger::Manual))
                ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    // Sleek borderless RAM bar directly on #000000
    let mut ram_bar = column![common::progress_bar(
        mem.load_percent as f32 / 100.0,
        theme::ACCENT_PHANTOM,
        8.0,
    )]
    .spacing(8);
    if !f.last_clean_summary.contains("Belum ada pembersihan") {
        ram_bar = ram_bar.push(
            text(&f.last_clean_summary)
                .size(12.0)
                .color(theme::TEXT_MUTED),
        );
    }

    // 2. Unified Surface: Otomatisasi & Notifikasi
    let row_interval = row![
        common::setting_label("Jeda Pembersihan (Menit)", "Minimal 1–240 menit"),
        text_input("5", &f.interval_text)
            .on_input(|v| Message::MemoryChanged(MemoryField::Interval(v)))
            .width(Length::Fixed(92.0))
            .padding([10, 14])
            .style(theme::dark_text_input),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let row_threshold = row![
        common::setting_label("Ambang Batas RAM (%)", "Rentang 40–95% (disarankan 75%)"),
        text_input("75", &f.threshold_text)
            .on_input(|v| Message::MemoryChanged(MemoryField::Threshold(v)))
            .width(Length::Fixed(92.0))
            .padding([10, 14])
            .style(theme::dark_text_input),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let exclusions = column![
        text("Proses dilindungi")
            .size(12.0)
            .color(theme::TEXT_SECONDARY),
        text_input("Idle, System, ATunnerCode, ...", &f.exclusions_csv)
            .on_input(|v| Message::MemoryChanged(MemoryField::Exclusions(v)))
            .padding([10, 14])
            .size(12.5)
            .style(theme::dark_text_input),
    ]
    .spacing(6);

    let save_row = row![
        button(text("Simpan Pengaturan").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
            .padding(common::BTN_PRIMARY_PAD)
            .style(theme::phantom_pill_primary_button)
            .on_press(Message::SaveMemorySettings),
        button(text("Tes Notifikasi").size(common::BTN_TEXT_SIZE).font(FONT_BOLD))
            .padding(common::BTN_SECONDARY_PAD)
            .style(theme::phantom_pill_secondary_button)
            .on_press(Message::TestNotification),
        space::horizontal(),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let auto_notif_surface = common::group_card(
        "Otomatisasi & Notifikasi",
        column![
            common::toggle_row(
                "Pembersihan Otomatis",
                "Membersihkan memori secara otomatis ketika penggunaan melewati batas",
                f.auto_clean_enabled,
                |v| Message::MemoryChanged(MemoryField::AutoClean(v)),
                false,
            ),
            common::toggle_row(
                "Mode Aman SSD",
                "Hanya membersihkan cache saat penggunaan memori masih di bawah 85%",
                f.safe_ssd_mode,
                |v| Message::MemoryChanged(MemoryField::SafeSsd(v)),
                false,
            ),
            row_interval,
            row_threshold,
            common::divider(),
            exclusions,
            common::divider(),
            common::toggle_row(
                "Notifikasi Pembersihan Otomatis",
                "Menampilkan pemberitahuan setelah pembersihan otomatis selesai",
                f.notify_auto,
                |v| Message::MemoryChanged(MemoryField::NotifyAuto(v)),
                false,
            ),
            common::toggle_row(
                "Notifikasi Pembersihan Manual",
                "Menampilkan ringkasan memori yang dibebaskan setelah pembersihan manual",
                f.notify_manual,
                |v| Message::MemoryChanged(MemoryField::NotifyManual(v)),
                false,
            ),
            common::toggle_row(
                "Notifikasi Pop-up",
                "Otomatis disembunyikan saat aplikasi layar penuh sedang aktif",
                f.use_toast,
                |v| Message::MemoryChanged(MemoryField::UseToast(v)),
                true,
            ),
            save_row,
        ]
        .spacing(12)
        .into(),
    );

    // 3. Surface: 8 Native NT Memory Areas
    let area_surface = common::group_card(
        "Area Pembersihan Memori",
        column![
            area_toggle("Working Set", "Mengurangi penggunaan RAM pada aplikasi yang sedang berjalan", f.areas, MemoryArea::WORKING_SET, false),
            area_toggle("Standby List", "Membersihkan cache berkas lama yang tidak lagi digunakan", f.areas, MemoryArea::STANDBY_LIST, false),
            area_toggle("Standby Prioritas Rendah", "Membersihkan cache memori berprioritas rendah", f.areas, MemoryArea::STANDBY_LIST_LOW_PRIORITY, false),
            area_toggle("Modified Page List", "Menyimpan data memori tertunda ke penyimpanan sebelum dikosongkan", f.areas, MemoryArea::MODIFIED_PAGE_LIST, false),
            area_toggle("Combined Page List", "Menggabungkan halaman memori identik untuk menghemat kapasitas", f.areas, MemoryArea::COMBINED_PAGE_LIST, false),
            area_toggle("System File Cache", "Membersihkan cache sistem berkas Windows", f.areas, MemoryArea::SYSTEM_FILE_CACHE, false),
            area_toggle("Modified File Cache", "Menyelesaikan antrean penulisan cache berkas ke penyimpanan", f.areas, MemoryArea::MODIFIED_FILE_CACHE, false),
            area_toggle("Registry Cache", "Merapikan cache konfigurasi sistem Windows", f.areas, MemoryArea::REGISTRY_CACHE, true),
        ]
        .spacing(10)
        .into(),
    );

    common::stagger_column(
        state.page_anim_t,
        vec![
            hero.into(),
            ram_bar.into(),
            auto_notif_surface,
            area_surface,
        ],
    )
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
