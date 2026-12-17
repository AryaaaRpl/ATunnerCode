//! Smooth Phantom-style 2D CPU, Clock & Thermal Oscilloscope built on `iced::widget::Canvas`.
//! Features smooth quadratic Bezier interpolation, layered gradient area glow, and live tip dots.

use std::collections::VecDeque;

use iced::mouse;
use iced::widget::canvas::{
    self, gradient, Cache, Canvas, Fill, Frame, Geometry, LineCap, LineJoin, Path, Stroke,
};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::theme;

pub const MAX_SAMPLES: usize = 60;

#[derive(Debug, Clone, Copy)]
pub struct OscSample {
    pub load_pct: f32,
    pub freq_ghz: f32,
    pub temp_c: Option<f32>,
}

#[derive(Debug)]
pub struct OscilloscopeData {
    samples: VecDeque<OscSample>,
    max_ghz: f32,
    cache: Cache,
}

impl OscilloscopeData {
    pub fn new(max_ghz: f32) -> Self {
        Self {
            samples: VecDeque::with_capacity(MAX_SAMPLES),
            max_ghz: max_ghz.max(3.5),
            cache: Cache::new(),
        }
    }

    pub fn push(&mut self, sample: OscSample) {
        if self.samples.len() >= MAX_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
        self.cache.clear();
    }

    pub fn max_ghz(&self) -> f32 {
        self.max_ghz
    }

    pub fn view<'a, Message: 'a>(&'a self) -> Element<'a, Message> {
        Canvas::new(self)
            .width(Length::Fill)
            .height(Length::Fixed(140.0))
            .into()
    }
}

impl<Message> canvas::Program<Message> for OscilloscopeData {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let geom = self.cache.draw(renderer, bounds.size(), |frame| {
            draw_oscilloscope(frame, bounds.size(), &self.samples, self.max_ghz);
        });
        vec![geom]
    }
}

/// Builds a smooth quadratic Bezier spline through `points` (midpoint smoothing).
fn smooth_curve_path(points: &[Point]) -> Path {
    Path::new(|b| {
        if points.is_empty() {
            return;
        }
        b.move_to(points[0]);
        if points.len() == 2 {
            b.line_to(points[1]);
            return;
        }
        for i in 1..points.len() - 1 {
            let mid = Point::new(
                (points[i].x + points[i + 1].x) * 0.5,
                (points[i].y + points[i + 1].y) * 0.5,
            );
            b.quadratic_curve_to(points[i], mid);
        }
        if let Some(&last) = points.last() {
            b.line_to(last);
        }
    })
}

/// Builds a closed smooth area path under `points` down to `bottom_y`.
fn smooth_area_path(points: &[Point], bottom_y: f32) -> Path {
    Path::new(|b| {
        if points.len() < 2 {
            return;
        }
        b.move_to(Point::new(points[0].x, bottom_y));
        b.line_to(points[0]);
        if points.len() == 2 {
            b.line_to(points[1]);
        } else {
            for i in 1..points.len() - 1 {
                let mid = Point::new(
                    (points[i].x + points[i + 1].x) * 0.5,
                    (points[i].y + points[i + 1].y) * 0.5,
                );
                b.quadratic_curve_to(points[i], mid);
            }
            if let Some(&last) = points.last() {
                b.line_to(last);
            }
        }
        if let Some(&last) = points.last() {
            b.line_to(Point::new(last.x, bottom_y));
        }
        b.close();
    })
}

