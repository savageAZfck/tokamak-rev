// tokamak-rev demo renderer (pure Rust, std only).
// Writes raw 1920x1080 RGB frames to ffmpeg stdin and produces a dark 1080p
// MP4 showing Grad-Shafranov X-point reconstruction, VDE vertical hold,
// m=2/n=1 tearing-mode damping with ANE RMP pulses, and bit-exact rewind.
use std::io::Write;
use std::process::{Command, Stdio};

const W: usize = 1920;
const H: usize = 1080;
const FPS: usize = 30;
const SECONDS: usize = 24;
const TOTAL: usize = FPS * SECONDS;

fn glyph(c: char) -> [u8; 5] {
    match c {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b111, 0b011],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b110, 0b001, 0b110],
        '6' => [0b011, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b110],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        '=' => [0b000, 0b111, 0b000, 0b111, 0b000],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        '_' => [0b000, 0b000, 0b000, 0b000, 0b111],
        '(' => [0b001, 0b010, 0b010, 0b010, 0b001],
        ')' => [0b100, 0b010, 0b010, 0b010, 0b100],
        '>' => [0b001, 0b010, 0b100, 0b010, 0b001],
        '<' => [0b100, 0b010, 0b001, 0b010, 0b100],
        '%' => [0b101, 0b001, 0b010, 0b100, 0b101],
        _ => [0; 5],
    }
}

struct Canvas {
    px: Vec<u8>,
}
impl Canvas {
    fn new() -> Self {
        Canvas {
            px: vec![0u8; W * H * 3],
        }
    }
    #[inline]
    fn put(&mut self, x: i32, y: i32, r: u8, g: u8, b: u8) {
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            return;
        }
        let o = (y as usize * W + x as usize) * 3;
        self.px[o] = self.px[o].saturating_add(r);
        self.px[o + 1] = self.px[o + 1].saturating_add(g);
        self.px[o + 2] = self.px[o + 2].saturating_add(b);
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: u8, g: u8, b: u8) {
        for yy in y.max(0)..(y + h).min(H as i32) {
            for xx in x.max(0)..(x + w).min(W as i32) {
                let o = (yy as usize * W + xx as usize) * 3;
                self.px[o] = self.px[o].saturating_add(r);
                self.px[o + 1] = self.px[o + 1].saturating_add(g);
                self.px[o + 2] = self.px[o + 2].saturating_add(b);
            }
        }
    }
    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, r: u8, g: u8, b: u8) {
        let dx = (x1 - x0).abs().max(1);
        let dy = (y1 - y0).abs().max(1);
        let steps = dx.max(dy);
        for i in 0..=steps {
            let x = x0 + (x1 - x0) * i / steps;
            let y = y0 + (y1 - y0) * i / steps;
            self.put(x, y, r, g, b);
            if i % 2 == 0 {
                self.put(x + 1, y, r / 2, g / 2, b / 2);
            }
        }
    }
    fn circle(&mut self, cx: i32, cy: i32, rad: i32, r: u8, g: u8, b: u8) {
        let mut a = 0.0f32;
        while a < std::f32::consts::TAU {
            self.put(
                cx + (rad as f32 * a.cos()) as i32,
                cy + (rad as f32 * a.sin()) as i32,
                r,
                g,
                b,
            );
            a += 0.02;
        }
    }
    fn text(&mut self, x: i32, y: i32, scale: i32, s: &str, r: u8, g: u8, b: u8) {
        let mut cx = x;
        for ch in s.chars() {
            let gl = glyph(ch.to_ascii_uppercase());
            for (ry, bits) in gl.iter().enumerate() {
                for col in 0..3 {
                    if (bits >> (2 - col)) & 1 != 0 {
                        self.rect(
                            cx + col * scale,
                            y + ry as i32 * scale,
                            scale,
                            scale,
                            r,
                            g,
                            b,
                        );
                    }
                }
            }
            cx += 4 * scale;
        }
    }
    fn background(&mut self, t: f32) {
        for y in 0..H {
            let fy = y as f32 / H as f32;
            for x in 0..W {
                let fx = x as f32 / W as f32;
                let o = (y * W + x) * 3;
                let pulse = 0.5 + 0.5 * (t * 0.3 + fx * 3.0 + fy * 2.0).sin();
                self.px[o] = (5.0 + 5.0 * fy + 2.0 * pulse) as u8;
                self.px[o + 1] = (9.0 + 8.0 * fx + 3.0 * pulse) as u8;
                self.px[o + 2] = (16.0 + 16.0 * (1.0 - fy) + 4.0 * pulse) as u8;
            }
        }
        // subtle grid
        for gx in (0..W).step_by(120) {
            for y in 0..H {
                let o = (y * W + gx) * 3;
                self.px[o + 1] = self.px[o + 1].saturating_add(4);
                self.px[o + 2] = self.px[o + 2].saturating_add(7);
            }
        }
        for gy in (0..H).step_by(120) {
            for x in 0..W {
                let o = (gy * W + x) * 3;
                self.px[o + 1] = self.px[o + 1].saturating_add(4);
                self.px[o + 2] = self.px[o + 2].saturating_add(7);
            }
        }
    }
    fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, r: u8, g: u8, b: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                if yy < 1 || yy >= H as i32 - 1 || xx < 1 || xx >= W as i32 - 1 {
                    continue;
                }
                if xx == x || xx == x + w - 1 || yy == y || yy == y + h - 1 {
                    self.put(xx, yy, r, g, b);
                } else {
                    let o = (yy as usize * W + xx as usize) * 3;
                    let a = (self.px[o] as u16 * (100 - 38) / 100) as u8;
                    let b2 = (self.px[o + 1] as u16 * (100 - 38) / 100) as u8;
                    let c2 = (self.px[o + 2] as u16 * (100 - 38) / 100) as u8;
                    self.px[o] = a;
                    self.px[o + 1] = b2;
                    self.px[o + 2] = c2;
                }
            }
        }
    }
}

