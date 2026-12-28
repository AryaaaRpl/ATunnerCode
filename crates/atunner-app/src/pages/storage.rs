//! Page: Storage — True 3-Pane WizTree Remake in ATunnerCode Phantom Pitch-Black (#000000).
//! Top-Left: Inline Expandable Tree View (`▸/▾`) | Top-Right: Simultaneous Extensions Panel |
//! Bottom Full-Width: Deep 3-Level Recursive Nested Cushion Treemap + File View Search.

use std::collections::HashSet;
use std::sync::Arc;

use atunner_sys_win::junk_win::format_size_bytes;
use atunner_sys_win::storage_win::{ExtensionStat, LargeFileEntry, StorageNode, StorageScanResult};
use chrono::{Local, TimeZone};
use iced::border::Radius;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Fill, Frame, Geometry, Path, Stroke, Text};
use iced::widget::{
    button, column, container, mouse_area, opaque, row, scrollable, space, stack, text, text_input,
};
use iced::{
    Alignment, Background, Border, Color, Element, Font, Length, Padding, Point, Rectangle,
    Renderer, Size, Theme,
};

use crate::pages::common::{self, FONT_BOLD, FONT_MONO_BOLD};
use crate::state::{Message, StorageViewMode, UiState};
use crate::theme;
use crate::widgets::icons::{self, IconKind};

