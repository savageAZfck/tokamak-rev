// TOKAMAK-REV HQ demo: cinematic scene drawing.
use crate::gfx::*;

fn panel_header(c: &mut Canvas, pre: &Pre, x: f32, y: f32, w: f32, title: &str, sub: &str, accent: Col) {
    c.add_rect(x + 30.0, y + 32.0, 4.0, 30.0, accent, 1.0);
    c.text(x + 48.0, y + 50.0, 26.0, &pre.f_display, title, 0.9, WHITE, 0.98, Align::Left);
    c.text(x + 48.0, y + 78.0, 10.5, &pre.f_medium, sub, 1.2, MUTED, 0.92, Align::Left);
    c.add_rect(x + 30.0, y + 98.0, w - 60.0, 0.8, accent, 0.30);
}

struct RowSpec<'a> {
    label: &'a str,
    value: &'a str,
    vcol: Col,
    vk: f32,
}

fn receipt_row(
    c: &mut Canvas,
    pre: &Pre,
    x: f32,
    right: f32,
    y: f32,
    tl: f32,
    reveal: f32,
    row: &RowSpec,
    accent: Col,
) {
    let p = ease_out_cubic(((tl - reveal) / 0.40).max(0.0));
    if p <= 0.001 {
        return;
    }
    let alpha = p.min(1.0);
    let slide = (1.0 - p) * -12.0;
    c.rrect(x + slide, y + 11.0, 7.0, 7.0, 2.0, accent, 0.95 * alpha);
    c.text(x + 24.0 + slide, y + 20.0, 11.5, &pre.f_medium, row.label, 1.1, [0.62, 0.74, 0.87], 0.95 * alpha, Align::Left);
    c.text(right + slide, y + 20.5, 15.0, &pre.f_mono, row.value, 0.6, row.vcol, row.vk * alpha, Align::Right);
    c.add_rect(x, y + 42.0, right - x, 0.7, accent, 0.14 * alpha);
}

fn bar(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, frac: f32, accent: Col, marker: Option<f32>) {
    c.rrect(x, y, w, h, h * 0.5, [0.07, 0.11, 0.16], 0.92);
    c.rrect_stroke(x, y, w, h, h * 0.5, 0.8, [0.35, 0.48, 0.60], 0.30);
    let fw = (w * clamp01(frac)).max(0.0);
    if fw > 0.5 {
        c.rrect(x, y, fw.max(h), h, h * 0.5, accent, 0.82);
        c.rrect(x, y, fw.max(h), h * 0.45, h * 0.25, lerp3(accent, [1.0, 1.0, 1.0], 0.35), 0.35);
    }
    if let Some(t) = marker {
        let mx = x + w * clamp01(t);
        c.add_rect(mx - 1.0, y - 4.0, 2.0, h + 8.0, [1.0, 1.0, 1.0], 0.85);
    }
}

fn draw_stars(c: &mut Canvas, pre: &Pre, t: f32) {
    for s in &pre.stars {
        let tw = 0.62 + 0.38 * (t * s.speed + s.phase).sin();
        let col = match s.tint {
            0 => [0.72, 0.86, 1.0],
            1 => [1.0, 0.90, 0.78],
            _ => [0.86, 0.80, 1.0],
        };
        c.glow(s.x, s.y, s.rad * 3.8, col, s.bright * tw * 0.55);
    }
}

fn legend(c: &mut Canvas, pre: &Pre, x: f32, y: f32, col: Col, label: &str, alpha: f32) {
    let w = pre.f_mono.width(9.5, label, 0.8);
    c.text(x - w, y, 9.5, &pre.f_mono, label, 0.8, MUTED, 0.85 * alpha, Align::Left);
    c.glow(x - w - 14.0, y - 4.0, 7.0, col, 0.55 * alpha);
    c.rrect(x - w - 17.0, y - 7.0, 5.0, 5.0, 1.2, col, 0.95 * alpha);
}

fn tag_line(c: &mut Canvas, pre: &Pre, x: f32, y: f32, s: &str, col: Col, alpha: f32) {
    c.tag(x, y, 10.0, &pre.f_mono, s, col, alpha);
}

// ------------------------------------------------------------ scene 1: Grad-Shafranov 32x32