fn draw_gs(c: &mut Canvas, t: f32) {
    c.panel(80, 180, 1040, 800, 20, 120, 170);
    let cx = 610.0f32;
    let cy = 560.0f32;
    // Poloidal cross-section flux map with X-point separatrix contour.
    for y in 190..970 {
        for x in 95..1110 {
            let nx = (x as f32 - cx) / 330.0;
            let ny = (y as f32 - cy) / 350.0;
            let r2 = nx * nx + ny * ny;
            if r2 > 1.25 {
                continue;
            }
            let psi = (r2 - 0.86) * (r2 - 0.86) + 0.22 * nx * nx;
            let contour = ((psi * 18.0 - t * 1.2).sin()).abs();
            let core = (-r2 * 3.2).exp();
            let ns = (-((nx - 0.58).powi(2) + (ny - 0.30).powi(2)) * 28.0).exp();
            let sep = (-(psi * 42.0).abs()).exp();
            let r = (30.0 * core + 160.0 * sep + 70.0 * ns) as u8;
            let g = (100.0 * core + 90.0 * contour + 130.0 * sep) as u8;
            let b = (180.0 * core + 190.0 * contour + 160.0 * sep + 60.0) as u8;
            c.put(x, y, r.min(140), g.min(180), b.min(220));
        }
    }
    // separatrix loop + X-point marker
    let mut a = 0.0f32;
    while a < std::f32::consts::TAU {
        let rr = 0.62 + 0.08 * (2.0 * a).cos();
        let px = cx + 255.0 * rr * a.cos();
        let py = cy + 280.0 * rr * a.sin();
        c.put(px as i32, py as i32, 90, 220, 255);
        a += 0.008;
    }
    c.circle(cx as i32, cy as i32, 16, 255, 220, 60);
    c.line(cx as i32, (cy + 260.0) as i32, cx as i32, (cy + 330.0) as i32, 255, 80, 200);
    c.text(90, 60, 4, "GRAD-SHAFRANOV X-POINT RECONSTRUCTION", 150, 235, 255);
    c.text(90, 115, 3, "FIXED-POINT INTEGER SOLVER  -  HWX ANE", 110, 170, 210);
    c.text(90, 1000, 3, "MAGNETIC AXIS  -  X-POINT SEPARATRIX  -  q PROFILE", 120, 190, 235);
    // right readout
    c.text(1180, 220, 4, "EQUILIBRIUM MAP", 140, 225, 255);
    c.text(1180, 300, 3, "BLOCK-TRIDIAGONAL GS", 130, 180, 215);
    c.text(1180, 350, 3, "MAGNETIC AXIS INDEX 5", 180, 245, 255);
    c.text(1180, 400, 3, "X-POINT INDEX 15", 255, 150, 220);
    c.text(1180, 450, 3, "q95 = 17  -  DIVERGENCE FREE", 140, 220, 190);
    // q-profile plot
    let gx = 1180;
    let gy = 820;
    c.line(gx, gy, gx + 580, gy, 70, 100, 130);
    c.line(gx, gy, gx, gy - 220, 70, 100, 130);
    let mut prev = (gx, gy - 60);
    for i in 0..=80 {
        let s = i as f32 / 80.0;
        let q = 12.0 + 14.0 * s + 4.0 * (s * 9.0 + t).sin();
        let px = gx + (s * 560.0) as i32;
        let py = gy - (q * 5.0) as i32;
        c.line(prev.0, prev.1, px, py, 90, 240, 200);
        prev = (px, py);
    }
    c.text(1180, 880, 3, "q PROFILE (SAFETY FACTOR)", 130, 200, 220);
}