pub fn view(state: &UiState) -> Element<'_, Message> {
    let sa = &state.storage_analyzer;

    // 1. Compact WizTree Top Toolbar: Drive Selector + Scan + View Tabs + Live Capacity Summary
    let mut drive_pills = row![].spacing(5).align_y(Alignment::Center);
    for drv in &sa.drives {
        let active = drv.root.eq_ignore_ascii_case(&sa.selected_drive);
        let root_clone = drv.root.clone();
        let label = drv.root.trim_end_matches('\\').to_string();
        drive_pills = drive_pills.push(
            button(
                text(label)
                    .size(12.0)
                    .font(if active { FONT_BOLD } else { Font::DEFAULT }),
            )
            .padding([7, 12])
            .style(move |_theme, status| {
                let (bg, border_col, txt) = if active {
                    (
                        theme::ACCENT_PHANTOM_SOFT,
                        theme::ACCENT_PHANTOM_BORDER,
                        theme::ACCENT_PHANTOM,
                    )
                } else {
                    match status {
                        button::Status::Hovered => (
                            theme::BG_CARD_ELEVATED,
                            theme::BORDER_SUBTLE,
                            theme::TEXT_PRIMARY,
                        ),
                        _ => (theme::BG_CARD, theme::BORDER_SUBTLE, theme::TEXT_SECONDARY),
                    }
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: txt,
                    border: Border {
                        color: border_col,
                        width: 1.0,
                        radius: Radius::from(9.0),
                    },
                    ..Default::default()
                }
            })
            .on_press_maybe((!sa.scanning).then_some(Message::StorageSelectDrive(root_clone))),
        );
    }

    let scan_target = sa.selected_drive.clone();
    let scan_btn = button(
        text(if sa.scanning { "Memindai..." } else { "Scan" })
            .size(12.5)
            .font(FONT_BOLD),
    )
    .padding([8, 18])
    .style(theme::phantom_pill_primary_button)
    .on_press_maybe(
        (!sa.scanning && !scan_target.is_empty()).then_some(Message::StorageScanPath(scan_target)),
    );

    let tab_btn = |label: &'static str, mode: StorageViewMode| {
        let active = sa.view_mode == mode;
        button(
            text(label)
                .size(12.0)
                .font(if active { FONT_BOLD } else { Font::DEFAULT }),
        )
        .padding([6, 13])
        .style(move |_theme, status| {
            let (bg, txt) = if active {
                (theme::BG_CARD_ELEVATED, theme::TEXT_PRIMARY)
            } else {
                match status {
                    button::Status::Hovered => (theme::BG_CARD, theme::TEXT_PRIMARY),
                    _ => (Color::TRANSPARENT, theme::TEXT_MUTED),
                }
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: txt,
                border: Border {
                    color: if active {
                        theme::BORDER_SUBTLE
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if active { 1.0 } else { 0.0 },
                    radius: Radius::from(8.0),
                },
                ..Default::default()
            }
        })
        .on_press(Message::StorageSetViewMode(mode))
    };

    let mode_tabs = container(
        row![
            tab_btn("Tree View", StorageViewMode::Folders),
            tab_btn("File View", StorageViewMode::LargestFiles),
        ]
        .spacing(4),
    )
    .padding(3)
    .style(|_theme: &Theme| container::Style {
        background: Some(Background::Color(theme::BG_INPUT)),
        border: Border {
            color: theme::BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        ..Default::default()
    });

    // Inline drive summary (compact WizTree header style)
    let drive_summary = if let Some(drv) = sa
        .drives
        .iter()
        .find(|d| d.root.eq_ignore_ascii_case(&sa.selected_drive))
    {
        let time_part = sa
            .scan
            .as_ref()
            .map(|s| format!("  •  {:.2} dtk", s.elapsed_secs))
            .unwrap_or_default();
        text(format!(
            "Total {}  •  Terpakai {} ({:.0}%)  •  Bebas {}{}",
            format_size_bytes(drv.total_bytes),
            format_size_bytes(drv.used_bytes()),
            drv.used_pct(),
            format_size_bytes(drv.free_bytes),
            time_part
        ))
        .size(11.8)
        .font(Font::MONOSPACE)
        .color(theme::TEXT_SECONDARY)
    } else {
        text("").size(11.8).color(theme::TEXT_MUTED)
    };

    let top_toolbar = row![
        drive_pills,
        scan_btn,
        mode_tabs,
        space::horizontal(),
        drive_summary,
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let mut sections: Vec<Element<'_, Message>> = vec![top_toolbar.into()];

    // Empty / Scanning state before first scan
    let Some(ref scan) = sa.scan else {
        let prompt = container(
            column![
                text(if sa.scanning {
                    "Memindai drive secara paralel (Win32 FindFirstFileExW)..."
                } else {
                    "Pilih drive di atas lalu klik Scan untuk memulai analisis ruang penyimpanan."
                })
                .size(13.5)
                .font(FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
                text("Menampilkan Tree View interaktif, panel Ekstensi File, File View pencarian, dan Visual Treemap bertingkat dalam satu layar.")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([48, 24])
        .center_x(Length::Fill)
        .style(theme::phantom_surface_style);

        sections.push(prompt.into());
        return common::stagger_column(state.page_anim_t, sections);
    };

    // 2. Clean Selection Path Strip + Treemap Toggle (all item actions live in right-click popup)
    let sel_label = sa
        .selected_path
        .as_ref()
        .map(|(p, _)| {
            if p.chars().count() > 86 {
                format!("{}...", p.chars().take(83).collect::<String>())
            } else {
                p.clone()
            }
        })
        .unwrap_or_else(|| scan.root.path.clone());

    let action_bar = row![
        text(sel_label)
            .size(11.5)
            .font(Font::MONOSPACE)
            .color(theme::ACCENT_PHANTOM)
            .width(Length::Fill),
        text("Klik kanan item untuk aksi")
            .size(11.0)
            .color(theme::TEXT_MUTED),
        button(
            text(if sa.show_treemap {
                "Treemap: ON"
            } else {
                "Treemap: OFF"
            })
            .size(11.5)
            .font(FONT_BOLD),
        )
        .padding([5, 11])
        .style(theme::phantom_ghost_link)
        .on_press(Message::StorageToggleTreemap),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    sections.push(action_bar.into());

    if let Some(ref banner) = sa.status_banner {
        sections.push(
            text(banner)
                .size(11.8)
                .color(theme::ACCENT_PHANTOM)
                .into(),
        );
    }

    // 3. TOP SPLIT WORKSPACE (WizTree Signature: Left Tree/File View 66% | Right Extensions 34%)
    let left_pane: Element<'_, Message> = match sa.view_mode {
        StorageViewMode::Folders => build_inline_tree_pane(
            &scan.root,
            &sa.expanded_paths,
            sa.selected_path.as_ref().map(|(p, _)| p.as_str()),
        ),
        StorageViewMode::LargestFiles | StorageViewMode::FileTypes => {
            build_file_view_pane(&scan.largest_files, &sa.file_search, sa.selected_path.as_ref().map(|(p, _)| p.as_str()))
        }
    };

    let right_pane = build_extensions_pane(&scan.extensions, scan.root.bytes);

    let top_split = row![
        container(left_pane).width(Length::FillPortion(66)),
        container(right_pane).width(Length::FillPortion(34)),
    ]
    .spacing(12)
    .width(Length::Fill);

    sections.push(top_split.into());

    // 4. BOTTOM FULL-WIDTH DEEP RECURSIVE NESTED CUSHION TREEMAP (WizTree Signature!)
    if sa.show_treemap {
        sections.push(build_nested_treemap_pane(Arc::clone(scan)));
    }

    common::stagger_column(state.page_anim_t, sections)
}

// ==================== TOP-LEFT: INLINE EXPANDABLE TREE VIEW ====================

fn build_inline_tree_pane<'a>(
    root: &'a StorageNode,
    expanded: &HashSet<String>,
    selected_path: Option<&str>,
) -> Element<'a, Message> {
    let header = row![
        text("Folder")
            .size(11.2)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED)
            .width(Length::FillPortion(38)),
        text("% Parent")
            .size(11.2)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED)
            .width(Length::FillPortion(18)),
        container(text("Size").size(11.2).font(FONT_BOLD).color(theme::TEXT_MUTED))
            .width(Length::FillPortion(13))
            .align_x(Alignment::End),
        container(text("Files").size(11.2).font(FONT_BOLD).color(theme::TEXT_MUTED))
            .width(Length::FillPortion(10))
            .align_x(Alignment::End),
        container(text("Folders").size(11.2).font(FONT_BOLD).color(theme::TEXT_MUTED))
            .width(Length::FillPortion(9))
            .align_x(Alignment::End),
        container(text("Modified").size(11.2).font(FONT_BOLD).color(theme::TEXT_MUTED))
            .width(Length::FillPortion(12))
            .align_x(Alignment::End),
    ]
    .padding([6, 10])
    .width(Length::Fill);

    let mut rows = column![].spacing(1).width(Length::Fill);
    let mut rendered = 0usize;
    push_tree_rows(
        root,
        root.bytes.max(1),
        0,
        expanded,
        selected_path,
        &mut rows,
        &mut rendered,
    );

    let body = scrollable(rows)
        .height(Length::Fixed(290.0))
        .style(theme::dark_scrollable);

    container(column![header, common::divider(), body].spacing(4))
        .width(Length::Fill)
        .padding([8, 10])
        .style(theme::phantom_surface_style)
        .into()
}