pub fn draw_scene1(c: &mut Canvas, pre: &Pre, tl: f32) {
    let accent = A1;
    let warm = [1.0, 0.56, 0.30];
    c.panel(PX, PY, PW, PH, accent);
    c.set_clip(PX + 2.0, PY + 2.0, PW - 4.0, PH - 4.0);
    let gx0 = PX + 70.0;
    let gy0 = PY + 66.0;
    let gw = PW - 140.0;
    let gh = PH - 132.0;
    c.glow(gx0 + gw * 0.52, gy0 + gh * 0.52, 500.0, [0.10, 0.24, 0.38], 0.16);

    // 32x32 equilibrium cell grid.
    for i in 0..=32 {
        let fx = gx0 + gw * i as f32 / 32.0;
        let fy = gy0 + gh * i as f32 / 32.0;
        c.add_rect(fx, gy0, 0.6, gh, [0.22, 0.36, 0.48], 0.14);
        c.add_rect(gx0, fy, gw, 0.6, [0.22, 0.36, 0.48], 0.14);
    }
    // Magnetic axis at grid cell (13,17), X-point at (28,16).
    let ax = gx0 + gw * 13.5 / 32.0;
    let ay = gy0 + gh * 17.5 / 32.0;
    let xp_x = gx0 + gw * 28.5 / 32.0;
    let xp_y = gy0 + gh * 16.5 / 32.0;
    // Flux surfaces: nested elongated Shafranov contours around the axis.
    for k in 0..7 {
        let rho = 0.16 + k as f32 * 0.115;
        let rx = gw * 0.215 * rho * 2.1;
        let ry = gh * 0.37 * rho * 1.20;
        let col = lerp3(accent, warm, (k as f32 / 6.0) * 0.70);
        let steps = 180;
        let mut prev: Option<(f32, f32)> = None;
        for s in 0..=steps {
            let th = s as f32 / steps as f32 * std::f32::consts::TAU;
            let tri = 0.16 * rho;
            let x = ax + rx * th.cos() + tri * 60.0 * (th * 1.0).sin() * rho;
            let y = ay - ry * th.sin() + 0.10 * ry * (th * 2.0).cos();
            // Pull the outer separatrix toward the lower-right X-point.
            let (mut x2, mut y2) = (x, y);
            if k == 6 {
                let w = smoothstep(0.55, 1.0, th.cos()) * smoothstep(0.15, -0.85, th.sin());
                x2 = x + (xp_x - x) * w * 0.62;
                y2 = y + (xp_y - y) * w * 0.62;
            }
            if let Some((px, py)) = prev {
                c.line(px, py, x2, y2, col, 0.62 + 0.05 * (k as f32), 1.2);
            }
            prev = Some((x2, y2));
        }
    }
    // Current channel core glow.
    let pr = 0.75 + 0.25 * pulse(tl, 0.8);
    c.glow(ax, ay, 130.0, warm, 0.22 * pr);
    c.ring(ax, ay, 18.0, 1.8, [1.0, 0.86, 0.60], 0.8 * pr);
    c.dot(ax, ay, 3.4, [1.0, 0.86, 0.58], 1.0);
    // Axis crosshair and tag.
    c.line(ax - 34.0, ay, ax - 14.0, ay, [1.0, 0.88, 0.62], 0.7, 1.2);
    c.line(ax + 14.0, ay, ax + 34.0, ay, [1.0, 0.88, 0.62], 0.7, 1.2);
    c.line(ax, ay - 34.0, ax, ay - 14.0, [1.0, 0.88, 0.62], 0.7, 1.2);
    c.line(ax, ay + 14.0, ax, ay + 34.0, [1.0, 0.88, 0.62], 0.7, 1.2);
    c.tag(ax - 100.0, ay - 44.0, 10.0, &pre.f_mono, "AXIS 433 (13,17)", [1.0, 0.88, 0.62], 0.92);
    // X-point marker.
    let xp = 0.70 + 0.30 * pulse(tl, 1.4);
    c.brackets(xp_x, xp_y, 22.0, ARED, 0.85 * xp, 10.0, 1.6);
    c.line(xp_x - 12.0, xp_y - 12.0, xp_x + 12.0, xp_y + 12.0, ARED, 0.8 * xp, 1.4);
    c.line(xp_x - 12.0, xp_y + 12.0, xp_x + 12.0, xp_y - 12.0, ARED, 0.8 * xp, 1.4);
    c.tag(xp_x - 190.0, xp_y + 40.0, 10.0, &pre.f_mono, "X-POINT 912 (28,16)", [1.0, 0.62, 0.56], 0.92);
    // q95 flux label ring.
    let qa = 0.9 + 0.1 * pulse(tl, 0.6);
    c.text(gx0 + 6.0, gy0 + gh - 8.0, 10.0, &pre.f_mono, "SEPARATRIX FLUX -12 / Q95 83 / FLUX MEAN 105", 0.6, [0.72, 0.88, 1.0], 0.88 * qa, Align::Left);
    tag_line(c, pre, PX + 26.0, PY + 34.0, "GRAD-SHAFRANOV 32x32 / X-POINT SEPARATRIX RECONSTRUCTION", [0.74, 0.92, 1.0], 0.92);
    legend(c, pre, PX + PW - 26.0, PY + 34.0, accent, "FLUX SURFACE", 1.0);
    legend(c, pre, PX + PW - 26.0, PY + 54.0, ARED, "X-POINT", 1.0);
    c.reset_clip();
    c.rrect_stroke(PX, PY, PW, PH, 16.0, 1.0, accent, 0.45);

    c.panel(RX, PY, RW, PH, accent);
    panel_header(c, pre, RX, PY, RW, "GRAD-SHAFRANOV", "32x32 FIXED-POINT EQUILIBRIUM SOLVER / 1,024 CELLS", accent);
    let rows = [
        RowSpec { label: "GRID CELLS", value: "1024", vcol: [0.76, 0.95, 1.0], vk: 0.95 },
        RowSpec { label: "GRID", value: "32 x 32", vcol: [0.76, 0.95, 1.0], vk: 0.95 },
        RowSpec { label: "MAGNETIC AXIS", value: "433 (13,17)", vcol: [0.76, 0.95, 1.0], vk: 0.95 },
        RowSpec { label: "X-POINT", value: "912 (28,16)", vcol: [1.0, 0.72, 0.66], vk: 0.96 },
        RowSpec { label: "SEPARATRIX FLUX", value: "-12", vcol: [0.76, 0.95, 1.0], vk: 0.95 },
        RowSpec { label: "SEPARATRIX CELLS", value: "3", vcol: [0.76, 0.95, 1.0], vk: 0.95 },
        RowSpec { label: "Q95", value: "83", vcol: [0.76, 0.95, 1.0], vk: 0.95 },
        RowSpec { label: "FLUX MEAN", value: "105", vcol: [0.76, 0.95, 1.0], vk: 0.95 },
        RowSpec { label: "REWIND MAX DELTA", value: "0", vcol: A4, vk: 0.98 },
    ];
    let x = RX + 36.0;
    let right = RX + RW - 36.0;
    for (i, row) in rows.iter().enumerate() {
        receipt_row(c, pre, x, right, PY + 110.0 + i as f32 * 47.0, tl, 0.40 + i as f32 * 0.26, row, accent);
    }
    let yy = PY + 552.0;
    let iters = 120 + (tl * 260.0) as i32;
    c.text(x, yy + 16.0, 10.5, &pre.f_medium, "SOLVER ITERATION", 1.2, MUTED, 0.9, Align::Left);
    c.text(right, yy + 18.0, 18.0, &pre.f_mono, &format!("{:06}", iters), 0.8, [0.82, 0.96, 1.0], 0.95, Align::Right);
    bar(c, x, yy + 30.0, right - x, 10.0, clamp01(0.55 + tl * 0.05), accent, None);
    c.text(x, yy + 64.0, 9.5, &pre.f_mono, "FLUX RESIDUAL 0.000 / EXACT REWIND MAX DELTA 0", 0.5, [0.60, 0.82, 0.94], 0.90, Align::Left);
    let chip_y = yy + 78.0;
    c.rrect(x, chip_y, right - x, 26.0, 7.0, mulc(accent, 0.10), 0.85);
    c.rrect_stroke(x, chip_y, right - x, 26.0, 7.0, 0.8, accent, 0.35);
    c.text(x + 12.0, chip_y + 17.5, 10.0, &pre.f_mono, "GATES 173,504 / ANE TICK 71.8 US / LANDAUER 0.000E0 J", 0.5, [0.80, 0.93, 1.0], 0.92, Align::Left);

    c.text(64.0, 900.0, 11.0, &pre.f_mono, "GS 32x32: AXIS 433 / X-POINT 912 / Q95 83 / REWIND MAX DELTA 0 / RECOVERED 1", 0.6, [0.58, 0.80, 0.92], 0.88, Align::Left);
    c.text(64.0, 926.0, 10.0, &pre.f_medium, "FIXED-POINT EQUILIBRIUM RECONSTRUCTION / ZERO EXTERNAL SCIENTIFIC LIBRARIES", 1.4, DIM, 0.9, Align::Left);
}

// ------------------------------------------------------------ scene 2: MHD 4096 + RMP

fn torus_pt(u: f32, v: f32, big_r: f32, r: f32) -> [f32; 3] {
    let rr = big_r + r * u.cos();
    [rr * v.cos(), r * u.sin(), rr * v.sin()]
}

