//! System tray icon & native Win32 context menu (`tray-icon` + `muda`).
//! Exact menu parity with legacy C# `MainWindow.SetupTray()`.

use atunner_core::power::PowerProfile;
use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tracing::warn;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCmd {
    OpenApp,
    CleanMemory,
    ApplyProfile(PowerProfile),
    Quit,
}

pub struct TrayMenuIds {
    pub open_app: MenuId,
    pub clean_memory: MenuId,
    pub mode_eco: MenuId,
    pub mode_balanced: MenuId,
    pub mode_perf: MenuId,
    pub mode_oc: MenuId,
    pub quit: MenuId,
}

pub struct TrayController {
    icon: Option<TrayIcon>,
    ids: TrayMenuIds,
}

impl TrayController {
    pub fn init() -> Self {
        let open_item = MenuItem::new("Buka ATunnerCode", true, None);
        let clean_item = MenuItem::new("Bersihkan RAM Sekarang", true, None);
        let eco_item = MenuItem::new("Mode: Hemat Baterai", true, None);
        let bal_item = MenuItem::new("Mode: Harian Seimbang", true, None);
        let perf_item = MenuItem::new("Mode: Performa / Gaming", true, None);
        let oc_item = MenuItem::new("Mode: Overclock Sustained", true, None);
        let quit_item = MenuItem::new("Keluar", true, None);

        let ids = TrayMenuIds {
            open_app: open_item.id().clone(),
            clean_memory: clean_item.id().clone(),
            mode_eco: eco_item.id().clone(),
            mode_balanced: bal_item.id().clone(),
            mode_perf: perf_item.id().clone(),
            mode_oc: oc_item.id().clone(),
            quit: quit_item.id().clone(),
        };

        let menu = Menu::new();
        let _ = menu.append(&open_item);
        let _ = menu.append(&clean_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&eco_item);
        let _ = menu.append(&bal_item);
        let _ = menu.append(&perf_item);
        let _ = menu.append(&oc_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let tray_icon = match load_tray_icon() {
            Ok(ic) => match TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("ATunnerCode")
                .with_icon(ic)
                .build()
            {
                Ok(t) => Some(t),
                Err(err) => {
                    warn!("failed to initialize system tray icon: {err}");
                    None
                }
            },
            Err(err) => {
                warn!("failed to construct tray icon image: {err}");
                None
            }
        };

        Self {
            icon: tray_icon,
            ids,
        }
    }

    pub fn update_tooltip(&self, mode: &str, ghz: f64, ram_pct: u32) {
        if let Some(ref icon) = self.icon {
            let tip = format!("ATunnerCode | {mode} | CPU {ghz:.2} GHz | RAM {ram_pct}%");
            let _ = icon.set_tooltip(Some(tip));
        }
    }

    pub fn poll_events(&self) -> Vec<TrayCmd> {
        let mut cmds = Vec::new();

        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == self.ids.open_app {
                cmds.push(TrayCmd::OpenApp);
            } else if ev.id == self.ids.clean_memory {
                cmds.push(TrayCmd::CleanMemory);
            } else if ev.id == self.ids.mode_eco {
                cmds.push(TrayCmd::ApplyProfile(PowerProfile::BatteryEco));
            } else if ev.id == self.ids.mode_balanced {
                cmds.push(TrayCmd::ApplyProfile(PowerProfile::BalancedDaily));
            } else if ev.id == self.ids.mode_perf {
                cmds.push(TrayCmd::ApplyProfile(PowerProfile::PerformanceGaming));
            } else if ev.id == self.ids.mode_oc {
                cmds.push(TrayCmd::ApplyProfile(PowerProfile::OverclockSustained));
            } else if ev.id == self.ids.quit {
                cmds.push(TrayCmd::Quit);
            }
        }

        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            match ev {
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
                | TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => {
                    cmds.push(TrayCmd::OpenApp);
                }
                _ => {}
            }
        }

        cmds
    }
}

/// Generates a crisp 32x32 RGBA ATunnerCode gauge logo (shared by titlebar, taskbar & tray).
pub fn app_icon_rgba() -> (Vec<u8>, u32, u32) {
    let size: u32 = 32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let center = (size as f32 - 1.0) / 2.0;

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y * size + x) * 4) as usize;

            // Rounded-square dark badge
            let half = 14.8_f32;
            let corner = 7.5_f32;
            let qx = (dx.abs() - (half - corner)).max(0.0);
            let qy = (dy.abs() - (half - corner)).max(0.0);
            let box_sdf = (qx * qx + qy * qy).sqrt() - corner;

            if box_sdf > 0.75 {
                continue;
            }
            let edge_alpha = ((0.75 - box_sdf) / 1.25).clamp(0.0, 1.0);

            let (mut r, mut g, mut b) = if box_sdf > -1.0 {
                (0x2E_u8, 0x34_u8, 0x40_u8)
            } else {
                (0x14_u8, 0x17_u8, 0x1D_u8)
            };

            // Perfectly centered circular gauge ring + red center dot matching BRAND_LOGO_SVG
            if dist <= 3.8 {
                (r, g, b) = (0xE2, 0x23, 0x1A);
            } else if (8.2..=11.0).contains(&dist) {
                // Angle in degrees [0, 360) clockwise from +X (right)
                let deg = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                // Bottom opening: (45° .. 135°), upper-right gap: (330° .. 345°)
                let in_bottom_open = deg > 48.0 && deg < 132.0;
                let in_top_gap = deg > 330.0 && deg < 345.0;
                if !in_bottom_open && !in_top_gap {
                    if deg >= 345.0 || deg <= 48.0 {
                        (r, g, b) = (0xE2, 0x23, 0x1A);
                    } else {
                        (r, g, b) = (0x00, 0x91, 0xFF);
                    }
                }
            }

            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = (edge_alpha * 255.0).round() as u8;
        }
    }

    (rgba, size, size)
}

fn load_tray_icon() -> Result<Icon, String> {
    #[cfg(windows)]
    {
        if let Ok(ic) = Icon::from_resource(1, Some((32, 32))) {
            return Ok(ic);
        }
    }

    let (rgba, w, h) = app_icon_rgba();
    Icon::from_rgba(rgba, w, h).map_err(|e| format!("{e}"))
}