fn push_tree_rows<'a>(
    node: &'a StorageNode,
    parent_bytes: u64,
    depth: usize,
    expanded: &HashSet<String>,
    selected_path: Option<&str>,
    out: &mut iced::widget::Column<'a, Message>,
    rendered: &mut usize,
) {
    const MAX_TREE_ROWS: usize = 160;
    if *rendered >= MAX_TREE_ROWS {
        return;
    }
    *rendered += 1;

    let is_expanded = node.is_dir && expanded.contains(&node.path);
    let has_children = node.is_dir && !node.children.is_empty();
    let is_selected = selected_path == Some(node.path.as_str());
    let ratio = (node.bytes as f64 / parent_bytes.max(1) as f64).clamp(0.0, 1.0) as f32;
    let pct = ratio * 100.0;

    let indent = (depth as f32) * 16.0;
    let toggle_el: Element<'a, Message> = if has_children {
        button(
            text(if is_expanded { "▾" } else { "▸" })
                .size(11.5)
                .color(theme::TEXT_MUTED),
        )
        .padding([1, 4])
        .style(theme::phantom_ghost_link)
        .on_press(Message::StorageToggleExpand(node.path.clone()))
        .into()
    } else {
        container(text("").size(1))
            .width(Length::Fixed(16.0))
            .into()
    };

    let ic = if node.is_dir {
        icons::icon(IconKind::Folder, theme::ACCENT_PHANTOM, 13.5)
    } else {
        icons::icon(IconKind::File, theme::TEXT_MUTED, 13.0)
    };

    let max_chars = 26usize.saturating_sub(depth * 2).max(12);
    let short_name: String = if node.name.chars().count() > max_chars {
        format!("{}…", node.name.chars().take(max_chars - 1).collect::<String>())
    } else {
        node.name.clone()
    };

    let name_cell = row![
        container(text("").size(1)).width(Length::Fixed(indent)),
        toggle_el,
        ic,
        text(short_name)
            .size(12.0)
            .wrapping(text::Wrapping::None)
            .font(if node.is_dir && depth <= 1 {
                FONT_BOLD
            } else {
                Font::DEFAULT
            })
            .color(if is_selected {
                theme::TEXT_PRIMARY
            } else if node.is_dir {
                Color::from_rgb(0.92, 0.92, 0.96)
            } else {
                theme::TEXT_SECONDARY
            }),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
    .width(Length::FillPortion(38));

    let pct_cell = row![
        container(common::progress_bar(ratio, theme::ACCENT_PHANTOM, 5.0)).width(Length::Fill),
        text(format!("{pct:>4.1}%"))
            .size(10.5)
            .font(Font::MONOSPACE)
            .color(theme::TEXT_MUTED)
            .width(Length::Fixed(38.0)),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::FillPortion(18));

    let row_content = row![
        name_cell,
        pct_cell,
        container(
            text(format_size_bytes(node.bytes))
                .size(11.5)
                .font(FONT_MONO_BOLD)
                .color(if pct >= 15.0 {
                    theme::ACCENT_PHANTOM
                } else {
                    theme::TEXT_PRIMARY
                }),
        )
        .width(Length::FillPortion(13))
        .align_x(Alignment::End),
        container(
            text(if node.is_dir {
                format_count(node.file_count)
            } else {
                "-".into()
            })
            .size(11.0)
            .font(Font::MONOSPACE)
            .color(theme::TEXT_MUTED),
        )
        .width(Length::FillPortion(10))
        .align_x(Alignment::End),
        container(
            text(if node.is_dir {
                format_count(node.dir_count)
            } else {
                "-".into()
            })
            .size(11.0)
            .font(Font::MONOSPACE)
            .color(theme::TEXT_MUTED),
        )
        .width(Length::FillPortion(9))
        .align_x(Alignment::End),
        container(
            text(format_date(node.modified_unix))
                .size(10.5)
                .font(Font::MONOSPACE)
                .color(theme::TEXT_MUTED),
        )
        .width(Length::FillPortion(12))
        .align_x(Alignment::End),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let row_btn = button(row_content)
        .width(Length::Fill)
        .padding([4, 6])
        .style(move |_theme, status| {
            let bg = if is_selected {
                theme::ACCENT_PHANTOM_SOFT
            } else {
                match status {
                    button::Status::Hovered => theme::BG_CARD_ELEVATED,
                    _ => Color::TRANSPARENT,
                }
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: theme::TEXT_PRIMARY,
                border: Border {
                    color: if is_selected {
                        theme::ACCENT_PHANTOM_BORDER
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if is_selected { 1.0 } else { 0.0 },
                    radius: Radius::from(7.0),
                },
                ..Default::default()
            }
        })
        .on_press(Message::StorageSelectItem {
            path: node.path.clone(),
            is_dir: node.is_dir,
        });

    let row_el = mouse_area(row_btn).on_right_press(Message::StorageOpenContextMenu {
        path: node.path.clone(),
        name: node.name.clone(),
        is_dir: node.is_dir,
        bytes: node.bytes,
    });

    *out = std::mem::replace(out, column![]).push(row_el);

    if is_expanded {
        for child in node.children.iter().take(40) {
            push_tree_rows(
                child,
                node.bytes.max(1),
                depth + 1,
                expanded,
                selected_path,
                out,
                rendered,
            );
        }
    }
}

// ==================== TOP-LEFT ALT: FILE VIEW WITH LIVE SEARCH ====================

fn build_file_view_pane<'a>(
    files: &'a [LargeFileEntry],
    search_query: &str,
    selected_path: Option<&str>,
) -> Element<'a, Message> {
    let q = search_query.trim().to_ascii_lowercase();
    let filtered: Vec<&LargeFileEntry> = files
        .iter()
        .filter(|f| {
            q.is_empty()
                || f.name.to_ascii_lowercase().contains(&q)
                || f.ext.to_ascii_lowercase().contains(&q)
                || f.path.to_ascii_lowercase().contains(&q)
        })
        .take(80)
        .collect();

    let search_bar = text_input(
        "Cari nama file atau ekstensi (.mp4, .pak, .dll, .iso)...",
        search_query,
    )
    .on_input(Message::StorageSearchFiles)
    .padding([7, 12])
    .size(12.0)
    .width(Length::Fill)
    .style(theme::dark_text_input);

    let mut rows = column![].spacing(1).width(Length::Fill);
    for f in filtered {
        let is_selected = selected_path == Some(f.path.as_str());
        let short_name: String = if f.name.chars().count() > 30 {
            format!("{}…", f.name.chars().take(29).collect::<String>())
        } else {
            f.name.clone()
        };
        let parent = std::path::Path::new(&f.path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let short_parent: String = if parent.chars().count() > 36 {
            format!("{}…", parent.chars().take(35).collect::<String>())
        } else {
            parent
        };

        let line = row![
            icons::icon(IconKind::File, theme::TEXT_MUTED, 13.0),
            column![
                text(short_name)
                    .size(12.0)
                    .font(FONT_BOLD)
                    .wrapping(text::Wrapping::None)
                    .color(theme::TEXT_PRIMARY),
                text(short_parent)
                    .size(10.5)
                    .font(Font::MONOSPACE)
                    .wrapping(text::Wrapping::None)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(1)
            .width(Length::Fill),
            text(format_size_bytes(f.bytes))
                .size(11.5)
                .font(FONT_MONO_BOLD)
                .color(theme::ACCENT_PHANTOM),
            text(format_date(f.modified_unix))
                .size(10.5)
                .font(Font::MONOSPACE)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let file_btn = button(line)
            .width(Length::Fill)
            .padding([5, 8])
            .style(move |_theme, status| button::Style {
                background: Some(Background::Color(if is_selected {
                    theme::ACCENT_PHANTOM_SOFT
                } else if matches!(status, button::Status::Hovered) {
                    theme::BG_CARD_ELEVATED
                } else {
                    Color::TRANSPARENT
                })),
                text_color: theme::TEXT_PRIMARY,
                border: Border {
                    radius: Radius::from(7.0),
                    ..Default::default()
                },
                ..Default::default()
            })
            .on_press(Message::StorageSelectItem {
                path: f.path.clone(),
                is_dir: false,
            });

        rows = rows.push(
            mouse_area(file_btn).on_right_press(Message::StorageOpenContextMenu {
                path: f.path.clone(),
                name: f.name.clone(),
                is_dir: false,
                bytes: f.bytes,
            }),
        );
    }

    let body = scrollable(rows)
        .height(Length::Fixed(254.0))
        .style(theme::dark_scrollable);

    container(column![search_bar, common::divider(), body].spacing(6))
        .width(Length::Fill)
        .padding([8, 10])
        .style(theme::phantom_surface_style)
        .into()
}

// ==================== TOP-RIGHT: SIMULTANEOUS EXTENSIONS PANEL ====================

fn build_extensions_pane(exts: &[ExtensionStat], total_bytes: u64) -> Element<'_, Message> {
    let denom = total_bytes.max(1) as f64;

    let header = row![
        text("Extension")
            .size(11.2)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED)
            .width(Length::FillPortion(36)),
        text("%")
            .size(11.2)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED)
            .width(Length::FillPortion(26)),
        container(text("Size").size(11.2).font(FONT_BOLD).color(theme::TEXT_MUTED))
            .width(Length::FillPortion(22))
            .align_x(Alignment::End),
        container(text("Files").size(11.2).font(FONT_BOLD).color(theme::TEXT_MUTED))
            .width(Length::FillPortion(16))
            .align_x(Alignment::End),
    ]
    .padding([6, 8])
    .width(Length::Fill);

    let mut rows = column![].spacing(1).width(Length::Fill);
    for (idx, stat) in exts.iter().take(32).enumerate() {
        let ratio = (stat.bytes as f64 / denom).clamp(0.0, 1.0) as f32;
        let pct = ratio * 100.0;
        let swatch = treemap_palette_color(idx, true);

        let short_ext: String = if stat.ext.chars().count() > 11 {
            format!("{}…", stat.ext.chars().take(10).collect::<String>())
        } else {
            stat.ext.clone()
        };

        let line = row![
            row![
                container(text("").size(1))
                    .width(Length::Fixed(8.0))
                    .height(Length::Fixed(8.0))
                    .style(theme::fill_bar_style(swatch)),
                text(short_ext)
                    .size(11.5)
                    .font(FONT_MONO_BOLD)
                    .wrapping(text::Wrapping::None)
                    .color(theme::TEXT_PRIMARY),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::FillPortion(36)),
            row![
                container(common::progress_bar(ratio, swatch, 5.0)).width(Length::Fill),
                text(format!("{pct:>3.0}%"))
                    .size(10.5)
                    .font(Font::MONOSPACE)
                    .color(theme::TEXT_MUTED)
                    .width(Length::Fixed(28.0)),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
            .width(Length::FillPortion(26)),
            container(
                text(format_size_bytes(stat.bytes))
                    .size(11.2)
                    .font(FONT_MONO_BOLD)
                    .color(theme::TEXT_PRIMARY),
            )
            .width(Length::FillPortion(22))
            .align_x(Alignment::End),
            container(
                text(format_count(stat.file_count))
                    .size(10.5)
                    .font(Font::MONOSPACE)
                    .color(theme::TEXT_MUTED),
            )
            .width(Length::FillPortion(16))
            .align_x(Alignment::End),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill);

        rows = rows.push(
            button(line)
                .width(Length::Fill)
                .padding([4, 6])
                .style(|_theme, status| button::Style {
                    background: Some(Background::Color(match status {
                        button::Status::Hovered => theme::BG_CARD_ELEVATED,
                        _ => Color::TRANSPARENT,
                    })),
                    text_color: theme::TEXT_PRIMARY,
                    border: Border {
                        radius: Radius::from(6.0),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .on_press(Message::StorageFilterByExt(stat.ext.clone())),
        );
    }

    let body = scrollable(rows)
        .height(Length::Fixed(290.0))
        .style(theme::dark_scrollable);

    container(column![header, common::divider(), body].spacing(4))
        .width(Length::Fill)
        .padding([8, 10])
        .style(theme::phantom_surface_style)
        .into()
}

// ==================== BOTTOM FULL-WIDTH: DEEP NESTED CUSHION TREEMAP ====================

#[derive(Clone)]
struct NestedCell {
    name: String,
    path: String,
    is_dir: bool,
    bytes: u64,
    pct: f32,
    rect: Rectangle,
    color_idx: usize,
    depth: usize,
}

struct NestedTreemapCanvas {
    scan: Arc<StorageScanResult>,
}

fn build_nested_treemap_pane(scan: Arc<StorageScanResult>) -> Element<'static, Message> {
    let map = Canvas::new(NestedTreemapCanvas { scan })
        .width(Length::Fill)
        .height(Length::Fixed(250.0));

    container(map)
        .width(Length::Fill)
        .padding(6)
        .style(theme::phantom_surface_style)
        .into()
}

impl canvas::Program<Message> for NestedTreemapCanvas {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let is_right = match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => false,
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => true,
            _ => return None,
        };
        let pos = cursor.position_in(bounds)?;
        let mut cells = Vec::new();
        layout_nested_treemap(
            &self.scan.root,
            self.scan.root.bytes.max(1),
            Rectangle::new(Point::ORIGIN, bounds.size()),
            0,
            0,
            &mut cells,
        );
        // Hit-test deepest leaf cell first
        for cell in cells.iter().rev() {
            if cell.rect.contains(pos) {
                let msg = if is_right {
                    Message::StorageOpenContextMenu {
                        path: cell.path.clone(),
                        name: cell.name.clone(),
                        is_dir: cell.is_dir,
                        bytes: cell.bytes,
                    }
                } else {
                    Message::StorageSelectItem {
                        path: cell.path.clone(),
                        is_dir: cell.is_dir,
                    }
                };
                return Some(canvas::Action::publish(msg).and_capture());
            }
        }
        None
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), Fill::from(Color::BLACK));

        let mut cells = Vec::with_capacity(256);
        layout_nested_treemap(
            &self.scan.root,
            self.scan.root.bytes.max(1),
            Rectangle::new(Point::ORIGIN, bounds.size()),
            0,
            0,
            &mut cells,
        );

        let hover_pos = cursor.position_in(bounds);
        let mut hovered: Option<&NestedCell> = None;
        if let Some(p) = hover_pos {
            hovered = cells.iter().rev().find(|c| c.rect.contains(p));
        }

        for cell in &cells {
            let is_hov = hovered.is_some_and(|h| h.path == cell.path);
            let base = treemap_palette_color(cell.color_idx, cell.is_dir);
            let shade = if cell.depth >= 2 { 0.86 } else { 1.0 };
            let fill_col = if is_hov {
                theme::ACCENT_PHANTOM
            } else {
                Color::from_rgb(base.r * shade, base.g * shade, base.b * shade)
            };

            let r = cell.rect;
            if r.width < 2.0 || r.height < 2.0 {
                continue;
            }

            let origin = Point::new(r.x + 0.6, r.y + 0.6);
            let size = Size::new((r.width - 1.2).max(0.5), (r.height - 1.2).max(0.5));

            // Base cushion fill
            frame.fill_rectangle(origin, size, Fill::from(fill_col));

            // Subtle WizTree-style 3D cushion bevel (top-left bright hairline, bottom-right dark edge)
            if size.width >= 6.0 && size.height >= 6.0 && !is_hov {
                frame.stroke(
                    &Path::line(
                        Point::new(origin.x + 0.5, origin.y + 0.5),
                        Point::new(origin.x + size.width - 0.5, origin.y + 0.5),
                    ),
                    Stroke::default()
                        .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.16))
                        .with_width(1.0),
                );
                frame.stroke(
                    &Path::line(
                        Point::new(origin.x + 0.5, origin.y + 0.5),
                        Point::new(origin.x + 0.5, origin.y + size.height - 0.5),
                    ),
                    Stroke::default()
                        .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))
                        .with_width(1.0),
                );
            }

            // Crisp dark separator
            frame.stroke(
                &Path::rectangle(origin, size),
                Stroke::default()
                    .with_color(if is_hov {
                        theme::TEXT_PRIMARY
                    } else {
                        Color::from_rgba(0.0, 0.0, 0.0, 0.72)
                    })
                    .with_width(if is_hov { 1.5 } else { 0.8 }),
            );

            // Crisp block label when block is large enough
            if size.width >= 58.0 && size.height >= 20.0 {
                let max_ch = ((size.width - 8.0) / 6.3).floor().max(4.0) as usize;
                let lbl: String = if cell.name.chars().count() > max_ch {
                    format!(
                        "{}…",
                        cell.name.chars().take(max_ch - 1).collect::<String>()
                    )
                } else {
                    cell.name.clone()
                };
                frame.fill_text(Text {
                    content: lbl,
                    position: Point::new(origin.x + 4.0, origin.y + 3.0),
                    color: if is_hov {
                        theme::TEXT_ON_ACCENT
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.90)
                    },
                    size: iced::Pixels(10.0),
                    font: if cell.depth <= 1 { FONT_BOLD } else { Font::DEFAULT },
                    ..Text::default()
                });
                if size.height >= 34.0 {
                    frame.fill_text(Text {
                        content: format_size_bytes(cell.bytes),
                        position: Point::new(origin.x + 4.0, origin.y + 15.0),
                        color: if is_hov {
                            theme::TEXT_ON_ACCENT
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.65)
                        },
                        size: iced::Pixels(9.5),
                        font: Font::MONOSPACE,
                        ..Text::default()
                    });
                }
            }
        }

        // Hover path + size HUD pill
        if let Some(h) = hovered {
            let short_p: String = if h.path.chars().count() > 74 {
                format!("…{}", h.path.chars().rev().take(72).collect::<String>().chars().rev().collect::<String>())
            } else {
                h.path.clone()
            };
            let tip = format!(
                "{short_p}  •  {} ({:.1}%)",
                format_size_bytes(h.bytes),
                h.pct
            );
            let pw = (tip.len() as f32 * 6.5 + 18.0).min(bounds.width - 12.0);
            let ph = 22.0;
            let px = 6.0;
            let py = (bounds.height - ph - 6.0).max(4.0);
            frame.fill_rectangle(
                Point::new(px, py),
                Size::new(pw, ph),
                Fill::from(Color::from_rgba(0.03, 0.03, 0.05, 0.94)),
            );
            frame.stroke(
                &Path::rectangle(Point::new(px, py), Size::new(pw, ph)),
                Stroke::default()
                    .with_color(theme::ACCENT_PHANTOM_BORDER)
                    .with_width(1.0),
            );
            frame.fill_text(Text {
                content: tip,
                position: Point::new(px + 9.0, py + 4.5),
                color: theme::TEXT_PRIMARY,
                size: iced::Pixels(10.8),
                font: Font::MONOSPACE,
                ..Text::default()
            });
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Recursively subdivides a StorageNode up to 3 levels deep for WizTree-grade nested density.
fn layout_nested_treemap(
    node: &StorageNode,
    root_total: u64,
    area: Rectangle,
    depth: usize,
    base_color_idx: usize,
    out: &mut Vec<NestedCell>,
) {
    if area.width < 4.0 || area.height < 4.0 {
        return;
    }
    let children: Vec<&StorageNode> = node
        .children
        .iter()
        .filter(|c| c.bytes > 0)
        .take(if depth == 0 { 18 } else { 14 })
        .collect();

    if children.is_empty() {
        return;
    }

    let total: u64 = children.iter().map(|c| c.bytes).sum();
    if total == 0 {
        return;
    }

    let mut rects = Vec::with_capacity(children.len());
    partition_nodes(&children, total, area, &mut rects);

    for (idx, (child, rect)) in rects.into_iter().enumerate() {
        let color_idx = if depth == 0 { idx } else { base_color_idx };
        let pct = (child.bytes as f64 / root_total.max(1) as f64 * 100.0) as f32;

        // If this is a large directory with cached children and depth < 2, subdivide it recursively!
        let can_subdivide = depth < 2
            && child.is_dir
            && !child.children.is_empty()
            && rect.width >= 36.0
            && rect.height >= 30.0;

        if can_subdivide {
            // Reserve a tiny 14px header strip at top of the folder group when tall enough
            let header_h = if rect.height >= 48.0 { 14.0 } else { 0.0 };
            if header_h > 0.0 {
                out.push(NestedCell {
                    name: format!("{}\\", child.name),
                    path: child.path.clone(),
                    is_dir: true,
                    bytes: child.bytes,
                    pct,
                    rect: Rectangle::new(
                        Point::new(rect.x, rect.y),
                        Size::new(rect.width, header_h),
                    ),
                    color_idx,
                    depth,
                });
            }
            let inner = Rectangle::new(
                Point::new(rect.x + 1.0, rect.y + header_h + 1.0),
                Size::new(
                    (rect.width - 2.0).max(1.0),
                    (rect.height - header_h - 2.0).max(1.0),
                ),
            );
            layout_nested_treemap(child, root_total, inner, depth + 1, color_idx, out);
        } else {
            out.push(NestedCell {
                name: child.name.clone(),
                path: child.path.clone(),
                is_dir: child.is_dir,
                bytes: child.bytes,
                pct,
                rect,
                color_idx,
                depth,
            });
        }
    }
}

fn partition_nodes<'a>(
    items: &[&'a StorageNode],
    total: u64,
    area: Rectangle,
    out: &mut Vec<(&'a StorageNode, Rectangle)>,
) {
    if items.is_empty() || total == 0 || area.width < 2.0 || area.height < 2.0 {
        return;
    }
    if items.len() == 1 {
        out.push((items[0], area));
        return;
    }
    let half = total / 2;
    let mut split = 1usize;
    let mut left_sum = items[0].bytes;
    while split < items.len() - 1 && left_sum + items[split].bytes <= half {
        left_sum += items[split].bytes;
        split += 1;
    }
    let right_sum = total.saturating_sub(left_sum);
    let frac = (left_sum as f64 / total as f64).clamp(0.02, 0.98) as f32;

    let (r1, r2) = if area.width >= area.height {
        let w1 = area.width * frac;
        (
            Rectangle::new(Point::new(area.x, area.y), Size::new(w1, area.height)),
            Rectangle::new(
                Point::new(area.x + w1, area.y),
                Size::new(area.width - w1, area.height),
            ),
        )
    } else {
        let h1 = area.height * frac;
        (
            Rectangle::new(Point::new(area.x, area.y), Size::new(area.width, h1)),
            Rectangle::new(
                Point::new(area.x, area.y + h1),
                Size::new(area.width, area.height - h1),
            ),
        )
    };

    partition_nodes(&items[..split], left_sum, r1, out);
    partition_nodes(&items[split..], right_sum, r2, out);
}

/// Distinct dark-mode calibrated palette per top-level folder group (clearly different hues
/// across adjacent groups, rich & readable on #000000 without harsh neon glare).
fn treemap_palette_color(idx: usize, is_dir: bool) -> Color {
    const PALETTE: [(f32, f32, f32); 10] = [
        (0.46, 0.38, 0.78), // Phantom Violet
        (0.16, 0.48, 0.46), // Emerald Teal
        (0.68, 0.46, 0.18), // Warm Amber Gold
        (0.22, 0.42, 0.70), // Cobalt Blue
        (0.64, 0.24, 0.36), // Crimson Rose
        (0.36, 0.54, 0.24), // Forest Olive
        (0.66, 0.34, 0.24), // Burnt Coral
        (0.56, 0.28, 0.62), // Royal Orchid
        (0.20, 0.50, 0.62), // Ocean Cyan
        (0.50, 0.44, 0.30), // Warm Bronze
    ];
    let (r, g, b) = PALETTE[idx % PALETTE.len()];
    if is_dir {
        Color::from_rgb(r, g, b)
    } else {
        Color::from_rgb(r * 0.80, g * 0.80, b * 0.82)
    }
}

/// Overlay for Storage Analyzer: renders either the Delete Confirmation modal or Right-Click popup.
pub fn overlay(state: &UiState) -> Option<Element<'_, Message>> {
    let sa = &state.storage_analyzer;

    // Priority 1: Delete Confirmation Modal ("Apa Anda yakin?")
    if let Some(ref confirm) = sa.delete_confirm {
        let kind_lbl = if confirm.is_dir { "folder" } else { "file" };
        let short_path: String = if confirm.path.chars().count() > 64 {
            format!("{}...", confirm.path.chars().take(61).collect::<String>())
        } else {
            confirm.path.clone()
        };

        let dialog = container(
            column![
                text("Hapus ke Recycle Bin?")
                    .size(17.0)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
                text(format!(
                    "Apa Anda yakin ingin memindahkan {kind_lbl} ini ke Recycle Bin?"
                ))
                .size(13.0)
                .color(theme::TEXT_SECONDARY),
                container(
                    column![
                        row![
                            text(&confirm.name)
                                .size(13.0)
                                .font(FONT_BOLD)
                                .color(theme::TEXT_PRIMARY)
                                .width(Length::Fill),
                            text(format_size_bytes(confirm.bytes))
                                .size(12.5)
                                .font(FONT_MONO_BOLD)
                                .color(theme::ACCENT_PHANTOM),
                        ]
                        .align_y(Alignment::Center),
                        text(short_path)
                            .size(11.0)
                            .font(Font::MONOSPACE)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(4),
                )
                .width(Length::Fill)
                .padding([12, 14])
                .style(theme::inset_box_style),
                row![
                    space::horizontal(),
                    button(text("Batal").size(12.5).font(FONT_BOLD))
                        .padding([10, 20])
                        .style(theme::phantom_pill_secondary_button)
                        .on_press(Message::StorageCancelDelete),
                    button(text("Ya, Hapus").size(12.5).font(FONT_BOLD))
                        .padding([10, 22])
                        .style(|_theme, status| {
                            let bg = match status {
                                button::Status::Hovered | button::Status::Pressed => {
                                    Color::from_rgb(0.88, 0.20, 0.30)
                                }
                                _ => theme::ACCENT_RED,
                            };
                            button::Style {
                                background: Some(Background::Color(bg)),
                                text_color: theme::TEXT_PRIMARY,
                                border: Border {
                                    radius: Radius::from(999.0),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        })
                        .on_press(Message::StorageConfirmDelete),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        )
        .width(Length::Fixed(440.0))
        .padding([22, 24])
        .style(|_theme: &Theme| container::Style {
            background: Some(Background::Color(theme::BG_CARD)),
            border: Border {
                color: theme::BORDER_SUBTLE,
                width: 1.0,
                radius: Radius::from(20.0),
            },
            ..Default::default()
        });

        let scrim = opaque(
            container(dialog)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_theme: &Theme| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.72))),
                    ..Default::default()
                }),
        );
        return Some(scrim);
    }

    // Priority 2: Right-Click Context Menu
    let menu = sa.context_menu.as_ref()?;
    let can_delete = !is_protected_storage_path(&menu.path);
    let title: String = if menu.name.chars().count() > 24 {
        format!("{}…", menu.name.chars().take(23).collect::<String>())
    } else {
        menu.name.clone()
    };

    let items = column![
        container(
            row![
                text(title)
                    .size(11.5)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_MUTED)
                    .width(Length::Fill),
                text(format_size_bytes(menu.bytes))
                    .size(11.0)
                    .font(Font::MONOSPACE)
                    .color(theme::ACCENT_PHANTOM),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([6, 12]),
        common::divider(),
        ctx_btn(
            "Buka di Explorer",
            true,
            false,
            Message::StorageOpenInExplorer {
                path: menu.path.clone(),
                is_dir: menu.is_dir,
            },
        ),
        ctx_btn(
            "Salin Path",
            true,
            false,
            Message::StorageCopyPath(menu.path.clone()),
        ),
        common::divider(),
        ctx_btn(
            "Hapus ke Recycle Bin",
            can_delete,
            true,
            Message::StorageRequestDeleteConfirm,
        ),
    ]
    .spacing(2)
    .width(Length::Fixed(224.0));

    let card = container(items)
        .padding([6, 6])
        .style(|_theme: &Theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.085, 0.085, 0.105))),
            border: Border {
                color: theme::BORDER_SUBTLE,
                width: 1.0,
                radius: Radius::from(14.0),
            },
            ..Default::default()
        });

    let win = state.task_manager.window_size;
    let x = menu.x.clamp(8.0, (win.width - 240.0).max(8.0));
    let y = menu.y.clamp(8.0, (win.height - 190.0).max(8.0));

    let backdrop = mouse_area(
        container(text("").size(1))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Message::StorageCloseContextMenu)
    .on_right_press(Message::StorageCloseContextMenu);

    let positioned = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: y,
            left: x,
            right: 0.0,
            bottom: 0.0,
        });

    Some(
        stack![backdrop, positioned]
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    )
}

