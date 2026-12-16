//! 2D CPU, Clock & Thermal Oscilloscope built on `iced::widget::Canvas`.
//! Works cleanly on both `wgpu` and `tiny-skia` software rendering.

use std::collections::VecDeque;

use iced::mouse;
use iced::widget::canvas::{self, Cache, Canvas, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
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
            .height(Length::Fixed(116.0))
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

fn draw_oscilloscope(
    frame: &mut Frame,
    size: Size,
    samples: &VecDeque<OscSample>,
    max_ghz: f32,
) {
    let w = size.width.max(1.0);
    let h = size.height.max(1.0);

    // Chart background
    frame.fill_rectangle(Point::ORIGIN, size, theme::BG_CHART);

    // Task-Manager-style 2D grid (4 horizontal, 9 vertical dividers)
    let grid_color = Color::from_rgb(0x16 as f32 / 255.0, 0x23 as f32 / 255.0, 0x30 as f32 / 255.0);
    let grid_stroke = Stroke::default().with_color(grid_color).with_width(0.8);
    for r in 1..5 {
        let y = (r as f32 / 5.0) * h;
        let line = Path::line(Point::new(0.0, y), Point::new(w, y));
        frame.stroke(&line, grid_stroke);
    }
    for c in 1..10 {
        let x = (c as f32 / 10.0) * w;
        let line = Path::line(Point::new(x, 0.0), Point::new(x, h));
        frame.stroke(&line, grid_stroke);
    }

    // Subtle outer border
    let border_rect = Path::rectangle(Point::new(0.5, 0.5), Size::new(w - 1.0, h - 1.0));
    frame.stroke(
        &border_rect,
        Stroke::default().with_color(theme::BORDER_CHART).with_width(1.0),
    );

    let count = samples.len();
    if count < 2 {
        return;
    }

    let denom = (MAX_SAMPLES - 1) as f32;
    let x_for = |idx: usize| -> f32 {
        let offset = MAX_SAMPLES.saturating_sub(count) + idx;
        (offset as f32 / denom) * w
    };
    let y_for_norm = |norm: f32| -> f32 {
        let clamped = norm.clamp(0.0, 1.0);
        h - (clamped * (h - 8.0)) - 4.0
    };

    // Filled area under CPU Load (%)
    let area = Path::new(|b| {
        let first_x = x_for(0);
        b.move_to(Point::new(first_x, h - 1.0));
        for (i, s) in samples.iter().enumerate() {
            b.line_to(Point::new(x_for(i), y_for_norm(s.load_pct / 100.0)));
        }
        b.line_to(Point::new(x_for(count - 1), h - 1.0));
        b.close();
    });
    frame.fill(
        &area,
        Color {
            a: 0.16,
            ..theme::ACCENT_BLUE
        },
    );

    // CPU Load (%) solid cyan line
    let load_path = Path::new(|b| {
        for (i, s) in samples.iter().enumerate() {
            let pt = Point::new(x_for(i), y_for_norm(s.load_pct / 100.0));
            if i == 0 {
                b.move_to(pt);
            } else {
                b.line_to(pt);
            }
        }
    });
    frame.stroke(
        &load_path,
        Stroke::default()
            .with_color(theme::ACCENT_BLUE)
            .with_width(1.8)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round),
    );

    // CPU Clock (GHz) volt blue line
    let ghz_path = Path::new(|b| {
        for (i, s) in samples.iter().enumerate() {
            let pt = Point::new(x_for(i), y_for_norm(s.freq_ghz / max_ghz));
            if i == 0 {
                b.move_to(pt);
            } else {
                b.line_to(pt);
            }
        }
    });
    frame.stroke(
        &ghz_path,
        Stroke::default()
            .with_color(theme::ACCENT_VOLT)
            .with_width(1.6)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round),
    );

    // Temperature (°C, 0-100) amber/red line (only plotted when thermal readings exist)
    let mut temp_points: Vec<Point> = Vec::with_capacity(count);
    let mut peak_temp = 0.0f32;
    for (i, s) in samples.iter().enumerate() {
        if let Some(t) = s.temp_c {
            if t > 0.0 {
                peak_temp = peak_temp.max(t);
                temp_points.push(Point::new(x_for(i), y_for_norm(t / 100.0)));
            }
        }
    }
    if temp_points.len() >= 2 {
        let temp_path = Path::new(|b| {
            for (idx, pt) in temp_points.iter().enumerate() {
                if idx == 0 {
                    b.move_to(*pt);
                } else {
                    b.line_to(*pt);
                }
            }
        });
        let temp_color = if peak_temp >= 88.0 {
            theme::ACCENT_RED
        } else {
            theme::ACCENT_AMBER
        };
        frame.stroke(
            &temp_path,
            Stroke::default()
                .with_color(temp_color)
                .with_width(1.7)
                .with_line_cap(LineCap::Round)
                .with_line_join(LineJoin::Round),
        );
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
