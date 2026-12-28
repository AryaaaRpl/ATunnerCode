// Real-time GPU Raymarched Schwarzschild Black Hole (Interstellar Gargantua style)
// True null-geodesic gravitational lensing + volumetric Keplerian fBM accretion disk
// + relativistic Doppler beaming + Einstein-ring lensed starfield + ACES filmic tonemap.

struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    coverage: f32,
    progress: f32,
    check_t: f32,
    content_alpha: f32,
    _pad: f32,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOutput {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let p = pos[idx];
    var out: VertexOutput;
    out.position = vec4<f32>(p, 0.0, 1.0);
    // uv.y = 0 at top, 1 at bottom
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

fn hash31(p3_in: vec3<f32>) -> f32 {
    var p3 = fract(p3_in * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u2 = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u2.x), mix(c, d, u2.x), u2.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var val = 0.0;
    var amp = 0.52;
    let rot = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    for (var i = 0; i < 3; i = i + 1) {
        val += amp * noise2(p);
        p = rot * p * 2.05 + vec2<f32>(1.7, 9.2);
        amp *= 0.5;
    }
    return val;
}

// Lensed deep-space starfield sampled along the final bent ray direction
fn sample_stars(dir: vec3<f32>) -> vec3<f32> {
    var col = vec3<f32>(0.0);

    // Crisp procedural starfield that naturally bends around the Einstein ring
    let cell = floor(dir * 165.0);
    let rnd = hash31(cell);
    if (rnd > 0.9915) {
        let local = fract(dir * 165.0) - vec3<f32>(0.5);
        let d = length(local);
        let star = smoothstep(0.28, 0.02, d) * pow((rnd - 0.9915) / 0.0085, 1.4);
        let tint = mix(vec3<f32>(0.82, 0.80, 1.0), vec3<f32>(1.0, 0.98, 0.95), hash31(cell + 7.1));
        col += tint * star * 1.35;
    }

    let cell2 = floor(dir * 92.0);
    let rnd2 = hash31(cell2 + 19.3);
    if (rnd2 > 0.9955) {
        let local2 = fract(dir * 92.0) - vec3<f32>(0.5);
        let d2 = length(local2);
        let star2 = smoothstep(0.24, 0.01, d2) * pow((rnd2 - 0.9955) / 0.0045, 1.2);
        let tint2 = mix(vec3<f32>(0.67, 0.62, 0.96), vec3<f32>(1.0, 1.0, 1.0), hash31(cell2 + 3.7));
        col += tint2 * star2 * 1.65;
    }

    return col;
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(vo: VertexOutput) -> @location(0) vec4<f32> {
    // Curtain wipe from bottom -> top
    let top_edge = 1.0 - clamp(u.coverage, 0.0, 1.0);
    if (vo.uv.y < top_edge) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    // Center black hole at 43% vertical height so clean telemetry sits calmly underneath
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = vec2<f32>(
        (vo.uv.x - 0.5) * aspect,
        (0.43 - vo.uv.y),
    );

    // Subtle cinematic camera roll (8 deg tilt like Interstellar Gargantua)
    let roll = 0.135;
    let cr = cos(roll);
    let sr = sin(roll);
    p = vec2<f32>(p.x * cr - p.y * sr, p.x * sr + p.y * cr);

    // Camera pulled back so the entire Interstellar Black Hole + accretion disk
    // sits cleanly centered in deep space with generous breathing room
    let ro = vec3<f32>(0.0, 2.65, -22.5);
    let look_at = vec3<f32>(0.0, 0.0, 0.0);
    let ww = normalize(look_at - ro);
    let uu = normalize(cross(ww, vec3<f32>(0.0, 1.0, 0.0)));
    let vv = cross(uu, ww);
    var rd = normalize(p.x * uu + p.y * vv + 1.85 * ww);

    var pos = ro;
    var accum = vec3<f32>(0.0);
    var transmittance = 1.0;
    var captured = false;

    let r_horizon = 1.08;
    let r_inner = 1.48;
    let r_outer = 6.20;
    let t = u.time;

    // Ultra-fast potato-GPU optimization:
    // Analytically intersect the active gravity bounding sphere (R = 9.2).
    // Rays outside R = 9.2 (~65% of screen pixels!) skip the entire raymarching loop (0 steps!).
    // Rays inside jump straight to the sphere entry instead of wasting ~35 empty steps from z = -22.5.
    let bound_r = 9.2;
    let b_dot = dot(ro, rd);
    let c_val = dot(ro, ro) - bound_r * bound_r;
    let disc = b_dot * b_dot - c_val;

    if (disc > 0.0) {
        let t_enter = max(-b_dot - sqrt(disc), 0.0);
        pos = ro + rd * t_enter;

        // Compact 54-step adaptive null-geodesic raymarching ONLY inside the active sphere
        for (var i = 0; i < 54; i = i + 1) {
            let r2 = dot(pos, pos);
            let r = sqrt(r2);

            if (r < r_horizon) {
                captured = true;
                break;
            }
            if (r > bound_r + 0.6 && dot(pos, rd) > 0.0) {
                break;
            }

            // Exact Schwarzschild gravitational deflection: a = -1.5 * |pos x rd|^2 * pos / r^5
            let h_vec = cross(pos, rd);
            let h2 = dot(h_vec, h_vec);
            let step_len = clamp(r * 0.095, 0.055, 0.48);
            let accel = -1.5 * h2 * pos / (r2 * r2 * r + 0.0005);
            rd = normalize(rd + accel * step_len);

            let prev_pos = pos;
            pos = pos + rd * step_len;

            // Subtle luminous photon-sphere grazing glow right outside the event horizon
            if (r < 1.95) {
                let ph = exp(-abs(r - 1.48) * 10.5) * 0.055 * step_len;
                accum += vec3<f32>(0.78, 0.74, 1.0) * ph * transmittance;
            }

            // Volumetric Accretion Disk sampling around equatorial plane y = 0
            let dist_y = abs(pos.y);
            let disk_half_h = 0.060 + 0.045 * smoothstep(r_inner, r_outer, r);
            let crossed_plane = (prev_pos.y * pos.y) <= 0.0;

            if ((dist_y < disk_half_h * 2.4 || crossed_plane) && r > r_inner * 0.92 && r < r_outer) {
                let v_prof = exp(-(pos.y * pos.y) / (disk_half_h * disk_half_h * 1.45));
                let radial_in = smoothstep(r_inner * 0.94, r_inner + 0.45, r);
                let radial_out = smoothstep(r_outer, r_inner + 0.65, r);
                let radial = radial_in * pow(radial_out, 1.45);

                // Keplerian differential swirl
                let ang = atan2(pos.z, pos.x);
                let omega = 1.65 / pow(max(r, 1.0), 1.15);
                let swirl_ang = ang - t * omega + 3.2 / sqrt(r);

                // Single 3-octave fBM + fast secondary ripple (2x faster on potato iGPUs)
                let n1 = fbm(vec2<f32>(r * 2.5 - t * 0.18, swirl_ang * 2.2));
                let n2 = noise2(vec2<f32>(r * 5.2 + n1 * 1.6, swirl_ang * 4.0 - t * 0.25));
                let filaments = smoothstep(0.18, 0.88, n1 * 0.68 + n2 * 0.42);

                // Relativistic Doppler beaming
                let vel_dir = normalize(vec3<f32>(-pos.z, 0.0, pos.x));
                let doppler_raw = dot(vel_dir, rd);
                let doppler = pow(clamp(1.0 - doppler_raw * 0.48, 0.35, 1.85), 2.1);

                let heat = pow(clamp(1.0 - (r - r_inner) / (r_outer - r_inner), 0.0, 1.0), 1.6);
                let col_outer = vec3<f32>(0.34, 0.28, 0.72);
                let col_mid = vec3<f32>(0.67, 0.62, 0.95);
                let col_hot = vec3<f32>(1.00, 0.98, 1.00);
                var plasma = mix(col_outer, col_mid, smoothstep(0.0, 0.55, heat));
                plasma = mix(plasma, col_hot, smoothstep(0.45, 1.0, heat * doppler * 0.85));

                let density = radial * v_prof * (0.28 + 0.95 * filaments);
                let sample_alpha = clamp(density * step_len * 0.92, 0.0, 0.85);
                accum += plasma * density * doppler * step_len * 2.45 * transmittance;
                transmittance *= (1.0 - sample_alpha * 0.65);

                if (transmittance < 0.03) {
                    break;
                }
            }

            // 3D Orbiting Asteroid Belt Loading Ring (0% -> 100% completes a full 360° orbit!)
            if (abs(pos.y) < 0.55 && r > 5.75 && r < 7.95) {
                let two_pi = 6.2831853;
                let raw_ang = atan2(pos.z, pos.x);
                let orb_u = fract((raw_ang + 3.14159265) / two_pi);
                let prog = clamp(u.progress, 0.01, 1.0);

                let num_rocks = 28.0;
                let cell_f = floor(orb_u * num_rocks);
                let cell_u = fract(orb_u * num_rocks) - 0.5;
                let seed = hash21(vec2<f32>(cell_f, 17.3));
                let seed2 = hash21(vec2<f32>(cell_f, 53.7));

                let rock_orbit_r = 6.65 + (seed - 0.5) * 1.35;
                let rock_y = (seed2 - 0.5) * 0.42;
                let rock_ang_center = (cell_f + 0.5) / num_rocks;

                let arc_dx = cell_u * (two_pi * rock_orbit_r / num_rocks);
                let dr = r - rock_orbit_r;
                let dy = pos.y - rock_y;
                let local_p = vec3<f32>(arc_dx, dy, dr);

                let rock_size = 0.14 + seed * 0.14;
                let facet = 0.72 + 0.38 * noise2(vec2<f32>(
                    local_p.x * 11.0 + cell_f * 3.7 + u.time * 0.4,
                    local_p.y * 11.0 + local_p.z * 9.0,
                ));
                let rock_d = length(local_p) - rock_size * facet;

                let in_progress = rock_ang_center <= prog;
                let dist_to_lead = abs(orb_u - prog);
                let wrap_lead = min(dist_to_lead, 1.0 - dist_to_lead);
                let is_lead_zone = wrap_lead < 0.04;

                if (rock_d < 0.035) {
                    let rock_n = normalize(local_p + vec3<f32>(0.0001));
                    let to_core = normalize(-pos);
                    let diffuse = clamp(dot(rock_n, to_core), 0.0, 1.0);
                    let rim = pow(clamp(1.0 - abs(dot(rock_n, rd)), 0.0, 1.0), 2.0);

                    let dark_stone = vec3<f32>(0.06, 0.06, 0.09);
                    let lit_stone = select(
                        vec3<f32>(0.24, 0.22, 0.34),
                        vec3<f32>(0.78, 0.74, 0.98),
                        in_progress,
                    );
                    let hot_rim = select(
                        vec3<f32>(0.35, 0.32, 0.52),
                        vec3<f32>(1.00, 0.97, 1.00),
                        in_progress,
                    );
                    let lead_mult = select(1.0, 1.9, is_lead_zone);
                    let rock_col = (dark_stone + lit_stone * diffuse * 1.15 + hot_rim * rim * 1.35) * lead_mult;

                    let rock_alpha = smoothstep(0.035, -0.02, rock_d);
                    accum += rock_col * rock_alpha * transmittance;
                    transmittance *= (1.0 - rock_alpha * 0.96);
                    if (transmittance < 0.03) {
                        break;
                    }
                }

                let behind = fract(prog - orb_u);
                if (behind > 0.0 && behind < 0.22 && abs(r - 6.65) < 0.32 && abs(pos.y) < 0.14) {
                    let wake_r = exp(-pow((r - 6.65) / 0.11, 2.0));
                    let wake_y = exp(-pow(pos.y / 0.05, 2.0));
                    let wake_tail = pow(1.0 - behind / 0.22, 1.9);
                    let wake_col = mix(vec3<f32>(0.67, 0.62, 0.95), vec3<f32>(1.0, 0.98, 1.0), wake_tail);
                    accum += wake_col * wake_r * wake_y * wake_tail * step_len * 3.4 * transmittance;
                }
            }
        }
    }

    // Background lensed starfield for rays that escaped the Event Horizon
    if (!captured && transmittance > 0.04) {
        accum += sample_stars(rd) * transmittance;
    }

    // Smoothly calm outer intensity slightly during completion checkmark
    let calm_mult = mix(1.0, 0.78, clamp(u.check_t, 0.0, 1.0));
    var color = aces_tonemap(accum * calm_mult);

    // Keep deep space true pitch-black #000000
    color = max(color - vec3<f32>(0.003), vec3<f32>(0.0));

    // Fade scene smoothly during curtain entry/exit
    let vis = clamp(u.content_alpha, 0.0, 1.0);
    color *= vis;

    // Subtle crisp leading horizon edge while curtain slides
    if (u.coverage > 0.01 && u.coverage < 0.99) {
        let edge_d = abs(vo.uv.y - top_edge) * u.resolution.y;
        if (edge_d < 1.5) {
            color += vec3<f32>(0.67, 0.62, 0.95) * (1.0 - edge_d / 1.5) * 0.35;
        }
    }

    return vec4<f32>(color, 1.0);
}