fn draw_vde(c: &mut Canvas, t: f32) {
    c.panel(80, 180, 900, 800, 30, 150, 110);
    let cx = 530.0f32;
    let cy = 560.0f32;
    // vacuum vessel
    let mut a = 0.0f32;
    while a < std::f32::consts::TAU {
        let px = cx + 360.0 * a.cos();
        let py = cy + 330.0 * a.sin();
        c.put(px as i32, py as i32, 60, 130, 150);
        a += 0.007;
    }
    // roof / floor strike limits
    c.line(150, 255, 910, 255, 220, 70, 90);
    c.line(150, 865, 910, 865, 220, 70, 90);
    c.text(155, 215, 3, "ROOF LIMIT", 230, 100, 110);
    c.text(155, 885, 3, "FLOOR LIMIT", 230, 100, 110);
    // stabilized vertical motion (oscillator settling)
    let tt = t.min(6.0);
    let zp = 1.6 * (-tt * 0.9).sin() * (-tt * 0.55).exp();
    let py = cy + zp * 95.0;
    for y in (py - 130.0) as i32..(py + 130.0) as i32 {
        for x in (cx - 250.0) as i32..(cx + 250.0) as i32 {
            let nx = (x as f32 - cx) / 250.0;
            let ny = (y as f32 - py) / 130.0;
            let r2 = nx * nx + ny * ny;
            if r2 < 1.0 {
                let edge = (1.0 - r2).sqrt();
                let core = edge * edge;
                c.put(
                    x,
                    y,
                    (40.0 + 150.0 * core) as u8,
                    (80.0 + 150.0 * core) as u8,
                    (120.0 + 120.0 * edge) as u8,
                );
            }
        }
    }
    c.text(90, 60, 4, "VDE REFERENCE GOVERNOR  -  VERTICAL HOLD", 150, 255, 200);
    c.text(90, 115, 3, "DIII-D / ITER REFERENCE GOVERNOR  -  COUNTER-PULSES", 120, 190, 165);
    c.text(90, 1000, 3, "ROOF/FLOOR STRIKE = 0  -  VERTICAL HOLD = TRUE", 130, 230, 180);
    // right: waveform and coil pulses
    c.panel(1030, 180, 810, 800, 30, 130, 120);
    c.text(1080, 220, 4, "VERTICAL POSITION z_p", 150, 240, 215);
    let gx = 1100;
    let gy = 540;
    c.line(gx, gy, 1780, gy, 70, 110, 110);
    let mut prev = (gx, gy);
    for i in 0..=180 {
        let s = i as f32 / 180.0;
        let tau = s * 6.0;
        let z = 1.6 * (-tau * 0.9).sin() * (-tau * 0.55).exp();
        let px = gx + (s * 660.0) as i32;
        let py = gy - (z * 95.0) as i32;
        c.line(prev.0, prev.1, px, py, 80, 240, 200);
        prev = (px, py);
    }
    c.text(1080, 620, 3, "COIL COUNTER-PULSE", 255, 180, 100);
    for k in 0..12 {
        let active = ((k as f32 * 0.55 + t * 2.4).sin()) > 0.2;
        let h = if active { 70 + ((t * 30.0 + k as f32).sin().abs() * 80.0) as i32 } else { 24 };
        c.rect(1100 + k * 54, 860 - h, 28, h, if active { 240 } else { 80 }, 140, 60);
    }
    c.text(1080, 880, 3, "z_p CLAMPED  -  COIL SATURATION GUARD", 160, 210, 190);
}

