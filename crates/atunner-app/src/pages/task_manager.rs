//! Page 1b: Native Rust Task Manager — Windows 11 Task Manager layout × Phantom Pitch-Black (#000000).
//! Grouped processes with native app icons, sortable columns with live totals, intensity heatmap,
//! and right-click context menu (End task, Efficiency mode, Go to file, Copy PID).

use std::collections::BTreeMap;

use atunner_sys_win::process_win::{is_protected_process, ProcessEntry};
use iced::border::Radius;
use iced::widget::{
    button, column, container, image, mouse_area, row, space, stack, text, text_input, toggler,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Font, Length, Padding, Theme};

use crate::pages::common::{self, FONT_BOLD, FONT_MONO_BOLD};
use crate::state::{Message, TaskManagerTab, TaskSortColumn, UiState};
use crate::theme;
use crate::widgets::icons::{self, IconKind};

struct ProcessGroup<'a> {
    exe_key: String,
    display_name: String,
    exe_path: Option<String>,
    cpu_pct: f32,
    memory_mb: f64,
    disk_mbs: f64,
    any_eco: bool,
    children: Vec<&'a ProcessEntry>,
}

pub fn view(state: &UiState) -> Element<'_, Message> {
    match state.task_manager.active_tab {
        TaskManagerTab::Processes => view_processes_tab(state),
        TaskManagerTab::StartupApps => view_startup_apps_tab(state),
    }
}