fn draw_oscilloscope(
    frame: &mut Frame,
    size: Size,
    samples: &VecDeque<OscSample>,
    max_ghz: f32,
) {
    let w = size.width.max(1.0);
    let h = size.height.max(1.0);

    // Seamless surface fill matching the single rounded Phantom chart card
    frame.fill_rectangle(Point::ORIGIN, size, theme::BG_CARD);

    // Ultra-minimal 2 horizontal reference lines (33% and 66%)
    let grid_stroke = Stroke::default()
        .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.035))
        .with_width(1.0);
    for r in 1..3 {
        let y = (r as f32 / 3.0) * h;
        frame.stroke(&Path::line(Point::new(0.0, y), Point::new(w, y)), grid_stroke);
    }

    let count = samples.len();
    if count < 2 {
        return;
    }

    let pad_right = 8.0;
    let usable_w = (w - pad_right).max(1.0);
    let denom = (MAX_SAMPLES - 1) as f32;
    let x_for = |idx: usize| -> f32 {
        let offset = MAX_SAMPLES.saturating_sub(count) + idx;
        (offset as f32 / denom) * usable_w
    };
    let y_for_norm = |norm: f32| -> f32 {
        let clamped = norm.clamp(0.0, 1.0);
        h - (clamped * (h - 22.0)) - 10.0
    };

    let load_pts: Vec<Point> = samples
        .iter()
        .enumerate()
        .map(|(i, s)| Point::new(x_for(i), y_for_norm(s.load_pct / 100.0)))
        .collect();

    let ghz_pts: Vec<Point> = samples
        .iter()
        .enumerate()
        .map(|(i, s)| Point::new(x_for(i), y_for_norm(s.freq_ghz / max_ghz)))
        .collect();

    let temp_pts: Vec<Point> = samples
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            s.temp_c
                .filter(|&t| t > 0.0)
                .map(|t| Point::new(x_for(i), y_for_norm(t / 100.0)))
        })
        .collect();

    // 1. Clean subtle vertical gradient fill under CPU Load (%)
    let load_area = smooth_area_path(&load_pts, h);
    let grad = gradient::Linear::new(Point::new(0.0, 0.0), Point::new(0.0, h))
        .add_stop(
            0.0,
            Color {
                a: 0.16,
                ..theme::ACCENT_PHANTOM
            },
        )
        .add_stop(
            0.75,
            Color {
                a: 0.04,
                ..theme::ACCENT_PHANTOM
            },
        )
        .add_stop(
            1.0,
            Color {
                a: 0.0,
                ..theme::ACCENT_PHANTOM
            },
        );
    frame.fill(&load_area, Fill::from(grad));

    // 2. Temperature (°C) subtle smooth neutral gray line
    if temp_pts.len() >= 2 {
        let temp_path = smooth_curve_path(&temp_pts);
        frame.stroke(
            &temp_path,
            Stroke::default()
                .with_color(Color {
                    a: 0.42,
                    ..theme::TEXT_SECONDARY
                })
                .with_width(1.5)
                .with_line_cap(LineCap::Round)
                .with_line_join(LineJoin::Round),
        );
    }

    // 3. CPU Clock (GHz) crisp smooth white line + clean solid tip dot
    let ghz_path = smooth_curve_path(&ghz_pts);
    frame.stroke(
        &ghz_path,
        Stroke::default()
            .with_color(Color {
                a: 0.85,
                ..theme::TEXT_PRIMARY
            })
            .with_width(1.9)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round),
    );
    if let Some(&tip) = ghz_pts.last() {
        frame.fill(&Path::circle(tip, 3.0), theme::TEXT_PRIMARY);
    }

    // 4. CPU Load (%) crisp matte Phantom Violet curve + clean solid tip dot (zero neon halo)
    let load_path = smooth_curve_path(&load_pts);
    frame.stroke(
        &load_path,
        Stroke::default()
            .with_color(theme::ACCENT_PHANTOM)
            .with_width(2.2)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round),
    );
    if let Some(&tip) = load_pts.last() {
        frame.fill(&Path::circle(tip, 3.5), theme::ACCENT_PHANTOM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oscilloscope_ring_buffer_caps_at_60_samples() {
        let mut osc = OscilloscopeData::new(4.2);
        for i in 0..90 {
            osc.push(OscSample {
                load_pct: (i % 100) as f32,
                freq_ghz: 2.5,
                temp_c: Some(60.0),
            });
        }
        assert_eq!(osc.samples.len(), MAX_SAMPLES);
        assert_eq!(osc.samples.front().unwrap().load_pct, 30.0);
        assert_eq!(osc.samples.back().unwrap().load_pct, 89.0);
    }
}
