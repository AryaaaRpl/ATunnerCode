//! Fullscreen pure pitch-black (#000000) curtain progress overlay:
//! 1. Solid #000000 curtain rises smoothly from bottom -> top.
//! 2. Minimum 8s staged progression (1% -> 35% -> 66% -> 89% -> 100%)
//!    with real-time dropping RAM/CPU telemetry + REAL backend cleaned/applied data only.
//! 3. Morphs into an animated drawn Checkmark (✓) on completion.
//! 4. Solid #000000 curtain slides smoothly back down to reveal the Dashboard.

use std::f32::consts::{FRAC_PI_2, TAU};

use iced::font::Weight;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::widget::{column, container, row, space, stack, text};
use iced::{Alignment, Color, Element, Font, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::pages::common;
use crate::state::{Message, OverlayMetricsKind, OverlayPhase, UiState};
use crate::theme;

const FONT_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

const FONT_MONO_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::MONOSPACE
};

pub fn view(state: &UiState) -> Element<'_, Message> {
    let p = &state.progress;

    let eased_curtain = match p.phase {
        OverlayPhase::CurtainUp => ease_out_cubic(p.curtain_t),
        OverlayPhase::Running | OverlayPhase::Checkmark => 1.0,
        OverlayPhase::CurtainDown => ease_in_cubic(p.curtain_t),
        OverlayPhase::Hidden => 0.0,
    };

    // Layer 1: Pure #000000 rising/descending fullscreen curtain
    let curtain_layer = Canvas::new(BlackCurtain {
        coverage: eased_curtain,
        sliding: matches!(p.phase, OverlayPhase::CurtainUp | OverlayPhase::CurtainDown),
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let content_alpha = match p.phase {
        OverlayPhase::CurtainUp => ((p.curtain_t - 0.68) / 0.32).clamp(0.0, 1.0),
        OverlayPhase::Running | OverlayPhase::Checkmark => 1.0,
        OverlayPhase::CurtainDown => ((p.curtain_t - 0.65) / 0.35).clamp(0.0, 1.0),
        OverlayPhase::Hidden => 0.0,
    };

    if content_alpha <= 0.01 {
        return container(curtain_layer)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }

    let pct_int = p.display_percent.round().clamp(1.0, 100.0) as u8;
    let ratio = (p.display_percent / 100.0).clamp(0.01, 1.0);
    let show_check =
        matches!(p.phase, OverlayPhase::Checkmark | OverlayPhase::CurtainDown) && p.finished;

    let with_alpha = |c: Color| Color {
        a: c.a * content_alpha,
        ..c
    };

    // 1. Centerpiece orbital ring + giant 1–100% counter (morphs to animated ✓ when done!)
    let ring = Canvas::new(ProgressRing {
        ratio: if show_check { 1.0 } else { ratio },
        tick: p.anim_tick,
        show_check,
        check_t: ease_out_cubic(p.check_t),
        alpha: content_alpha,
    })
    .width(Length::Fixed(232.0))
    .height(Length::Fixed(232.0));

    let ring_hero: Element<'_, Message> = if show_check {
        let done_tag = container(
            column![
                space::vertical().height(Length::Fixed(130.0)),
                text("SELESAI")
                    .size(12.5)
                    .font(FONT_BOLD)
                    .color(with_alpha(theme::ACCENT_PHANTOM)),
            ]
            .align_x(Alignment::Center),
        )
        .width(Length::Fixed(232.0))
        .height(Length::Fixed(232.0))
        .center_x(Length::Fixed(232.0));

        stack![ring, done_tag]
            .width(Length::Fixed(232.0))
            .height(Length::Fixed(232.0))
            .into()
    } else {
        let center_readout = container(
            column![
                text(format!("{pct_int}%"))
                    .size(62.0)
                    .font(FONT_MONO_BOLD)
                    .color(with_alpha(theme::TEXT_PRIMARY)),
                text("MEMPROSES")
                    .size(11.0)
                    .font(FONT_BOLD)
                    .color(with_alpha(theme::ACCENT_PHANTOM)),
            ]
            .spacing(2)
            .align_x(Alignment::Center),
        )
        .width(Length::Fixed(232.0))
        .height(Length::Fixed(232.0))
        .center_x(Length::Fixed(232.0))
        .center_y(Length::Fixed(232.0));

        stack![ring, center_readout]
            .width(Length::Fixed(232.0))
            .height(Length::Fixed(232.0))
            .into()
    };

    // 2. Active status title (shows running message until 100%, then final summary)
    let headline = if show_check {
        p.final_message.as_deref().unwrap_or(&p.message)
    } else {
        &p.message
    };
    let status_title = text(headline)
        .size(16.5)
        .font(FONT_BOLD)
        .color(with_alpha(theme::TEXT_PRIMARY));

    // 3. Context-aware Realtime Telemetry Strip (ONLY show RAM when actually cleaning RAM!)
    let temp_val = p
        .display_temp_c
        .map(|t| format!("{t:.1}°C"))
        .unwrap_or_else(|| "--°C".into());

    let metrics_strip: Option<Element<'_, Message>> = match p.metrics_kind {
        OverlayMetricsKind::RamClean => {
            let total_gb = state.telemetry.memory.total_gb();
            let ram_delta_gb = p.start_ram_gb - p.display_ram_gb;
            let ram_delta_txt = if ram_delta_gb >= 0.03 {
                format!("−{:.1} MB dibebaskan", ram_delta_gb * 1024.0)
            } else {
                format!(
                    "{:.0}% terpakai • {:.1} GB bebas",
                    p.display_ram_pct,
                    (total_gb - p.display_ram_gb).max(0.0)
                )
            };

            Some(
                container(
                    column![
                        row![
                            text("RAM REAL-TIME")
                                .size(10.5)
                                .font(FONT_BOLD)
                                .color(with_alpha(theme::TEXT_MUTED)),
                            space::horizontal(),
                            text(format!("{:.2} / {:.1} GB", p.display_ram_gb, total_gb))
                                .size(13.0)
                                .font(FONT_MONO_BOLD)
                                .color(with_alpha(theme::ACCENT_PHANTOM)),
                        ]
                        .align_y(Alignment::Center),
                        common::progress_bar(
                            (p.display_ram_pct / 100.0).clamp(0.0, 1.0),
                            with_alpha(theme::ACCENT_PHANTOM),
                            7.0,
                        ),
                        row![
                            text(ram_delta_txt)
                                .size(11.5)
                                .color(with_alpha(if ram_delta_gb >= 0.03 {
                                    theme::ACCENT_PHANTOM
                                } else {
                                    theme::TEXT_SECONDARY
                                })),
                            space::horizontal(),
                            text(format!(
                                "CPU {:.0}% ({:.2} GHz)  •  {}  •  {:.1}W",
                                p.display_cpu_load, p.display_ghz, temp_val, p.display_watts
                            ))
                            .size(11.5)
                            .font(Font::MONOSPACE)
                            .color(with_alpha(theme::TEXT_SECONDARY)),
                        ]
                        .align_y(Alignment::Center),
                    ]
                    .spacing(8),
                )
                .width(Length::Fixed(560.0))
                .into(),
            )
        }
        OverlayMetricsKind::PowerCpu => Some(
            row![
                text(format!("{:.2} GHz", p.display_ghz))
                    .size(14.0)
                    .font(FONT_MONO_BOLD)
                    .color(with_alpha(theme::TEXT_PRIMARY)),
                text("•").size(12.0).color(with_alpha(theme::TEXT_MUTED)),
                text(format!("Load {:.0}%", p.display_cpu_load))
                    .size(13.0)
                    .font(Font::MONOSPACE)
                    .color(with_alpha(theme::ACCENT_PHANTOM)),
                text("•").size(12.0).color(with_alpha(theme::TEXT_MUTED)),
                text(temp_val)
                    .size(13.0)
                    .font(Font::MONOSPACE)
                    .color(with_alpha(theme::TEXT_SECONDARY)),
                text("•").size(12.0).color(with_alpha(theme::TEXT_MUTED)),
                text(format!("{:.1} W", p.display_watts))
                    .size(13.0)
                    .font(Font::MONOSPACE)
                    .color(with_alpha(theme::TEXT_SECONDARY)),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .into(),
        ),
        OverlayMetricsKind::None => None,
    };

    // 4. REAL Backend Execution Feed (100% genuine data from backend — zero fake rows)
    let mut feed_col = column![].spacing(8).width(Length::Fixed(560.0));
    let total_real = p.real_steps.len();

    if total_real == 0 {
        feed_col = feed_col.push(
            row![
                text("●")
                    .size(11.5)
                    .color(with_alpha(theme::ACCENT_PHANTOM))
                    .width(Length::Fixed(18.0)),
                text("Menjalankan operasi sistem real-time...")
                    .size(12.2)
                    .color(with_alpha(theme::TEXT_SECONDARY))
                    .width(Length::Fill),
                text("LIVE")
                    .size(11.0)
                    .font(Font::MONOSPACE)
                    .color(with_alpha(theme::TEXT_MUTED)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    } else {
        // Reveal real items progressively alongside the 1% -> 35% -> 66% -> 89% -> 100% milestones
        let max_display = 6usize;
        let visible_slice = if total_real > max_display {
            &p.real_steps[total_real - max_display..]
        } else {
            &p.real_steps[..]
        };
        let n = visible_slice.len();
        let revealed_count = if show_check {
            n
        } else {
            let frac = (p.display_percent / 96.0).clamp(0.0, 1.0);
            ((frac * n as f32).ceil() as usize).clamp(1, n)
        };

        for (idx, step) in visible_slice.iter().take(revealed_count).enumerate() {
            let is_completed = show_check || idx + 1 < revealed_count || p.display_percent >= 96.0;
            let (glyph, glyph_color, txt_color, badge_txt, badge_color) = if step.is_error {
                (
                    "!",
                    theme::TEXT_SECONDARY,
                    theme::TEXT_SECONDARY,
                    step.status.as_str(),
                    theme::TEXT_MUTED,
                )
            } else if is_completed {
                (
                    "✓",
                    theme::ACCENT_PHANTOM,
                    theme::TEXT_PRIMARY,
                    step.status.as_str(),
                    theme::ACCENT_PHANTOM,
                )
            } else {
                (
                    "●",
                    theme::TEXT_PRIMARY,
                    theme::TEXT_PRIMARY,
                    "Memproses...",
                    theme::TEXT_SECONDARY,
                )
            };

            let short_label = truncate_clean(&step.label, 68);
            feed_col = feed_col.push(
                row![
                    text(glyph)
                        .size(12.0)
                        .font(FONT_BOLD)
                        .color(with_alpha(glyph_color))
                        .width(Length::Fixed(18.0)),
                    text(short_label)
                        .size(12.2)
                        .color(with_alpha(txt_color))
                        .width(Length::Fill),
                    text(badge_txt)
                        .size(11.0)
                        .font(Font::MONOSPACE)
                        .color(with_alpha(badge_color)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
    }

    let mut stage_col = column![ring_hero, status_title]
        .spacing(22)
        .align_x(Alignment::Center);
    if let Some(m) = metrics_strip {
        stage_col = stage_col.push(m);
    }
    stage_col = stage_col.push(feed_col);

    let stage = container(stage_col)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

    stack![curtain_layer, stage]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn truncate_clean(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    1.0 - (1.0 - c).powi(3)
}

fn ease_in_cubic(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    c * c * c
}

/// Solid pitch-black (#000000) sheet that rises from bottom -> top and drops top -> bottom.
struct BlackCurtain {
    coverage: f32,
    sliding: bool,
}

impl<Message> canvas::Program<Message> for BlackCurtain {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let cov = self.coverage.clamp(0.0, 1.0);
        if cov <= 0.001 {
            return vec![frame.into_geometry()];
        }

        let top_y = h * (1.0 - cov);
        let sheet_h = h - top_y;

        frame.fill_rectangle(
            Point::new(0.0, top_y),
            Size::new(w, sheet_h + 2.0),
            Color::BLACK,
        );

        if self.sliding && cov < 0.995 {
            let edge = Path::line(Point::new(0.0, top_y), Point::new(w, top_y));
            frame.stroke(
                &edge,
                Stroke::default()
                    .with_color(Color {
                        a: 0.45,
                        ..theme::ACCENT_PHANTOM
                    })
                    .with_width(2.0),
            );
        }

        vec![frame.into_geometry()]
    }
}

struct ProgressRing {
    ratio: f32,
    tick: u32,
    show_check: bool,
    check_t: f32,
    alpha: f32,
}

impl<Message> canvas::Program<Message> for ProgressRing {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = (bounds.width.min(bounds.height) / 2.0) - 18.0;

        // Subtle breathing outer aura ring
        let pulse = ((self.tick as f32 * 0.08).sin() * 0.5 + 0.5) * 0.14 + 0.05;
        let aura_radius = radius + 9.0 + ((self.tick as f32 * 0.08).sin() * 2.5);
        frame.stroke(
            &Path::circle(center, aura_radius),
            Stroke::default()
                .with_color(Color {
                    a: (if self.show_check { 0.30 } else { pulse }) * self.alpha,
                    ..theme::ACCENT_PHANTOM
                })
                .with_width(2.0),
        );

        // Background track ring
        frame.stroke(
            &Path::circle(center, radius),
            Stroke::default()
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.07 * self.alpha))
                .with_width(10.0),
        );

        // Active Phantom Violet progress arc
        let sweep = self.ratio.clamp(0.01, 1.0) * TAU;
        let segments = 96usize;
        let arc_path = Path::new(|b| {
            for i in 0..=segments {
                let frac = i as f32 / segments as f32;
                let angle = -FRAC_PI_2 + frac * sweep;
                let pt = Point::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                );
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
        });

        frame.stroke(
            &arc_path,
            Stroke::default()
                .with_color(Color {
                    a: 0.24 * self.alpha,
                    ..theme::ACCENT_PHANTOM
                })
                .with_width(18.0)
                .with_line_cap(LineCap::Round),
        );

        frame.stroke(
            &arc_path,
            Stroke::default()
                .with_color(Color {
                    a: self.alpha,
                    ..theme::ACCENT_PHANTOM
                })
                .with_width(10.0)
                .with_line_cap(LineCap::Round),
        );

        if self.show_check {
            // Animated smooth drawn Checkmark (✓) in center of ring!
            let t = self.check_t.clamp(0.0, 1.0);
            let p0 = Point::new(center.x - 30.0, center.y - 6.0);
            let p1 = Point::new(center.x - 7.0, center.y + 17.0);
            let p2 = Point::new(center.x + 34.0, center.y - 25.0);

            if t > 0.01 {
                let check_path = Path::new(|b| {
                    b.move_to(p0);
                    if t <= 0.42 {
                        let s = t / 0.42;
                        b.line_to(Point::new(
                            p0.x + (p1.x - p0.x) * s,
                            p0.y + (p1.y - p0.y) * s,
                        ));
                    } else {
                        b.line_to(p1);
                        let s = (t - 0.42) / 0.58;
                        b.line_to(Point::new(
                            p1.x + (p2.x - p1.x) * s,
                            p1.y + (p2.y - p1.y) * s,
                        ));
                    }
                });

                frame.stroke(
                    &check_path,
                    Stroke::default()
                        .with_color(Color {
                            a: 0.32 * self.alpha,
                            ..theme::ACCENT_PHANTOM
                        })
                        .with_width(15.0)
                        .with_line_cap(LineCap::Round)
                        .with_line_join(LineJoin::Round),
                );

                frame.stroke(
                    &check_path,
                    Stroke::default()
                        .with_color(Color {
                            a: self.alpha,
                            ..theme::TEXT_PRIMARY
                        })
                        .with_width(8.0)
                        .with_line_cap(LineCap::Round)
                        .with_line_join(LineJoin::Round),
                );
            }
        } else {
            let tip_angle = -FRAC_PI_2 + sweep;
            let tip = Point::new(
                center.x + radius * tip_angle.cos(),
                center.y + radius * tip_angle.sin(),
            );
            frame.fill(
                &Path::circle(tip, 6.0),
                Color {
                    a: self.alpha,
                    ..theme::TEXT_PRIMARY
                },
            );
        }

        vec![frame.into_geometry()]
    }
}