pub fn draw_scene2(c: &mut Canvas, pre: &Pre, tl: f32) {
    let accent = A3;
    let hot = [1.0, 0.48, 0.28];
    let cx = PX + PW * 0.5;
    let cy = PY + PH * 0.55;
    let vr = 0.30 + tl * 0.075;
    let vt = 0.52 + 0.04 * (tl * 0.3).sin();
    let sc = 148.0;
    c.panel(PX, PY, PW, PH, accent);
    c.set_clip(PX + 2.0, PY + 2.0, PW - 4.0, PH - 4.0);
    c.glow(cx, cy, 520.0, [0.08, 0.28, 0.20], 0.17);
    // RMP damping: island amplitude decays after the first third of the scene.
    let u = ease_in_out(tl / 8.5);
    let amp = 0.95 * (1.0 - smoothstep(0.18, 0.78, u)) + 0.05;
    let rmp_on = smoothstep(0.12, 0.28, u);

    // Torus wireframe: 8 poloidal x 16 toroidal loops.
    for i in 0..8 {
        let v = i as f32 / 8.0 * std::f32::consts::TAU + 0.1;
        let mut prev: Option<(f32, f32, f32)> = None;
        for s in 0..=28 {
            let uu = s as f32 / 28.0 * std::f32::consts::TAU;
            let p = torus_pt(uu, v, 1.62, 0.52);
            let q = project_view(p, vr, vt, cx, cy, sc);
            if let Some(pp) = prev {
                let depth = 0.38 + 0.55 * clamp01((pp.2 + 0.8) * 0.62);
                c.line(pp.0, pp.1, q.0, q.1, [0.30, 0.82, 0.66], 0.26 * depth, 0.95);
            }
            prev = Some(q);
        }
    }
    for i in 0..16 {
        let v = i as f32 / 16.0 * std::f32::consts::TAU;
        let mut prev: Option<(f32, f32, f32)> = None;
        for s in 0..=14 {
            let uu = s as f32 / 14.0 * std::f32::consts::TAU;
            let p = torus_pt(uu, v, 1.62, 0.52);
            let q = project_view(p, vr, vt, cx, cy, sc);
            if let Some(pp) = prev {
                let depth = 0.35 + 0.55 * clamp01((pp.2 + 0.8) * 0.62);
                c.line(pp.0, pp.1, q.0, q.1, [0.34, 0.66, 0.92], 0.22 * depth, 0.95);
            }
            prev = Some(q);
        }
    }
    // Helical field line with tearing-mode island perturbation.
    let mut prev: Option<(f32, f32, f32)> = None;
    for s in 0..=260 {
        let w = s as f32 / 260.0 * std::f32::consts::TAU;
        let v = w * 2.0 + tl * 0.55;
        let uu = w * 3.0 + 0.25 * amp * (w * 2.0 + tl * 1.4).sin();
        let r = 0.52 + 0.075 * amp * (w * 2.0 + 0.6).cos();
        let p = torus_pt(uu, v, 1.62, r);
        let q = project_view(p, vr, vt, cx, cy, sc);
        if let Some(pp) = prev {
            let hot_k = 0.55 * amp;
            let col = lerp3([0.42, 0.92, 1.0], hot, hot_k);
            c.line(pp.0, pp.1, q.0, q.1, col, 0.42 + 0.3 * amp, 1.5);
        }
        prev = Some(q);
    }
    // Magnetic island hotspot on the low-field outer side.
    let isl_ph = tl * 0.65;
    for k in 0..5 {
        let w = k as f32 * 0.16 + isl_ph;
        let v = w;
        let uu = std::f32::consts::PI + 0.18 * amp * (k as f32 * 2.1 + tl * 1.4).sin();
        let p = torus_pt(uu, v, 1.66, 0.56);
        let q = project_view(p, vr, vt, cx, cy, sc);
        c.dot(q.0, q.1, 3.2, hot, (0.55 + 0.45 * pulse(tl, 1.2)) * amp.max(0.25));
    }
    // Two MeshNode shards: seam plane at toroidal angle 0 (x = 1.62 ring).
    let seam_pts: [(f32, f32); 4] = [
        project_view([1.10, -0.62, 0.0], vr, vt, cx, cy, sc).to_xy(),
        project_view([2.14, -0.62, 0.0], vr, vt, cx, cy, sc).to_xy(),
        project_view([2.14, 0.62, 0.0], vr, vt, cx, cy, sc).to_xy(),
        project_view([1.10, 0.62, 0.0], vr, vt, cx, cy, sc).to_xy(),
    ];
    for i in 0..4 {
        c.line(seam_pts[i].0, seam_pts[i].1, seam_pts[(i + 1) % 4].0, seam_pts[(i + 1) % 4].1, A2, 0.42, 1.0);
    }
    let seam_lbl = project_view([1.62, 0.72, 0.0], vr, vt, cx, cy, sc);
    c.tag(seam_lbl.0 - 90.0, seam_lbl.1 - 14.0, 9.5, &pre.f_mono, "SHARD SEAM / 512 CELLS", A2, 0.88);
    // RMP feedback coils pulsing in around the vessel.
    for i in 0..6 {
        let a = i as f32 / 6.0 * std::f32::consts::TAU + 0.4;
        let p = torus_pt(std::f32::consts::PI * 0.5, a, 2.18, 0.0);
        let q = project_view(p, vr, vt, cx, cy, sc);
        let pk = 0.45 + 0.55 * pulse(tl * 1.6 + i as f32 * 0.4, 0.6);
        c.rrect(q.0 - 7.0, q.1 - 7.0, 14.0, 14.0, 3.0, mulc(accent, 0.35 + 0.35 * rmp_on), 0.75);
        c.glow(q.0, q.1, 26.0, accent, 0.32 * rmp_on * pk);
    }
    let rmp_lbl = project_view(torus_pt(0.0, 0.5, 2.30, 0.0), vr, vt, cx, cy, sc);
    c.tag((rmp_lbl.0 - 60.0).max(PX + 26.0), (rmp_lbl.1 - 46.0).max(PY + 80.0), 9.5, &pre.f_mono, "RMP COILS / FEEDBACK ON", A3, 0.90 * (0.35 + 0.55 * rmp_on));
    // Tekamap / island amplitude readout inside viewport.
    c.text(PX + 28.0, PY + PH - 62.0, 9.5, &pre.f_mono, "ISLAND AMPLITUDE", 0.8, [0.55, 0.72, 0.84], 0.88, Align::Left);
    bar(c, PX + 28.0, PY + PH - 50.0, 330.0, 8.0, amp, lerp3(hot, A3, 1.0 - amp), None);
    c.text(PX + 378.0, PY + PH - 42.0, 11.0, &pre.f_mono, &format!("{:.2}", amp), 0.6, lerp3(hot, A3, 1.0 - amp), 0.95, Align::Left);
    tag_line(c, pre, PX + 26.0, PY + 34.0, "MHD 4096 / 8x16x32 LATTICE / TWO MUTUALLY-WITNESSED SHARDS", [0.78, 0.96, 0.86], 0.92);
    legend(c, pre, PX + PW - 26.0, PY + 34.0, hot, "TEARING ISLAND", 1.0);
    legend(c, pre, PX + PW - 26.0, PY + 54.0, A2, "SHARD SEAM", 1.0);
    c.reset_clip();
    c.rrect_stroke(PX, PY, PW, PH, 16.0, 1.0, accent, 0.45);

    c.panel(RX, PY, RW, PH, accent);
    panel_header(c, pre, RX, PY, RW, "MHD 4096 + RMP", "3D REVERSIBLE MHD LATTICE / M=2 N=1 TEARING MODE FEEDBACK", accent);
    let rows = [
        RowSpec { label: "GRID CELLS", value: "4096", vcol: [0.84, 1.0, 0.92], vk: 0.95 },
        RowSpec { label: "LATTICE", value: "8 x 16 x 32", vcol: [0.84, 1.0, 0.92], vk: 0.95 },
        RowSpec { label: "SHARDS", value: "2 x 2048 CELLS", vcol: [0.84, 1.0, 0.92], vk: 0.95 },
        RowSpec { label: "SEAM PLANE", value: "512 CELLS", vcol: [0.96, 0.82, 1.0], vk: 0.95 },
        RowSpec { label: "SEAM FLUX DELTA", value: "0", vcol: A4, vk: 0.98 },
        RowSpec { label: "DIV B MAX", value: "0", vcol: A4, vk: 0.98 },
        RowSpec { label: "WITNESS", value: "MUTUAL_SHA256", vcol: [0.84, 1.0, 0.92], vk: 0.95 },
        RowSpec { label: "TAMPER DETECTED", value: "1", vcol: [0.84, 1.0, 0.92], vk: 0.95 },
        RowSpec { label: "GATES / SHARD", value: "239,040", vcol: [0.78, 0.94, 1.0], vk: 0.95 },
    ];
    let x = RX + 36.0;
    let right = RX + RW - 36.0;
    for (i, row) in rows.iter().enumerate() {
        receipt_row(c, pre, x, right, PY + 110.0 + i as f32 * 47.0, tl, 0.40 + i as f32 * 0.26, row, accent);
    }
    let yy = PY + 552.0;
    c.text(x, yy + 16.0, 10.5, &pre.f_medium, "MIRNOV PHASE LOCK", 1.2, MUTED, 0.9, Align::Left);
    c.text(right, yy + 18.0, 15.0, &pre.f_mono, "LOCKED / 8 CROSSINGS", 0.6, A3, 0.96, Align::Right);
    bar(c, x, yy + 30.0, right - x, 10.0, 1.0, A3, None);
    c.text(x, yy + 62.0, 10.0, &pre.f_mono, "ISLAND DAMPED / AMPLITUDE 0.94 -> 0.05 / RMP LOCKED", 0.5, [0.86, 0.97, 0.82], 0.90, Align::Left);
    let chip_y = yy + 78.0;
    c.rrect(x, chip_y, right - x, 26.0, 7.0, mulc(accent, 0.10), 0.85);
    c.rrect_stroke(x, chip_y, right - x, 26.0, 7.0, 0.8, accent, 0.35);
    c.text(x + 12.0, chip_y + 17.5, 10.0, &pre.f_mono, "SHARD ANE 190.2/193.5 US / BOUNDARY FLUX CONTINUITY 1", 0.5, [0.82, 0.96, 0.88], 0.92, Align::Left);

    c.text(64.0, 900.0, 11.0, &pre.f_mono, "MHD 4096: SEAM DELTA 0 / DIV B 0 / WITNESS VERIFIED 1 / TAMPER DETECTED 1 / REWIND DELTA 0", 0.6, [0.72, 0.98, 0.78], 0.88, Align::Left);
    c.text(64.0, 926.0, 10.0, &pre.f_medium, "TWO SHARDS / 512-CELL SEAM / SHA-256 MUTUAL WITNESS / ZERO SNAPSHOTS", 1.4, DIM, 0.9, Align::Left);
}