fn tab_switcher(active: TaskManagerTab) -> Element<'static, Message> {
    let tab_btn = |label: &'static str, tab: TaskManagerTab| {
        let is_active = active == tab;
        button(
            text(label)
                .size(12.5)
                .font(if is_active { FONT_BOLD } else { Font::DEFAULT }),
        )
        .padding([8, 16])
        .style(move |_theme, status| {
            let (bg, txt) = if is_active {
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
                    color: if is_active {
                        theme::BORDER_SUBTLE
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if is_active { 1.0 } else { 0.0 },
                    radius: Radius::from(10.0),
                },
                ..Default::default()
            }
        })
        .on_press(Message::TaskManagerSelectTab(tab))
    };

    container(
        row![
            tab_btn("Processes", TaskManagerTab::Processes),
            tab_btn("Startup apps", TaskManagerTab::StartupApps),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding(4)
    .style(|_theme: &Theme| container::Style {
        background: Some(Background::Color(theme::BG_INPUT)),
        border: Border {
            color: theme::BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(13.0),
        },
        ..Default::default()
    })
    .into()
}

fn view_startup_apps_tab(state: &UiState) -> Element<'_, Message> {
    let tm = &state.task_manager;
    let sa = &state.startup_apps;

    let header = row![
        text("Startup apps")
            .size(common::PAGE_TITLE_SIZE)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        tab_switcher(TaskManagerTab::StartupApps),
        space::horizontal(),
        text_input("Cari aplikasi startup...", &tm.startup_search)
            .on_input(Message::StartupAppsSearch)
            .padding([10, 14])
            .size(12.5)
            .width(Length::Fixed(240.0))
            .style(theme::dark_text_input),
        button(
            text(if sa.loading { "Memuat..." } else { "Segarkan" })
                .size(12.0)
                .font(FONT_BOLD),
        )
        .padding([10, 16])
        .style(theme::phantom_pill_secondary_button)
        .on_press_maybe((!sa.loading).then_some(Message::RefreshStartupApps)),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let mut sections: Vec<Element<'_, Message>> = vec![header.into()];

    if let Some(ref banner) = sa.status_banner {
        sections.push(
            text(banner)
                .size(12.0)
                .color(theme::ACCENT_PHANTOM)
                .into(),
        );
    }

    let query = tm.startup_search.trim().to_ascii_lowercase();
    let filtered: Vec<(usize, &atunner_sys_win::startup_win::StartupAppEntry)> = sa
        .apps
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            query.is_empty()
                || a.name.to_ascii_lowercase().contains(&query)
                || a.command.to_ascii_lowercase().contains(&query)
        })
        .collect();

    let enabled_count = sa.apps.iter().filter(|a| a.enabled).count();
    let disabled_count = sa.apps.len().saturating_sub(enabled_count);

    // Task Manager-style Column Header with big live totals
    let col_header = row![
        column![
            text(format!("{} apps", filtered.len()))
                .size(18.0)
                .font(FONT_MONO_BOLD)
                .color(theme::TEXT_PRIMARY),
            text("Name").size(11.5).color(theme::TEXT_MUTED),
        ]
        .spacing(2)
        .width(Length::FillPortion(34)),
        column![
            text(format!("{enabled_count} aktif"))
                .size(18.0)
                .font(FONT_MONO_BOLD)
                .color(theme::ACCENT_PHANTOM),
            text("Status").size(11.5).color(theme::TEXT_MUTED),
        ]
        .spacing(2)
        .width(Length::FillPortion(18)),
        column![
            text(format!("{disabled_count} nonaktif"))
                .size(18.0)
                .font(FONT_MONO_BOLD)
                .color(theme::TEXT_SECONDARY),
            text("Scope").size(11.5).color(theme::TEXT_MUTED),
        ]
        .spacing(2)
        .width(Length::FillPortion(14)),
        container(text("Lokasi Folder").size(11.5).color(theme::TEXT_MUTED))
            .width(Length::FillPortion(34))
            .align_y(Alignment::End),
    ]
    .padding([10, 12])
    .align_y(Alignment::End)
    .width(Length::Fill);

    let mut rows_col = column![col_header, common::divider()]
        .spacing(2)
        .width(Length::Fill);

    if filtered.is_empty() {
        rows_col = rows_col.push(
            container(
                text(if sa.loading {
                    "Memindai daftar aplikasi startup Windows..."
                } else {
                    "Tidak ada aplikasi startup yang cocok."
                })
                .size(12.5)
                .color(theme::TEXT_MUTED),
            )
            .width(Length::Fill)
            .padding([24, 16]),
        );
    } else {
        for (orig_idx, app) in filtered {
            let exe_path = extract_exe_from_command(&app.command);
            let icon_el = app_icon_widget(&tm.icon_cache, exe_path.as_deref());

            // Prevent long registry names from colliding with the Status column
            let short_name: String = if app.name.chars().count() > 26 {
                format!("{}...", app.name.chars().take(24).collect::<String>())
            } else {
                app.name.clone()
            };

            // Resolve parent folder path & format cleanly as single-line shortened path
            let folder_path = exe_path
                .as_deref()
                .and_then(|p| std::path::Path::new(p).parent())
                .map(|p| p.to_string_lossy().to_string());
            let folder_exists = folder_path
                .as_deref()
                .is_some_and(|f| std::path::Path::new(f).is_dir());

            let short_folder = folder_path
                .as_deref()
                .map(shorten_folder_display)
                .unwrap_or_else(|| "-".into());

            let folder_btn = button(
                text(short_folder)
                    .size(11.5)
                    .font(Font::MONOSPACE)
                    .wrapping(text::Wrapping::None)
                    .color(if folder_exists {
                        theme::TEXT_SECONDARY
                    } else {
                        Color {
                            a: 0.40,
                            ..theme::TEXT_MUTED
                        }
                    }),
            )
            .padding([5, 10])
            .style(move |_theme, status| {
                let (bg, txt) = if !folder_exists {
                    (
                        Color::TRANSPARENT,
                        Color {
                            a: 0.40,
                            ..theme::TEXT_MUTED
                        },
                    )
                } else {
                    match status {
                        button::Status::Hovered | button::Status::Pressed => {
                            (theme::BG_CARD_ELEVATED, theme::ACCENT_PHANTOM)
                        }
                        _ => (Color::TRANSPARENT, theme::TEXT_SECONDARY),
                    }
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: txt,
                    border: Border {
                        radius: Radius::from(8.0),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press_maybe(
                folder_exists
                    .then(|| folder_path.clone().map(Message::StartupAppOpenFolder))
                    .flatten(),
            );

            let row_line = row![
                row![
                    icon_el,
                    text(short_name)
                        .size(12.5)
                        .wrapping(text::Wrapping::None)
                        .font(if app.enabled { FONT_BOLD } else { Font::DEFAULT })
                        .color(if app.enabled {
                            theme::TEXT_PRIMARY
                        } else {
                            theme::TEXT_SECONDARY
                        }),
                ]
                .spacing(9)
                .align_y(Alignment::Center)
                .width(Length::FillPortion(34)),
                row![
                    toggler(app.enabled)
                        .on_toggle(move |v| Message::ToggleStartupApp(orig_idx, v))
                        .size(18.0)
                        .style(theme::dark_toggler),
                    text(if app.enabled { "Enabled" } else { "Disabled" })
                        .size(11.5)
                        .font(FONT_BOLD)
                        .color(if app.enabled {
                            theme::ACCENT_PHANTOM
                        } else {
                            theme::TEXT_MUTED
                        }),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::FillPortion(18)),
                container(
                    text(app.scope.label())
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                )
                .width(Length::FillPortion(14)),
                container(folder_btn)
                    .width(Length::FillPortion(34))
                    .clip(true),
            ]
            .padding([7, 12])
            .align_y(Alignment::Center)
            .width(Length::Fill);

            rows_col = rows_col.push(row_line);
        }
    }

    let table_surface = container(rows_col)
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::phantom_surface_style);

    sections.push(table_surface.into());
    common::stagger_column(state.page_anim_t, sections)
}

fn shorten_folder_display(folder: &str) -> String {
    let trimmed = folder.trim();
    if trimmed.chars().count() <= 30 {
        return trimmed.to_string();
    }
    let parts: Vec<&str> = trimmed.split(['\\', '/']).filter(|s| !s.is_empty()).collect();
    if parts.len() >= 3 {
        let head = parts[0];
        let tail = parts[parts.len() - 1];
        let combined = format!("{head}\\...\\{tail}");
        if combined.chars().count() <= 32 {
            return combined;
        }
    }
    format!("{}...", trimmed.chars().take(27).collect::<String>())
}

pub fn extract_exe_from_command(cmd: &str) -> Option<String> {
    let t = cmd.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(rest) = t.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return Some(rest[..end].to_string());
        }
    }
    let lower = t.to_ascii_lowercase();
    if let Some(idx) = lower.find(".exe") {
        return Some(t[..idx + 4].to_string());
    }
    t.split_whitespace().next().map(ToString::to_string)
}

