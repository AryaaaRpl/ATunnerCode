//! Fullscreen GPU-Raymarched Schwarzschild Black Hole progress overlay (`iced::widget::shader` + WGSL).
//! True null-geodesic gravitational lensing, volumetric swirling accretion disk, Doppler beaming,
//! lensed deep-space starfield, and ACES filmic tonemapping — zero 2D wireframe lines!

use iced::font::Weight;
use iced::mouse;
use iced::wgpu;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::widget::shader::{self, Shader, Viewport};
use iced::widget::{column, container, row, stack, text};
use iced::{Alignment, Color, Element, Font, Length, Point, Rectangle, Renderer, Theme};

use crate::state::{Message, OverlayMetricsKind, OverlayPhase, UiState};
use crate::theme;

const BLACK_HOLE_WGSL: &str = include_str!("black_hole.wgsl");

const FONT_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

const FONT_MONO_BLACK: Font = Font {
    weight: Weight::Black,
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

    let show_check =
        matches!(p.phase, OverlayPhase::Checkmark | OverlayPhase::CurtainDown) && p.finished;

    let content_alpha = match p.phase {
        OverlayPhase::CurtainUp => ((p.curtain_t - 0.50) / 0.50).clamp(0.0, 1.0),
        OverlayPhase::Running | OverlayPhase::Checkmark => 1.0,
        OverlayPhase::CurtainDown => ((p.curtain_t - 0.50) / 0.50).clamp(0.0, 1.0),
        OverlayPhase::Hidden => 0.0,
    };

    let pct_int = p.display_percent.round().clamp(1.0, 100.0) as u8;
    let ratio = (p.display_percent / 100.0).clamp(0.01, 1.0);

    // Layer 1: Fullscreen GPU-Raymarched Black Hole WGSL Shader on modern GPUs;
    // solid matte #000000 fallback on LegacyPotato hardware (Intel Gen 2–6 / legacy iGPU).
    let shader_layer: Element<'_, Message> = if state.hardware.tier().prefers_lite_ui() {
        container(text(""))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(iced::Background::Color(Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: eased_curtain.clamp(0.0, 1.0),
                })),
                ..Default::default()
            })
            .into()
    } else {
        Shader::new(BlackHoleProgram {
            time: p.anim_tick as f32 * 0.033,
            coverage: eased_curtain,
            progress: if show_check { 1.0 } else { ratio },
            check_t: if show_check { ease_out_cubic(p.check_t) } else { 0.0 },
            content_alpha,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    if content_alpha <= 0.01 {
        return container(shader_layer)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }

    let with_alpha = |c: Color| Color {
        a: c.a * content_alpha,
        ..c
    };

    // Layer 2: Pure unobstructed Black Hole Event Horizon while loading;
    // crisp centered Checkmark (✓) on completion.
    let center_layer: Element<'_, Message> = if show_check {
        column![
            container(text("").size(1)).height(Length::FillPortion(43)),
            container(
                Canvas::new(CheckmarkOverlay {
                    check_t: ease_out_cubic(p.check_t),
                    alpha: content_alpha,
                })
                .width(Length::Fixed(88.0))
                .height(Length::Fixed(88.0)),
            )
            .width(Length::Fill)
            .center_x(Length::Fill),
            container(text("").size(1)).height(Length::FillPortion(57)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .into()
    } else {
        container(text("").size(1))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    // Layer 2b: Giant, sharp editorial percentage counter pinned cleanly to bottom-right corner
    let corner_pct_layer: Element<'_, Message> = if show_check {
        container(text("").size(1))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else {
        container(
            text(format!("{pct_int}%"))
                .size(68.0)
                .font(FONT_MONO_BLACK)
                .color(with_alpha(theme::TEXT_PRIMARY)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::End)
        .padding([24, 36])
        .into()
    };

    // Layer 3: Ultra-Minimal Status + Single-Line Live Telemetry anchored below the Black Hole
    let headline = if show_check {
        p.final_message.as_deref().unwrap_or(&p.message)
    } else {
        &p.message
    };

    let temp_val = p
        .display_temp_c
        .map(|t| format!("{t:.0}°C"))
        .unwrap_or_else(|| "--°C".into());

    let metrics_line: Option<Element<'_, Message>> = match p.metrics_kind {
        OverlayMetricsKind::RamClean => {
            let total_gb = state.telemetry.memory.total_gb();
            let ram_delta_gb = p.start_ram_gb - p.display_ram_gb;

            let mut line = row![
                text(format!("{:.2} / {:.1} GB", p.display_ram_gb, total_gb))
                    .size(12.5)
                    .font(FONT_MONO_BLACK)
                    .color(with_alpha(theme::TEXT_PRIMARY)),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            if ram_delta_gb >= 0.03 {
                line = line
                    .push(text("•").size(11.0).color(with_alpha(theme::TEXT_MUTED)))
                    .push(
                        text(format!("−{:.0} MB", ram_delta_gb * 1024.0))
                            .size(12.5)
                            .font(FONT_MONO_BLACK)
                            .color(with_alpha(theme::ACCENT_PHANTOM)),
                    );
            }

            line = line
                .push(text("•").size(11.0).color(with_alpha(theme::TEXT_MUTED)))
                .push(
                    text(format!("CPU {:.0}%", p.display_cpu_load))
                        .size(12.0)
                        .font(Font::MONOSPACE)
                        .color(with_alpha(theme::TEXT_SECONDARY)),
                )
                .push(text("•").size(11.0).color(with_alpha(theme::TEXT_MUTED)))
                .push(
                    text(temp_val)
                        .size(12.0)
                        .font(Font::MONOSPACE)
                        .color(with_alpha(theme::TEXT_SECONDARY)),
                );

            Some(line.into())
        }
        OverlayMetricsKind::PowerCpu => Some(
            row![
                text(format!("{:.2} GHz", p.display_ghz))
                    .size(12.5)
                    .font(FONT_MONO_BLACK)
                    .color(with_alpha(theme::TEXT_PRIMARY)),
                text("•").size(11.0).color(with_alpha(theme::TEXT_MUTED)),
                text(format!("CPU {:.0}%", p.display_cpu_load))
                    .size(12.0)
                    .font(Font::MONOSPACE)
                    .color(with_alpha(theme::ACCENT_PHANTOM)),
                text("•").size(11.0).color(with_alpha(theme::TEXT_MUTED)),
                text(temp_val)
                    .size(12.0)
                    .font(Font::MONOSPACE)
                    .color(with_alpha(theme::TEXT_SECONDARY)),
                text("•").size(11.0).color(with_alpha(theme::TEXT_MUTED)),
                text(format!("{:.1} W", p.display_watts))
                    .size(12.0)
                    .font(Font::MONOSPACE)
                    .color(with_alpha(theme::TEXT_SECONDARY)),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        ),
        OverlayMetricsKind::None => None,
    };

    // Filter out internal Win32/GUID/Tier-2 debug messages so only clean human-readable real steps appear
    let clean_steps: Vec<_> = p
        .real_steps
        .iter()
        .filter(|s| {
            let l = s.label.as_str();
            !l.contains("GUID opsional")
                && !l.contains("0x8007")
                && !l.contains("PowerWriteValueIndex")
                && !l.contains("OS platform error")
                && !l.contains("Tier-2 warning")
                && !l.contains("External tool error")
        })
        .collect();

    let mut feed_col = column![].spacing(4).align_x(Alignment::Center);
    if !clean_steps.is_empty() {
        let max_display = 2usize;
        let slice = if clean_steps.len() > max_display {
            &clean_steps[clean_steps.len() - max_display..]
        } else {
            &clean_steps[..]
        };
        let unlocked = if show_check {
            slice.len()
        } else {
            (((p.display_percent / 85.0) * slice.len() as f32).ceil() as usize)
                .clamp(1, slice.len())
        };
        for (i, step) in slice.iter().take(unlocked).enumerate() {
            let is_latest = !show_check && i + 1 == unlocked;
            let short_lbl: String = step.label.chars().take(68).collect();
            let prefix = if is_latest { "·" } else { "✓" };
            feed_col = feed_col.push(
                row![
                    text(prefix)
                        .size(11.0)
                        .font(FONT_BOLD)
                        .color(Color {
                            a: 0.72 * content_alpha,
                            ..theme::ACCENT_PHANTOM
                        }),
                    text(short_lbl).size(11.5).color(Color {
                        a: (if is_latest || show_check { 0.72 } else { 0.42 }) * content_alpha,
                        ..theme::TEXT_SECONDARY
                    }),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
    }

    let mut bottom_info = column![
        text(headline)
            .size(15.0)
            .font(FONT_BOLD)
            .color(with_alpha(theme::TEXT_PRIMARY)),
    ]
    .spacing(8)
    .align_x(Alignment::Center)
    .width(Length::Fill);

    if let Some(m) = metrics_line {
        bottom_info = bottom_info.push(m);
    }
    if !clean_steps.is_empty() {
        bottom_info = bottom_info.push(feed_col);
    }

    let footer_layer = column![
        container(text("").size(1)).height(Length::FillPortion(76)),
        container(bottom_info)
            .width(Length::Fill)
            .padding([0, 32])
            .center_x(Length::Fill),
        container(text("").size(1)).height(Length::FillPortion(8)),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    stack![shader_layer, center_layer, footer_layer, corner_pct_layer]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

// ==================== WGPU BLACK HOLE SHADER WIDGET ====================

#[derive(Debug, Clone, Copy)]
struct BlackHoleProgram {
    time: f32,
    coverage: f32,
    progress: f32,
    check_t: f32,
    content_alpha: f32,
}

#[derive(Debug, Clone, Copy)]
struct BlackHolePrimitive {
    time: f32,
    coverage: f32,
    progress: f32,
    check_t: f32,
    content_alpha: f32,
}

struct BlackHolePipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl shader::Pipeline for BlackHolePipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atunner_black_hole_wgsl"),
            source: wgpu::ShaderSource::Wgsl(BLACK_HOLE_WGSL.into()),
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("atunner_black_hole_uniforms"),
            size: 32, // 8 x f32
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("atunner_black_hole_bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atunner_black_hole_bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atunner_black_hole_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("atunner_black_hole_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Self {
            pipeline,
            uniform_buf,
            bind_group,
        }
    }
}

impl shader::Primitive for BlackHolePrimitive {
    type Pipeline = BlackHolePipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor();
        let vals: [f32; 8] = [
            (bounds.width * scale).max(1.0),
            (bounds.height * scale).max(1.0),
            self.time,
            self.coverage,
            self.progress,
            self.check_t,
            self.content_alpha,
            0.0,
        ];
        let mut bytes = [0u8; 32];
        for (i, v) in vals.iter().enumerate() {
            bytes[i * 4..(i + 1) * 4].copy_from_slice(&v.to_le_bytes());
        }
        queue.write_buffer(&pipeline.uniform_buf, 0, &bytes);
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

impl shader::Program<Message> for BlackHoleProgram {
    type State = ();
    type Primitive = BlackHolePrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        BlackHolePrimitive {
            time: self.time,
            coverage: self.coverage,
            progress: self.progress,
            check_t: self.check_t,
            content_alpha: self.content_alpha,
        }
    }
}

// ==================== COMPLETION CHECKMARK ====================

struct CheckmarkOverlay {
    check_t: f32,
    alpha: f32,
}

impl canvas::Program<Message> for CheckmarkOverlay {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let ct = self.check_t.clamp(0.0, 1.0);

        let p0 = Point::new(cx - 20.0, cy + 1.0);
        let p1 = Point::new(cx - 5.0, cy + 15.0);
        let p2 = Point::new(cx + 22.0, cy - 14.0);

        let check_path = Path::new(|b| {
            b.move_to(p0);
            if ct <= 0.42 {
                b.line_to(lerp_pt(p0, p1, (ct / 0.42).clamp(0.0, 1.0)));
            } else {
                b.line_to(p1);
                b.line_to(lerp_pt(p1, p2, ((ct - 0.42) / 0.58).clamp(0.0, 1.0)));
            }
        });

        frame.stroke(
            &check_path,
            Stroke::default()
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, self.alpha))
                .with_width(4.6)
                .with_line_cap(LineCap::Round)
                .with_line_join(LineJoin::Round),
        );

        vec![frame.into_geometry()]
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

fn ease_in_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * x
}

fn lerp_pt(a: Point, b: Point, t: f32) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}