trait ToXY {
    fn to_xy(self) -> (f32, f32);
}
impl ToXY for (f32, f32, f32) {
    fn to_xy(self) -> (f32, f32) {
        (self.0, self.1)
    }
}

// ------------------------------------------------------------ scene 3: real-shot replay + suppression

pub fn draw_scene3(c: &mut Canvas, pre: &Pre, tl: f32) {
    let accent = [1.0, 0.72, 0.30];
    let red = [1.0, 0.38, 0.32];
    let u = clamp01(tl / 7.2);
    let t_ms = u * 205.0;
    c.panel(PX, PY, PW, PH, accent);
    c.set_clip(PX + 2.0, PY + 2.0, PW - 4.0, PH - 4.0);
    let x0 = PX + 60.0;
    let x1 = PX + PW - 60.0;
    let y0 = PY + 130.0;
    let y1 = PY + PH - 120.0;
    let w = x1 - x0;
    let h = y1 - y0;
    let bands = 4.0f32;
    let bh = h / bands;
    // Channel bands + labels.
    let names = ["IP / PLASMA CURRENT", "DB_THETA/DT / MIRNOV", "V_LOOP / FLUX LOOP", "RADIATION / LOCK"];
    let cols = [A1, [1.0, 0.72, 0.30], red, [0.80, 0.62, 1.0]];
    for b in 0..4 {
        let by = y0 + b as f32 * bh;
        c.add_rect(x0, by + bh - 1.0, w, 0.7, [0.30, 0.44, 0.56], 0.30);
        c.text(x0 + 6.0, by + 22.0, 9.5, &pre.f_mono, &format!("CH{}  {}", b + 1, names[b]), 0.7, cols[b], 0.88, Align::Left);
    }
    // Time ticks every 25 ms.
    for i in 0..=8 {
        let ms = i as f32 * 25.0;
        let tx = x0 + w * ms / 205.0;
        c.add_rect(tx, y0, 0.7, h, [0.26, 0.38, 0.50], 0.18);
        c.text(tx, y1 + 22.0, 9.0, &pre.f_mono, &format!("{}ms", ms as i32), 0.4, DIM, 0.9, Align::Center);
    }
    // Event markers: trigger 54.1 ms, TQ 153.6 ms, lead 99.5 ms.
    let trig_x = x0 + w * 54.1 / 205.0;
    let tq_x = x0 + w * 153.6 / 205.0;
    c.add_rect(trig_x, y0 - 12.0, 1.4, h + 14.0, [0.60, 0.95, 0.78], 0.55);
    c.add_rect(tq_x, y0 - 12.0, 1.4, h + 14.0, red, 0.65);
    c.tag(trig_x - 48.0, y0 - 18.0, 9.5, &pre.f_mono, "TRIGGER 54.1MS", [0.72, 0.98, 0.80], 0.92);
    c.tag(tq_x - 36.0, y0 - 18.0, 9.5, &pre.f_mono, "TQ 153.6MS", [1.0, 0.62, 0.56], 0.92);
    // Waveforms revealed up to the playhead.
    let samples = 360usize;
    for b in 0..4 {
        let by = y0 + b as f32 * bh;
        let mid = by + bh * 0.64;
        let mut prev: Option<(f32, f32)> = None;
        for i in 0..=samples {
            let f = i as f32 / samples as f32;
            let ms = f * 205.0;
            let x = x0 + w * f;
            let v: f32 = match b {
                0 => {
                    // Plasma current: flat, small noise, then quenches at TQ.
                    let noise = 0.03 * (ms * 0.9).sin() + 0.02 * (ms * 2.3).sin();
                    let mut cur = 0.62 + noise;
                    if ms > 153.6 { cur *= (1.0 - 0.85 * smoothstep(153.6, 168.0, ms)).max(0.05); }
                    cur
                }
                1 => {
                    // Mirnov: growing 2/1 mode oscillations that peak before TQ.
                    let g = smoothstep(30.0, 150.0, ms);
                    let os = (ms * 0.42).sin() * 0.55 + (ms * 0.67 + 0.8).sin() * 0.25;
                    let mut a = (0.06 + 0.55 * g) * os;
                    if ms > 54.1 && ms < 153.6 { a *= 0.55; }
                    a
                }
                2 => {
                    // Loop voltage: spike approaching TQ.
                    let spike = (-(ms - 150.0) * (ms - 150.0) / 160.0).exp();
                    let base = 0.10 * (ms * 0.17).sin() + 0.05;
                    base + 0.72 * spike
                }
                _ => {
                    // Flux-lock channel: phase-locked DP pulses near trigger.
                    let pulse = if ms > 50.0 && ms < 110.0 { ((ms - 50.0) * 0.55).sin().abs() * 0.55 } else { 0.0 };
                    0.18 * (ms * 0.11).sin() + pulse
                }
            };
            let y = mid - v * bh * 0.46;
            if let Some((px, py)) = prev {
                if ms <= t_ms {
                    let reveal = 1.0 - 0.65 * smoothstep(45.0, 0.0, t_ms - ms);
                    c.line(px, py, x, y, cols[b], 0.62 * reveal, 1.25);
                }
            }
            prev = Some((x, y));
        }
    }
    // Playhead.
    if u > 0.0 && u < 1.0 {
        let phx = x0 + w * u;
        let pk = 0.75 + 0.25 * pulse(tl, 3.0);
        c.add_rect(phx - 1.0, y0 - 4.0, 2.0, h + 6.0, [1.0, 1.0, 1.0], 0.85 * pk);
        c.glow(phx, y0 + h * 0.5, 46.0, accent, 0.35 * pk);
    }
    // Suppression banner after trigger passes.
    if t_ms >= 54.1 {
        let a = smoothstep(54.1, 62.0, t_ms);
        c.tag(x0 + 14.0, y1 + 54.0, 10.0, &pre.f_mono, "SUPPRESSION AHEAD OF TQ / LEAD 99.5 MS / DISRUPTION SUPPRESSED", [0.72, 0.98, 0.80], 0.94 * a);
    } else {
        c.tag(x0 + 14.0, y1 + 54.0, 10.0, &pre.f_mono, "INGESTING SHOT / 4 CHANNELS / 2048 SAMPLES AT 10 KHZ", [0.94, 0.84, 0.62], 0.88);
    }
    tag_line(c, pre, PX + 26.0, PY + 34.0, "REAL SHOT INGESTION / DETERMINISTIC REPLAY / PRE-TQ SUPPRESSION", [0.98, 0.88, 0.78], 0.92);
    legend(c, pre, PX + PW - 26.0, PY + 34.0, A1, "PLASMA CURRENT", 1.0);
    legend(c, pre, PX + PW - 26.0, PY + 54.0, red, "QUENCH", 1.0);
    c.reset_clip();
    c.rrect_stroke(PX, PY, PW, PH, 16.0, 1.0, accent, 0.45);

    c.panel(RX, PY, RW, PH, accent);
    panel_header(c, pre, RX, PY, RW, "REAL-SHOT REPLAY", "SHOT INGESTOR / MIRNOV PHASE LOCK / PRE-TQ SUPPRESSION", accent);
    let rows = [
        RowSpec { label: "CHANNELS", value: "4", vcol: [1.0, 0.94, 0.84], vk: 0.95 },
        RowSpec { label: "SAMPLES", value: "2048 @ 10 KHZ", vcol: [1.0, 0.94, 0.84], vk: 0.95 },
        RowSpec { label: "SHOT FORMAT", value: "TKSH 32,804 B", vcol: [1.0, 0.94, 0.84], vk: 0.95 },
        RowSpec { label: "METADATA VERIFIED", value: "1", vcol: [1.0, 0.94, 0.84], vk: 0.95 },
        RowSpec { label: "MIRNOV CROSSINGS", value: "25", vcol: [0.78, 0.94, 1.0], vk: 0.95 },
        RowSpec { label: "PHASE LOCK", value: "1 / 1000 PERMILLE", vcol: [0.78, 0.94, 1.0], vk: 0.95 },
        RowSpec { label: "NOISE FLOOR", value: "1822", vcol: [0.78, 0.94, 1.0], vk: 0.95 },
        RowSpec { label: "TRIGGER / TQ", value: "54.1 / 153.6 MS", vcol: [0.78, 0.94, 1.0], vk: 0.95 },
        RowSpec { label: "SUPPRESSION LEAD", value: "99.5 MS", vcol: A4, vk: 0.98 },
    ];
    let x = RX + 36.0;
    let right = RX + RW - 36.0;
    for (i, row) in rows.iter().enumerate() {
        receipt_row(c, pre, x, right, PY + 110.0 + i as f32 * 47.0, tl, 0.40 + i as f32 * 0.26, row, accent);
    }
    let yy = PY + 552.0;
    let (st, stc) = if t_ms < 30.0 {
        ("INGESTING SHOT", [0.80, 0.86, 0.94])
    } else if t_ms < 54.1 {
        ("PHASE LOCK ACQUIRED", A4)
    } else if t_ms < 153.6 {
        ("PRE-TQ SUPPRESSION ACTIVE", [0.72, 0.98, 0.80])
    } else {
        ("DISRUPTION SUPPRESSED", A3)
    };
    c.text(x, yy + 30.0, 22.0, &pre.f_display, st, 1.2, stc, 0.96, Align::Left);
    c.text(x, yy + 68.0, 9.5, &pre.f_mono, "DISRUPTION SUPPRESSED 1 / I64 WRAP EVENTS 0 / OVERFLOW 0", 0.5, [0.86, 0.96, 0.84], 0.90, Align::Left);
    let chip_y = yy + 82.0;
    c.rrect(x, chip_y, right - x, 26.0, 7.0, mulc(accent, 0.10), 0.85);
    c.rrect_stroke(x, chip_y, right - x, 26.0, 7.0, 0.8, accent, 0.35);
    c.text(x + 12.0, chip_y + 17.5, 10.0, &pre.f_mono, "ENC REACTOR / DP EPS 1.5 <= 2.0 / WRONG-KEY COLLISIONS 0", 0.5, [1.0, 0.92, 0.82], 0.92, Align::Left);

    c.text(64.0, 900.0, 11.0, &pre.f_mono, "TRIGGER 54.1 MS / TQ 153.6 MS / LEAD 99.5 MS / 25 MIRNOV CROSSINGS / PHASE LOCK 1", 0.6, [1.0, 0.88, 0.72], 0.88, Align::Left);
    c.text(64.0, 926.0, 10.0, &pre.f_medium, "PURE-RUST SHOT INGESTOR / DETERMINISTIC FIXED-POINT REPLAY / ZERO WRAP EVENTS", 1.4, DIM, 0.9, Align::Left);
}