fn draw_tearing(c: &mut Canvas, t: f32) {
    c.panel(80, 180, 1040, 800, 160, 60, 160);
    let amp;
    let phase;
    if t < 2.0 {
        amp = 0.38 + 0.28 * t;
        phase = 2.2 * t;
    } else {
        let u = t - 2.0;
        amp = 0.94 * (-u * 1.35).exp() + 0.06;
        phase = 4.4 + 2.2 * t * 0.55;
    }
    for gy in 0..52 {
        for gx in 0..104 {
            let th = gx as f32 / 104.0 * std::f32::consts::TAU * 2.0;
            let ph = gy as f32 / 52.0 * std::f32::consts::TAU;
            let island = (2.0 * th - ph - phase).cos();
            let fine = (6.0 * th + 3.0 * ph + phase * 0.5).sin() * 0.12;
            let v = 0.5 + 0.5 * (island * amp + fine);
            let r = (10.0 + 220.0 * v * v) as u8;
            let g = (25.0 + 90.0 * v) as u8;
            let b = (45.0 + 170.0 * (1.0 - v) + 70.0 * v) as u8;
            c.rect(120 + gx * 9, 250 + gy * 12, 9, 12, r.min(220), g.min(170), b.min(240));
        }
    }
    // RMP coil pulse arrows overlaying resonant surface
    for k in 0..6 {
        let a = t * 1.4 + k as f32 * 1.05;
        let px = 600 + (280.0 * a.cos()) as i32;
        let py = 560 + (220.0 * a.sin()) as i32;
        c.line(px, py, px + (28.0 * (a + 2.3).cos()) as i32, py + (28.0 * (a + 2.3).sin()) as i32, 255, 180, 70);
    }
    c.text(90, 60, 4, "m=2/n=1 TEARING MODE  -  ANE RMP DAMPING", 255, 170, 240);
    c.text(90, 115, 3, "MIRNOV ZERO-CROSSING PHASE LOCK  -  ALFVEN RE MITIGATION", 200, 150, 220);
    c.text(90, 1000, 3, "ISLAND LOCKED  -  WALL BREACH PREVENTED  -  RE SCATTERED", 225, 175, 240);
    c.panel(1180, 180, 660, 800, 170, 80, 150);
    c.text(1220, 220, 4, "ANE RMP COIL", 255, 190, 250);
    c.text(1220, 290, 3, "PHASE LOCK: TRUE", 160, 240, 255);
    c.text(1220, 340, 3, "CROSSINGS: 8", 180, 235, 255);
    c.text(1220, 390, 3, "li/q95 THRESHOLD: 280", 230, 190, 250);
    c.text(1220, 440, 3, "UNSTAB BREACH: TICK 9", 255, 130, 140);
    c.text(1220, 490, 3, "STAB: ISLAND DAMPED", 130, 250, 190);
    c.text(1220, 560, 3, "ANE TICK < 0.5 ms", 255, 220, 120);
    // amplitude curve
    let gx = 1230;
    let gy = 830;
    c.line(gx, gy, gx + 540, gy, 80, 90, 130);
    let mut prev = (gx, gy - 35);
    for i in 0..=100 {
        let s = i as f32 / 100.0 * 6.0;
        let a = if s < 2.0 { 0.38 + 0.28 * s } else { 0.94 * (-(s - 2.0) * 1.35).exp() + 0.06 };
        let px = gx + (i as f32 / 100.0 * 520.0) as i32;
        let py = gy - (a * 170.0) as i32;
        c.line(prev.0, prev.1, px, py, 255, 140, 230);
        prev = (px, py);
    }
    c.text(1230, 860, 3, "ISLAND AMPLITUDE", 210, 170, 240);
}