fn view_processes_tab(state: &UiState) -> Element<'_, Message> {
    let tm = &state.task_manager;

    // 1. Clean Header Row: Title + Tabs + Search (all actions live in the right-click context menu)
    let header = row![
        text("Processes")
            .size(common::PAGE_TITLE_SIZE)
            .font(FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        tab_switcher(TaskManagerTab::Processes),
        space::horizontal(),
        text_input("Cari nama proses atau PID...", &tm.search_query)
            .on_input(Message::TaskManagerSearch)
            .padding([10, 14])
            .size(12.5)
            .width(Length::Fixed(270.0))
            .style(theme::dark_text_input),
    ]
    .spacing(14)
    .align_y(Alignment::Center);

    let mut sections: Vec<Element<'_, Message>> = vec![header.into()];

    // Optional feedback line (only when user performed an action)
    if let Some(ref banner) = tm.status_banner {
        sections.push(
            text(banner)
                .size(12.0)
                .color(theme::ACCENT_PHANTOM)
                .into(),
        );
    }

    // 2. Group & Filter Processes (Windows 11 Task Manager grouping)
    let query = tm.search_query.trim().to_ascii_lowercase();
    let mut grouped: BTreeMap<String, ProcessGroup<'_>> = BTreeMap::new();

    for proc in &tm.processes {
        if !query.is_empty() {
            let pid_str = proc.pid.to_string();
            if !proc.exe_key.contains(&query) && !pid_str.contains(&query) {
                continue;
            }
        }
        let entry = grouped
            .entry(proc.exe_key.clone())
            .or_insert_with(|| ProcessGroup {
                exe_key: proc.exe_key.clone(),
                display_name: proc.name.clone(),
                exe_path: proc.exe_path.clone(),
                cpu_pct: 0.0,
                memory_mb: 0.0,
                disk_mbs: 0.0,
                any_eco: false,
                children: Vec::new(),
            });
        if entry.exe_path.is_none() && proc.exe_path.is_some() {
            entry.exe_path = proc.exe_path.clone();
        }
        entry.cpu_pct += proc.cpu_pct;
        entry.memory_mb += proc.memory_mb;
        entry.disk_mbs += proc.disk_mbs;
        entry.any_eco |= proc.efficiency_mode;
        entry.children.push(proc);
    }

    let mut groups: Vec<ProcessGroup<'_>> = grouped.into_values().collect();
    for g in &mut groups {
        g.children.sort_by(|a, b| {
            b.memory_mb
                .partial_cmp(&a.memory_mb)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    groups.sort_by(|a, b| {
        let ord = match tm.sort_col {
            TaskSortColumn::Name => a.exe_key.cmp(&b.exe_key),
            TaskSortColumn::Cpu => a
                .cpu_pct
                .partial_cmp(&b.cpu_pct)
                .unwrap_or(std::cmp::Ordering::Equal),
            TaskSortColumn::Memory => a
                .memory_mb
                .partial_cmp(&b.memory_mb)
                .unwrap_or(std::cmp::Ordering::Equal),
            TaskSortColumn::Disk => a
                .disk_mbs
                .partial_cmp(&b.disk_mbs)
                .unwrap_or(std::cmp::Ordering::Equal),
        };
        if tm.sort_desc {
            ord.reverse()
        } else {
            ord
        }
    });

    // 3. Sortable Task Manager Column Header with Big Live Totals (CPU % | Memory % | Disk MB/s)
    let total_cpu = state.telemetry.load_percent;
    let total_ram = state.telemetry.memory.load_percent;
    let total_disk = tm.total_disk_mbs;

    let col_header = row![
        header_btn(
            "Name",
            format!("{} apps", groups.len()),
            TaskSortColumn::Name,
            tm.sort_col,
            tm.sort_desc,
            Length::FillPortion(38),
            Alignment::Start,
        ),
        container(text("Status").size(11.5).color(theme::TEXT_MUTED))
            .width(Length::FillPortion(14))
            .padding([10, 10])
            .align_y(Alignment::End),
        header_btn(
            "CPU",
            format!("{total_cpu:.0}%"),
            TaskSortColumn::Cpu,
            tm.sort_col,
            tm.sort_desc,
            Length::FillPortion(14),
            Alignment::End,
        ),
        header_btn(
            "Memory",
            format!("{total_ram}%"),
            TaskSortColumn::Memory,
            tm.sort_col,
            tm.sort_desc,
            Length::FillPortion(18),
            Alignment::End,
        ),
        header_btn(
            "Disk",
            format!("{total_disk:.1} MB/s"),
            TaskSortColumn::Disk,
            tm.sort_col,
            tm.sort_desc,
            Length::FillPortion(16),
            Alignment::End,
        ),
    ]
    .width(Length::Fill)
    .align_y(Alignment::End);

    // 4. Process Rows (cap at 80 visible groups for buttery 60fps Iced rendering)
    let mut rows_col = column![col_header, common::divider()]
        .spacing(2)
        .width(Length::Fill);

    if groups.is_empty() {
        rows_col = rows_col.push(
            container(
                text(if tm.processes.is_empty() {
                    "Memuat daftar proses Windows..."
                } else {
                    "Tidak ada proses yang cocok dengan pencarian."
                })
                .size(12.5)
                .color(theme::TEXT_MUTED),
            )
            .width(Length::Fill)
            .padding([24, 16]),
        );
    } else {
        for group in groups.into_iter().take(80) {
            let count = group.children.len();
            let is_expanded = count > 1 && tm.expanded_groups.contains(&group.exe_key);
            let is_selected = tm.selected_key.as_deref() == Some(group.exe_key.as_str())
                && tm.selected_pid.is_none();

            let label = if count > 1 {
                format!("{} ({})", group.display_name, count)
            } else {
                group.display_name.clone()
            };

            let status_txt = if group.any_eco { "Efficiency" } else { "" };

            let expand_el: Element<'_, Message> = if count > 1 {
                button(
                    text(if is_expanded { "▾" } else { "▸" })
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                )
                .padding([2, 6])
                .style(theme::phantom_ghost_link)
                .on_press(Message::TaskManagerToggleExpand(group.exe_key.clone()))
                .into()
            } else {
                container(text("").size(1))
                    .width(Length::Fixed(22.0))
                    .into()
            };

            let icon_el = app_icon_widget(&tm.icon_cache, group.exe_path.as_deref());

            let row_el = process_row(
                expand_el,
                icon_el,
                label,
                status_txt,
                group.cpu_pct,
                group.memory_mb,
                group.disk_mbs,
                is_selected,
                Message::TaskManagerSelectGroup(group.exe_key.clone()),
                Message::TaskManagerOpenContextMenu {
                    exe_key: group.exe_key.clone(),
                    pid: None,
                },
            );
            rows_col = rows_col.push(row_el);

            if is_expanded {
                for child in group.children.iter().take(18) {
                    let child_sel = tm.selected_pid == Some(child.pid);
                    let child_icon = app_icon_widget(&tm.icon_cache, child.exe_path.as_deref());
                    let child_row = process_row(
                        container(text("").size(1))
                            .width(Length::Fixed(34.0))
                            .into(),
                        child_icon,
                        format!("{}  (PID {})", child.name, child.pid),
                        if child.efficiency_mode {
                            "Efficiency"
                        } else {
                            ""
                        },
                        child.cpu_pct,
                        child.memory_mb,
                        child.disk_mbs,
                        child_sel,
                        Message::TaskManagerSelectPid(group.exe_key.clone(), child.pid),
                        Message::TaskManagerOpenContextMenu {
                            exe_key: group.exe_key.clone(),
                            pid: Some(child.pid),
                        },
                    );
                    rows_col = rows_col.push(child_row);
                }
            }
        }
    }

    let table_surface = container(rows_col)
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::phantom_surface_style);

    sections.push(table_surface.into());
    common::stagger_column(state.page_anim_t, sections)
}

/// Floating right-click context menu overlay (rendered on top of the app shell when active).
pub fn context_menu_overlay(state: &UiState) -> Option<Element<'_, Message>> {
    let tm = &state.task_manager;
    let menu = tm.context_menu.as_ref()?;

    // Resolve matching process(es)
    let matching: Vec<&ProcessEntry> = if let Some(pid) = menu.pid {
        tm.processes.iter().filter(|p| p.pid == pid).collect()
    } else {
        tm.processes
            .iter()
            .filter(|p| p.exe_key == menu.exe_key)
            .collect()
    };

    let primary = matching.first().copied();
    let title = match (primary, menu.pid) {
        (Some(p), Some(pid)) => format!("{} (PID {pid})", p.name),
        (Some(p), None) if matching.len() > 1 => format!("{} ({})", p.name, matching.len()),
        (Some(p), None) => p.name.clone(),
        _ => menu.exe_key.clone(),
    };

    let any_protected = matching.is_empty()
        || matching
            .iter()
            .any(|p| is_protected_process(p.pid, &p.exe_key));
    let can_control = !any_protected;

    let currently_eco = !matching.is_empty() && matching.iter().all(|p| p.efficiency_mode);
    let has_exe_path = matching
        .iter()
        .find_map(|p| p.exe_path.as_deref())
        .is_some_and(|p| !p.is_empty() && std::path::Path::new(p).exists());
    let has_pid = primary.is_some();
    let is_group = menu.pid.is_none() && matching.len() > 1;
    let is_expanded = is_group && tm.expanded_groups.contains(&menu.exe_key);

    let mut items = column![
        container(
            text(title)
                .size(11.5)
                .font(FONT_BOLD)
                .color(theme::TEXT_MUTED),
        )
        .padding([6, 12]),
        common::divider(),
        ctx_menu_item(
            "End task",
            None,
            can_control,
            true,
            Message::TaskManagerEndTask,
        ),
        ctx_menu_item(
            "Efficiency mode",
            currently_eco.then_some("Aktif"),
            can_control,
            false,
            Message::TaskManagerToggleEfficiency,
        ),
        ctx_menu_item(
            "Go to file",
            None,
            has_exe_path,
            false,
            Message::TaskManagerGoToFile,
        ),
        ctx_menu_item(
            "Salin PID",
            None,
            has_pid,
            false,
            Message::TaskManagerCopyPid,
        ),
    ]
    .spacing(2)
    .width(Length::Fixed(204.0));

    if is_group {
        items = items.push(common::divider()).push(ctx_menu_item(
            if is_expanded { "Tutup grup" } else { "Buka grup" },
            None,
            true,
            false,
            Message::TaskManagerToggleExpand(menu.exe_key.clone()),
        ));
    }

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

    // Clamp menu position inside window bounds
    let est_w = 220.0_f32;
    let est_h = if is_group { 230.0 } else { 190.0 };
    let max_x = (tm.window_size.width - est_w - 8.0).max(8.0);
    let max_y = (tm.window_size.height - est_h - 8.0).max(8.0);
    let x = menu.x.clamp(8.0, max_x);
    let y = menu.y.clamp(8.0, max_y);

    let backdrop = mouse_area(
        container(text("").size(1))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Message::TaskManagerCloseContextMenu)
    .on_right_press(Message::TaskManagerCloseContextMenu);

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

fn ctx_menu_item<'a>(
    label: &'a str,
    badge: Option<&'a str>,
    enabled: bool,
    accent: bool,
    on_press: Message,
) -> Element<'a, Message> {
    let text_col = if !enabled {
        Color {
            a: 0.40,
            ..theme::TEXT_PRIMARY
        }
    } else if accent {
        theme::ACCENT_PHANTOM
    } else {
        theme::TEXT_PRIMARY
    };

    let mut content = row![text(label).size(12.5).color(text_col)]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if let Some(b) = badge {
        content = content.push(space::horizontal()).push(
            text(b)
                .size(11.0)
                .font(FONT_BOLD)
                .color(if enabled {
                    theme::ACCENT_PHANTOM
                } else {
                    Color {
                        a: 0.40,
                        ..theme::ACCENT_PHANTOM
                    }
                }),
        );
    }

    button(content)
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
                text_color: text_col,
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