// ------------------------------------------------------------ scene 4: exact rewind

fn island_amp(tick: f32) -> f32 {
    // Deterministic island amplitude envelope, ticks 0..24.
    0.94 * (-(tick.max(0.0)) * 0.16).exp() + 0.05 + 0.08 * (tick * 1.3).sin() * (-tick * 0.10).exp()
}

pub fn draw_scene4(c: &mut Canvas, pre: &Pre, tl: f32) {
    let going_back = tl >= 3.6 && tl < 7.2;
    let recovered = tl >= 7.2;
    let accent = if recovered {
        A3
    } else if going_back {
        A2
    } else {
        A4
    };
    let tick_a = if tl < 3.6 {
        tl / 3.6 * 24.0
    } else if tl < 7.2 {
        24.0 - (tl - 3.6) / 3.6 * 24.0
    } else {
        0.0
    };
    let tick = tick_a.max(0.0).min(24.0);
    c.panel(PX, PY, PW, PH, accent);
    c.set_clip(PX + 2.0, PY + 2.0, PW - 4.0, PH - 4.0);
    c.glow(PX + PW * 0.5, PY + 380.0, 520.0, [0.16, 0.10, 0.28], 0.13);

    // Reactor core pipeline: 4 stages.
    let stages = [
        ("GS 32x32", "EQUILIBRIUM"),
        ("TOKAMAP", "CHAOS MAP"),
        ("VDE", "HOLD"),
        ("MHD + RMP", "STABILIZE"),
    ];
    let sx0 = PX + 70.0;
    let sw = 228.0;
    let sy = PY + 76.0;
    for i in 0..4 {
        let x = sx0 + i as f32 * (sw + 20.0);
        let active = ((tick as usize) / 6) == i || recovered;
        let col = if active { accent } else { [0.34, 0.46, 0.58] };
        c.rrect(x, sy, sw, 72.0, 12.0, [0.02, 0.035, 0.06], 0.80);
        c.rrect_topglow(x, sy, sw, 72.0, 12.0, col, 0.16);
        c.rrect_stroke(x, sy, sw, 72.0, 12.0, 1.0, col, 0.55);
        c.text(x + 18.0, sy + 32.0, 14.0, &pre.f_display, stages[i].0, 0.8, lerp3(col, WHITE, 0.45), 0.96, Align::Left);
        c.text(x + 18.0, sy + 56.0, 9.0, &pre.f_mono, stages[i].1, 1.0, MUTED, 0.9, Align::Left);
        if i < 3 {
            let ax = x + sw + 2.0;
            c.add_rect(ax, sy + 35.0, 16.0, 1.2, accent, 0.7);
            c.line(ax + 12.0, sy + 31.0, ax + 16.0, sy + 35.5, accent, 0.7, 1.2);
            c.line(ax + 12.0, sy + 40.0, ax + 16.0, sy + 35.5, accent, 0.7, 1.2);
        }
    }
    // Rewind graph.
    let gx0 = PX + 76.0;
    let gx1 = PX + PW - 76.0;
    let gy0 = PY + 196.0;
    let gy1 = PY + PH - 116.0;
    let gw = gx1 - gx0;
    let gh = gy1 - gy0;
    for i in 0..=6 {
        let yy = gy0 + gh * i as f32 / 6.0;
        c.add_rect(gx0, yy, gw, 0.7, [0.28, 0.40, 0.52], 0.20);
    }
    for i in 0..=24 {
        let xx = gx0 + gw * i as f32 / 24.0;
        c.add_rect(xx, gy0, 0.7, gh, [0.28, 0.40, 0.52], 0.14);
    }
    // Full faint curve + bright traveled trail.
    let val = |t: f32| -> f32 { island_amp(t) };
    let mut prev_full: Option<(f32, f32)> = None;
    for i in 0..=240 {
        let t = i as f32 / 240.0 * 24.0;
        let x = gx0 + gw * t / 24.0;
        let y = gy1 - (val(t) / 1.1) * gh;
        if let Some((px, py)) = prev_full {
            c.line(px, py, x, y, accent, 0.16, 0.9);
        }
        prev_full = Some((x, y));
    }
    let trail_start = if going_back { (tick + 4.0).min(24.0) } else { (tick - 4.0).max(0.0) };
    let trail_end = if going_back { tick } else { tick };
    let lo = trail_start.min(trail_end);
    let hi = trail_start.max(trail_end);
    let mut prev_t: Option<(f32, f32)> = None;
    for i in 0..=120 {
        let t = lo + (hi - lo) * i as f32 / 120.0;
        let x = gx0 + gw * t / 24.0;
        let y = gy1 - (val(t) / 1.1) * gh;
        if let Some((px, py)) = prev_t {
            c.line(px, py, x, y, accent, 0.78, 2.0);
        }
        prev_t = Some((x, y));
    }
    // Current tick marker.
    let mx = gx0 + gw * tick / 24.0;
    let my = gy1 - (val(tick) / 1.1) * gh;
    c.ring(mx, my, 18.0, 2.0, accent, 0.85);
    c.dot(mx, my, 4.0, lerp3(accent, WHITE, 0.45), 1.0);
    // Seed-origin marker at tick 0.
    let oy = gy1 - (val(0.0) / 1.1) * gh;
    let pr = 0.7 + 0.3 * pulse(tl, 0.9);
    c.ring(gx0, oy, 22.0 + if recovered { 5.0 * pr } else { 0.0 }, 2.0, if recovered { A3 } else { accent }, 0.7 * pr);
    c.tag(gx0 + 30.0, (gy0 + 26.0).max(oy - 44.0), 9.5, &pre.f_mono, if recovered { "SEED ORIGIN MATCH / TICK 0" } else { "SEED ISLAND ORIGIN / TICK 0" }, if recovered { A3 } else { accent }, 0.92);
    c.text(gx0, gy0 - 12.0, 9.5, &pre.f_mono, "ISLAND AMPLITUDE / 24-TICK HORIZON", 0.7, MUTED, 0.88, Align::Left);
    c.text(gx1, gy0 - 12.0, 9.5, &pre.f_mono, &format!("TICK {:02} / 24", tick.round() as i32), 0.7, [0.78, 0.88, 1.0], 0.9, Align::Right);

    let bottom_tag = if tl < 3.6 {
        ("FORWARD TRACE / SEED ISLAND GROWTH / RMP RESPONSE", [0.90, 0.94, 0.98])
    } else if going_back {
        ("REVERSE REPLAY / LIFO TRACE TO SEED TICK", [1.0, 0.72, 0.96])
    } else {
        ("SEED ISLAND ONSET ISOLATED / EXACT MATCH", [0.72, 0.98, 0.78])
    };
    tag_line(c, pre, PX + 26.0, PY + PH - 28.0, bottom_tag.0, bottom_tag.1, 0.92);
    tag_line(c, pre, PX + 26.0, PY + 34.0, "REVERSE-TIME REWIND / ZERO STORED SNAPSHOTS", [0.95, 0.90, 0.78], 0.90);
    legend(c, pre, PX + PW - 26.0, PY + 34.0, accent, "EXACT MAP TRACE", 1.0);
    c.reset_clip();
    c.rrect_stroke(PX, PY, PW, PH, 16.0, 1.0, accent, 0.45);

    c.panel(RX, PY, RW, PH, accent);
    panel_header(c, pre, RX, PY, RW, "BIT-EXACT REWIND", "ZERO CHECKPOINTS / REACTOR CORE 235 LANES / EXACT UNCALL", accent);
    let rows = [
        RowSpec { label: "REACTOR CORE LANES", value: "235", vcol: [0.92, 0.90, 1.0], vk: 0.95 },
        RowSpec { label: "CORE GATES", value: "242,049", vcol: [0.92, 0.90, 1.0], vk: 0.95 },
        RowSpec { label: "COIL REVTRAIN STATE", value: "4 MiB / UNLEARN 0", vcol: [0.92, 0.90, 1.0], vk: 0.95 },
        RowSpec { label: "WALL MARGIN RESTORED", value: "200", vcol: [0.92, 0.90, 1.0], vk: 0.95 },
        RowSpec { label: "ELM GIANT PREVENTED", value: "1 / 7 PULSES", vcol: A4, vk: 0.98 },
        RowSpec { label: "SEU DETECTED / HEALED", value: "3 / 3", vcol: A4, vk: 0.98 },
        RowSpec { label: "STATE RECOVERED", value: "1", vcol: if recovered { A3 } else { [0.48, 0.60, 0.70] }, vk: if recovered { 1.0 } else { 0.7 } },
    ];
    let x = RX + 36.0;
    let right = RX + RW - 36.0;
    for (i, row) in rows.iter().enumerate() {
        receipt_row(c, pre, x, right, PY + 110.0 + i as f32 * 47.0, tl, 0.30 + i as f32 * 0.22, row, accent);
    }
    c.text(RX + RW * 0.5, PY + 462.0, 23.0, &pre.f_mono, "MAX|DELTA| = 0.000000", 0.9, [1.0, 0.86, 0.50], 0.97, Align::Center);
    c.add_rect(x, PY + 478.0, right - x, 0.8, accent, 0.22);
    let (st, stc) = if recovered {
        ("STATE RECOVERED", A3)
    } else if going_back {
        ("<<< REWIND", A2)
    } else {
        ("FORWARD >>>", A4)
    };
    c.text(x, PY + 528.0, 23.0, &pre.f_display, st, 1.3, stc, 0.97, Align::Left);
    c.text(right, PY + 528.0, 15.0, &pre.f_mono, &format!("TICK {:02} / 24", tick.round() as i32), 0.6, [0.74, 0.84, 0.96], 0.92, Align::Right);
    bar(c, x, PY + 548.0, right - x, 10.0, tick / 24.0, stc, None);
    if recovered {
        let a = 0.75 + 0.25 * pulse(tl, 1.6);
        c.text(x, PY + 596.0, 9.5, &pre.f_mono, "ZERO STORED SNAPSHOTS / UNCALL REVERSAL", 0.7, A3, a, Align::Left);
    } else {
        c.text(x, PY + 596.0, 9.5, &pre.f_mono, "REVCHECK MAX DELTA 0 / NO STATE LOSS", 0.7, [0.60, 0.72, 0.86], 0.88, Align::Left);
    }

    c.text(64.0, 900.0, 11.0, &pre.f_mono, "VERILOG == COYOTE VM == HWX ANE / GARBAGE 0 / LANDAUER 0.000E0 J / MAX DELTA 0.000000", 0.6, [0.90, 0.82, 0.66], 0.88, Align::Left);
    c.text(64.0, 926.0, 10.0, &pre.f_medium, "BIT-EXACT REWIND / REACTOR CORE 235 LANES / SEED ISLAND ONSET ISOLATED", 1.4, DIM, 0.9, Align::Left);
}