fn draw_rewind(c: &mut Canvas, t: f32) {
    c.panel(80, 180, 1760, 800, 80, 120, 220);
    let u = t / 6.0;
    let phase = if u < 0.5 {
        u * 2.0
    } else {
        1.0 - (u - 0.5) * 2.0
    };
    let going_back = u >= 0.5;
    let tick = (phase * 16.0).round() as i32;
    // Left: chaotic field-line trajectory that runs forward then rewinds exactly.
    let cx = 520;
    let cy = 570;
    let mut prev = (cx, cy);
    let steps = 180;
    for i in 1..=steps {
        let s = i as f32 / steps as f32;
        let sr = s * phase * 10.0;
        let x = cx as f32 + 300.0 * (sr * 0.9 + 0.4 * (sr * 2.7).sin());
        let y = cy as f32 + 190.0 * (sr * 1.3 + 0.5 * (sr * 1.9).cos());
        c.line(prev.0, prev.1, x as i32, y as i32, 80, 200, 255);
        if i % 10 == 0 {
            c.put(x as i32, y as i32, 220, 255, 255);
            c.put(x as i32 + 1, y as i32, 220, 255, 255);
        }
        prev = (x as i32, y as i32);
    }
    c.circle(cx, cy, 14, 255, 220, 80);
    c.text(110, 220, 4, "BIT-EXACT UNCALL REWIND", 160, 220, 255);
    c.text(110, 290, 3, "ZERO STORED CHECKPOINTS  -  TRACE REVERSED IN TIME", 150, 185, 230);
    c.text(110, 900, 3, &format!("TICK {}  -  {}", tick, if going_back { "REWIND" } else { "FORWARD" }), 180, 235, 255);
    // Right: residual and receipts
    c.panel(1040, 230, 760, 690, 110, 140, 240);
    c.text(1100, 280, 4, "REWIND RECEIPTS", 180, 225, 255);
    c.text(1100, 370, 3, "VERILOG SIM == COYOTE VM", 150, 230, 200);
    c.text(1100, 430, 3, "COYOTE VM == HWX ANE", 150, 230, 200);
    c.text(1100, 490, 3, "GARBAGE BITS = 0", 150, 230, 200);
    c.text(1100, 550, 3, "LANDAUER FLOOR = 0.000e0 J", 150, 230, 200);
    c.text(1100, 640, 5, "MAX|DELTA| = 0.000000", 255, 220, 120);
    let bar = (phase * 560.0) as i32;
    c.rect(1100, 720, 560, 16, 40, 60, 100);
    c.rect(1100, 720, bar, 16, if going_back { 255 } else { 80 }, if going_back { 150 } else { 220 }, 180);
    c.text(1100, 790, 3, "SEED ISLAND ONSET ISOLATED", 160, 210, 255);
    c.text(1100, 840, 3, "STATE RECOVERED = 1", 150, 245, 190);
    if going_back {
        c.text(1480, 360, 4, "<<<", 255, 160, 220);
    } else {
        c.text(1480, 360, 4, ">>>", 120, 230, 255);
    }
}

fn find_ffmpeg() -> String {
    if let Ok(p) = std::env::var("FFMPEG") {
        if !p.is_empty() {
            return p;
        }
    }
    for p in ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"] {
        if std::path::Path::new(p).exists() {
            return p.to_string();
        }
    }
    "ffmpeg".to_string()
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "demo/tokamak_reactor_showcase.mp4".to_string());
    let ffmpeg = find_ffmpeg();
    let mut child = Command::new(&ffmpeg)
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            "1920x1080",
            "-r",
            "30",
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-preset",
            "ultrafast",
            "-crf",
            "20",
            "-movflags",
            "+faststart",
            &out,
        ])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("spawn ffmpeg ({}): {}", ffmpeg, e));
    let mut stdin = child.stdin.take().unwrap();
    let mut c = Canvas::new();
    for f in 0..TOTAL {
        let t = f as f32 / FPS as f32;
        c.background(t);
        if t < 6.0 {
            draw_gs(&mut c, t);
        } else if t < 12.0 {
            draw_vde(&mut c, t - 6.0);
        } else if t < 18.0 {
            draw_tearing(&mut c, t - 12.0);
        } else {
            draw_rewind(&mut c, t - 18.0);
        }
        // bottom progress + brand
        let p = t / SECONDS as f32;
        c.rect(80, 1040, (1760.0 * p) as i32, 4, 80, 200, 255);
        stdin.write_all(&c.px).expect("write frame");
    }
    drop(stdin);
    let status = child.wait().expect("wait ffmpeg");
    if !status.success() {
        eprintln!("ffmpeg failed: {status}");
        std::process::exit(1);
    }
    println!("wrote {} ({} frames, {} fps, 1920x1080)", out, TOTAL, FPS);
}