fn app_icon_widget<'a>(
    cache: &std::collections::HashMap<String, Option<image::Handle>>,
    exe_path: Option<&str>,
) -> Element<'a, Message> {
    if let Some(path) = exe_path {
        let key = path.to_ascii_lowercase();
        if let Some(Some(handle)) = cache.get(&key) {
            return image(handle.clone())
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0))
                .content_fit(ContentFit::Contain)
                .into();
        }
    }
    icons::icon(IconKind::File, theme::TEXT_MUTED, 15.0)
}

fn header_btn<'a>(
    label: &'a str,
    big_val: String,
    col: TaskSortColumn,
    active_col: TaskSortColumn,
    desc: bool,
    width: Length,
    align: Alignment,
) -> Element<'a, Message> {
    let is_active = col == active_col;
    let arrow = if is_active {
        if desc { " ▾" } else { " ▴" }
    } else {
        ""
    };

    let content = column![
        text(big_val)
            .size(18.0)
            .font(FONT_MONO_BOLD)
            .color(if is_active {
                theme::ACCENT_PHANTOM
            } else {
                theme::TEXT_PRIMARY
            }),
        text(format!("{label}{arrow}"))
            .size(11.5)
            .color(if is_active {
                theme::ACCENT_PHANTOM
            } else {
                theme::TEXT_MUTED
            }),
    ]
    .spacing(2)
    .align_x(align)
    .width(Length::Fill);

    button(content)
        .width(width)
        .padding([10, 12])
        .style(move |_theme, status| {
            let bg = match status {
                button::Status::Hovered => theme::BG_CARD_ELEVATED,
                _ if is_active => Color {
                    a: 0.45,
                    ..theme::ACCENT_PHANTOM_SOFT
                },
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: theme::TEXT_PRIMARY,
                border: Border {
                    radius: Radius::from(12.0),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(Message::TaskManagerSort(col))
        .into()
}

#[allow(clippy::too_many_arguments)]
fn process_row<'a>(
    prefix: Element<'a, Message>,
    icon_el: Element<'a, Message>,
    name: String,
    status_label: &'a str,
    cpu_pct: f32,
    mem_mb: f64,
    disk_mbs: f64,
    selected: bool,
    on_select: Message,
    on_right_click: Message,
) -> Element<'a, Message> {
    let cpu_heat = (cpu_pct / 35.0).clamp(0.0, 1.0);
    let mem_heat = (mem_mb as f32 / 900.0).clamp(0.0, 1.0);
    let disk_heat = (disk_mbs as f32 / 15.0).clamp(0.0, 1.0);

    let name_cell = row![
        prefix,
        icon_el,
        text(name)
            .size(12.5)
            .color(if selected {
                theme::TEXT_PRIMARY
            } else {
                Color::from_rgb(0.92, 0.92, 0.95)
            }),
    ]
    .spacing(7)
    .align_y(Alignment::Center)
    .width(Length::FillPortion(38));

    let status_cell = container(
        text(status_label)
            .size(11.0)
            .font(FONT_BOLD)
            .color(theme::ACCENT_PHANTOM),
    )
    .width(Length::FillPortion(14))
    .padding([6, 10]);

    let cpu_cell = metric_heat_cell(
        format!("{cpu_pct:.1}%"),
        cpu_heat,
        Length::FillPortion(14),
    );
    let mem_cell = metric_heat_cell(
        format!("{mem_mb:.1} MB"),
        mem_heat,
        Length::FillPortion(18),
    );
    let disk_cell = metric_heat_cell(
        format!("{disk_mbs:.1} MB/s"),
        disk_heat,
        Length::FillPortion(16),
    );

    let line = row![name_cell, status_cell, cpu_cell, mem_cell, disk_cell]
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let btn = button(line)
        .width(Length::Fill)
        .padding([3, 4])
        .style(move |_theme, status| {
            let (bg, border_col) = if selected {
                (theme::ACCENT_PHANTOM_SOFT, theme::ACCENT_PHANTOM_BORDER)
            } else {
                match status {
                    button::Status::Hovered => (theme::BG_CARD_ELEVATED, Color::TRANSPARENT),
                    _ => (Color::TRANSPARENT, Color::TRANSPARENT),
                }
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: theme::TEXT_PRIMARY,
                border: Border {
                    color: border_col,
                    width: if selected { 1.0 } else { 0.0 },
                    radius: Radius::from(10.0),
                },
                ..Default::default()
            }
        })
        .on_press(on_select);

    mouse_area(btn).on_right_press(on_right_click).into()
}

fn metric_heat_cell<'a>(
    val: String,
    intensity: f32,
    width: Length,
) -> Element<'a, Message> {
    let alpha = if intensity > 0.03 {
        (0.05 + intensity * 0.22).min(0.28)
    } else {
        0.0
    };

    container(
        text(val)
            .size(12.0)
            .font(Font::MONOSPACE)
            .color(if intensity > 0.35 {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            }),
    )
    .width(width)
    .padding([6, 12])
    .align_x(Alignment::End)
    .style(move |_theme: &Theme| container::Style {
        background: (alpha > 0.0).then_some(Background::Color(Color {
            a: alpha,
            ..theme::ACCENT_PHANTOM
        })),
        border: Border {
            radius: Radius::from(8.0),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}