// ------------------------------------------------------------ intro / outro

pub fn draw_intro(c: &mut Canvas, pre: &Pre, tl: f32) {
    let p = ease_out_cubic(((tl - 0.15) / 1.0).max(0.0));
    let out = 1.0 - smoothstep(2.35, 2.95, tl);
    let cx = 960.0;
    let cy = 540.0;
    // Plasma flux loops behind the title.
    for k in 0..5 {
        let rho = 0.45 + k as f32 * 0.17;
        let rx = 330.0 * rho * 2.0;
        let ry = 250.0 * rho * 1.15;
        let mut prev: Option<(f32, f32)> = None;
        for s in 0..=140 {
            let th = s as f32 / 140.0 * std::f32::consts::TAU + tl * 0.14;
            let x = cx + rx * th.cos() + 40.0 * rho * (th * 2.0).sin();
            let y = cy - 40.0 + ry * th.sin();
            if let Some((px, py)) = prev {
                let col = lerp3(A1, [1.0, 0.56, 0.30], (k as f32 / 4.0) * 0.6);
                c.line(px, py, x, y, col, 0.15 * p * out, 1.0);
            }
            prev = Some((x, y));
        }
    }
    for i in 0..8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU + tl * 0.5;
        let x = cx + 520.0 * a.cos() * (0.9 + 0.08 * (i as f32).sin());
        let y = cy + 300.0 * a.sin() + 20.0 * (i as f32 * 1.7 + tl).sin();
        c.dot(x, y, 2.0, [0.66, 0.92, 1.0], 0.50 * p * out);
    }
    c.glow(cx, cy - 10.0, 520.0, [0.95, 0.42, 0.24], 0.10 * p * out);
    c.glow(cx, cy - 10.0, 420.0, A1, 0.10 * p * out);
    let spacing = 20.0 - 11.0 * p;
    c.text_sh(cx, 548.0, 92.0, &pre.f_display, "TOKAMAK-REV", spacing, WHITE, p * out, Align::Center);
    let lw = 680.0 * ease_out_cubic(((tl - 0.45) / 0.9).max(0.0));
    if lw > 1.0 {
        c.glow(cx, 586.0, lw * 0.35, [1.0, 0.56, 0.30], 0.12 * out);
        c.add_rect(cx - lw * 0.5, 584.5, lw, 1.6, [1.0, 0.56, 0.30], 0.85 * out);
        c.add_rect(cx - lw * 0.5, 584.0, lw, 0.7, [1.0, 0.90, 0.72], 0.40 * out);
    }
    let a_sub = smoothstep(0.75, 1.45, tl) * out;
    c.text(cx, 636.0, 18.0, &pre.f_medium, "REVERSIBLE TOKAMAK DISRUPTION-CONTROL STACK", 4.0, [0.86, 0.92, 1.0], 0.92 * a_sub, Align::Center);
    let a_small = smoothstep(1.15, 1.85, tl) * out;
    c.text(cx, 676.0, 11.0, &pre.f_mono, "PURE COYOTE-APPLE / RUST / BARE APPLE NEURAL ENGINE", 2.0, MUTED, 0.88 * a_small, Align::Center);
    c.text(cx, 424.0, 10.5, &pre.f_mono, "PROOF FILM", 5.0, [1.0, 0.72, 0.42], 0.80 * p * out, Align::Center);
    let bw = 520.0;
    let by0 = 470.0;
    let by1 = 704.0;
    let a_tick = smoothstep(0.4, 1.0, tl) * out;
    for &(bx, by, sx, sy) in &[
        (cx - bw, by0, 1.0f32, 1.0f32),
        (cx + bw, by0, -1.0, 1.0),
        (cx - bw, by1, 1.0, -1.0),
        (cx + bw, by1, -1.0, -1.0),
    ] {
        let xs = if sx > 0.0 { bx } else { bx - 18.0 };
        let ys = if sy > 0.0 { by } else { by - 18.0 };
        c.add_rect(xs, by, 18.0, 1.0, [1.0, 0.72, 0.42], 0.55 * a_tick);
        c.add_rect(bx, ys, 1.0, 18.0, [1.0, 0.72, 0.42], 0.55 * a_tick);
    }
}