fn ctx_btn<'a>(
    label: &'a str,
    enabled: bool,
    danger: bool,
    on_press: Message,
) -> Element<'a, Message> {
    let txt_col = if !enabled {
        Color {
            a: 0.40,
            ..theme::TEXT_PRIMARY
        }
    } else if danger {
        theme::ACCENT_RED
    } else {
        theme::TEXT_PRIMARY
    };

    button(text(label).size(12.5).color(txt_col))
        .width(Length::Fill)
        .padding([8, 12])
        .style(move |_theme, status| {
            let bg = if !enabled {
                Color::TRANSPARENT
            } else {
                match status {
                    button::Status::Hovered | button::Status::Pressed => theme::BG_CARD_ELEVATED,
                    _ => Color::TRANSPARENT,
                }
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: txt_col,
                border: Border {
                    radius: Radius::from(9.0),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press_maybe(enabled.then_some(on_press))
        .into()
}

fn is_protected_storage_path(path: &str) -> bool {
    let trimmed = path.trim().trim_end_matches(['\\', '/']);
    if trimmed.len() <= 3 {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        r"c:\windows"
            | r"c:\program files"
            | r"c:\program files (x86)"
            | r"c:\users"
            | r"c:\programdata"
    )
}

fn format_date(unix: i64) -> String {
    if unix <= 0 {
        return "-".into();
    }
    Local
        .timestamp_opt(unix, 0)
        .single()
        .map(|dt| dt.format("%d/%m/%y").to_string())
        .unwrap_or_else(|| "-".into())
}

fn format_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