pub fn draw_outro(c: &mut Canvas, pre: &Pre, tl: f32) {
    let p = ease_out_cubic((tl / 0.85).max(0.0));
    let cx = 960.0;
    c.glow(cx, 300.0, 460.0, [1.0, 0.56, 0.30], 0.09 * p);
    c.text(cx, 312.0, 42.0, &pre.f_display, "PROVEN ON BARE METAL", 3.0, WHITE, 0.97 * p, Align::Center);
    c.text(cx, 350.0, 11.5, &pre.f_medium, "TOKAMAK-REV / REVERSIBLE DISRUPTION-CONTROL STACK / ZERO-GARBAGE GATES", 2.2, MUTED, 0.90 * smoothstep(0.2, 0.9, tl), Align::Center);
    let cards: [(&str, &str, Col); 6] = [
        ("MAX|DELTA|", "0.000000", A4),
        ("LANDAUER COST", "0.000E0 J", A3),
        ("REACTOR CORE", "235 LANES", A1),
        ("GS EQUILIBRIUM", "32x32 / 1024 CELLS", A1),
        ("ANE p50 TICK", "85.9 US", A3),
        ("VERILOG == VM == ANE", "BIT-EXACT", A2),
    ];
    let cw = 566.0f32;
    let ch = 126.0f32;
    let gx = 28.0f32;
    let gy = 24.0f32;
    let total_w = cw * 2.0 + gx;
    let x0 = (LW - total_w) * 0.5;
    let y0 = 404.0f32;
    for (i, &(label, value, accent)) in cards.iter().enumerate() {
        let col_i = i % 2;
        let row_i = i / 2;
        let rp = ease_out_cubic(((tl - 0.15 - i as f32 * 0.11) / 0.45).max(0.0));
        if rp <= 0.001 {
            continue;
        }
        let slide = (1.0 - rp) * 16.0;
        let x = x0 + col_i as f32 * (cw + gx);
        let y = y0 + row_i as f32 * (ch + gy) + slide;
        c.rrect(x, y, cw, ch, 14.0, [0.016, 0.030, 0.052], 0.78 * rp);
        c.rrect_topglow(x, y, cw, ch, 14.0, accent, 0.14 * rp);
        c.rrect_stroke(x, y, cw, ch, 14.0, 1.0, accent, 0.50 * rp);
        c.add_rect(x + 26.0, y + 26.0, 3.0, 16.0, accent, 0.95 * rp);
        c.text(x + 40.0, y + 39.0, 10.5, &pre.f_mono, label, 1.6, MUTED, 0.92 * rp, Align::Left);
        c.text(x + 28.0, y + 98.0, 32.0, &pre.f_display, value, 1.0, lerp3(accent, WHITE, 0.25), 0.97 * rp, Align::Left);
    }
    let pa = smoothstep(1.1, 1.7, tl);
    if pa > 0.01 {
        c.glow(cx, 878.0, 300.0, [1.0, 0.72, 0.42], 0.10 * pa);
        c.text(cx, 882.0, 14.0, &pre.f_mono, "github.com/savageAZfck/tokamak-rev", 1.2, [1.0, 0.78, 0.46], 0.94 * pa, Align::Center);
    }
}

// ------------------------------------------------------------ chrome

pub fn draw_chrome(c: &mut Canvas, pre: &Pre, t: f32, accent: Col) {
    c.glow(70.0, 40.0, 12.0, accent, 0.55);
    c.rrect(64.0, 34.0, 10.0, 10.0, 2.5, accent, 0.95);
    c.text(86.0, 47.0, 17.0, &pre.f_display, "TOKAMAK-REV", 1.6, WHITE, 0.95, Align::Left);
    let xw = 86.0 + pre.f_display.width(17.0, "TOKAMAK-REV", 1.6) + 18.0;
    c.add_rect(xw, 31.0, 1.0, 18.0, [0.30, 0.42, 0.54], 0.65);
    c.text(xw + 18.0, 46.0, 10.5, &pre.f_medium, "REVERSIBLE TOKAMAK DISRUPTION-CONTROL STACK", 1.3, MUTED, 0.90, Align::Left);
    let secs = t.max(0.0) as u32;
    let cs = ((t.max(0.0) - secs as f32) * 100.0) as u32;
    let tc = format!("00:{:02}.{:02}", secs, cs.min(99));
    c.text(1856.0, 46.0, 11.0, &pre.f_mono, &tc, 1.0, [0.72, 0.86, 0.96], 0.90, Align::Right);
    let tw = pre.f_mono.width(11.0, &tc, 1.0);
    c.text(1856.0 - tw - 22.0, 46.0, 10.0, &pre.f_mono, "4K / 60 FPS", 1.0, DIM, 0.9, Align::Right);
    c.add_rect(64.0, 66.0, 1792.0, 0.8, [0.24, 0.36, 0.48], 0.55);

    let bounds = [(T_S1, T_S2), (T_S2, T_S3), (T_S3, T_S4), (T_S4, T_OUTRO)];
    let labels = [
        "01  GRAD-SHAFRANOV",
        "02  MHD 4096 + RMP",
        "03  REAL-SHOT REPLAY",
        "04  EXACT REWIND",
    ];
    let seg_w = 436.0f32;
    let gap = 16.0f32;
    let y = 1024.0f32;
    for i in 0..4 {
        let sx = 64.0 + i as f32 * (seg_w + gap);
        let (t0, t1) = bounds[i];
        let active = t >= t0 && t < t1;
        let done = t >= t1;
        let col = if active { accent } else if done { lerp3(accent, MUTED, 0.55) } else { [0.20, 0.30, 0.40] };
        c.rrect(sx, y, seg_w, 3.0, 1.5, col, if active { 0.95 } else { 0.55 });
        if active {
            let f = clamp01((t - t0) / (t1 - t0));
            let w = (seg_w * f).max(3.0);
            c.glow(sx + w, y + 1.5, 14.0, accent, 0.65);
            c.rrect(sx, y, w, 3.0, 1.5, accent, 1.0);
            c.rrect(sx + w - 2.0, y - 4.5, 4.0, 3.0, 1.0, [1.0, 1.0, 1.0], 0.90);
        }
        let lc = if active { accent } else if done { [0.56, 0.68, 0.80] } else { [0.34, 0.44, 0.55] };
        c.text(sx + 1.0, 1052.0, 9.5, &pre.f_medium, labels[i], 1.4, lc, if active { 0.96 } else { 0.85 }, Align::Left);
    }
    c.text(1856.0, 1052.0, 9.0, &pre.f_mono, "PROOF FILM / 40 SEC", 1.2, DIM, 0.85, Align::Right);
}

// ------------------------------------------------------------ frame dispatch

pub fn render_frame(c: &mut Canvas, pre: &Pre, t: f32) {
    draw_stars(c, pre, t);
    if t < T_S1 {
        draw_intro(c, pre, t);
        return;
    }
    if t < T_OUTRO {
        let (scene, tl) = if t < T_S2 {
            (1usize, t - T_S1)
        } else if t < T_S3 {
            (2usize, t - T_S2)
        } else if t < T_S4 {
            (3usize, t - T_S3)
        } else {
            (4usize, t - T_S4)
        };
        let accent = match scene {
            1 => A1,
            2 => A3,
            3 => [1.0, 0.72, 0.30],
            _ => {
                if tl >= 7.2 {
                    A3
                } else if tl >= 3.6 {
                    A2
                } else {
                    A4
                }
            }
        };
        match scene {
            1 => draw_scene1(c, pre, tl),
            2 => draw_scene2(c, pre, tl),
            3 => draw_scene3(c, pre, tl),
            _ => draw_scene4(c, pre, tl),
        }
        draw_chrome(c, pre, t, accent);
    } else {
        draw_outro(c, pre, t - T_OUTRO);
    }
}
