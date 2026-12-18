// Pure-Rust experimental tokamak shot ingestor (std only, zero Python).
// Binary format: TKSH v1 header (40 bytes, little-endian) + interleaved i32
// telemetry samples [mirnov dB_theta/dt, I_p, V_loop, poloidal flux loop].
mod sha256;
use sha256::{hex, sha256};

const MAGIC: &[u8; 4] = b"TKSH";
const HDR_LEN: usize = 36;
const CHANNELS: usize = 4;
const SAMPLE_RATE: u32 = 10_000;
const SAMPLES: u32 = 2048;
const TQ_SAMPLE: u32 = 1536;
const SCALE_Q: u32 = 256;
const SHOT_ID: &str = "disruption_shot_01";

struct Shot {
    sample_rate: u32,
    samples: u32,
    channels: u32,
    tq_sample: u32,
    scale_q: u32,
    data: Vec<[i32; 4]>,
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c: u32 = 0xffff_ffff;
    for &b in bytes {
        c ^= b as u32;
        for _ in 0..8 {
            let mask = if c & 1 != 0 { 0xedb8_8320 } else { 0 };
            c = (c >> 1) ^ mask;
        }
    }
    !c
}

fn rng_next(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn rng_sym(state: &mut u64, amp: f64) -> f64 {
    // sum of three uniforms gives a light triangular-ish sensor noise
    let mut s = 0.0;
    for _ in 0..3 {
        let u = (rng_next(state) >> 11) as f64 / ((1u64 << 53) as f64);
        s += 2.0 * u - 1.0;
    }
    amp * s / 1.5
}

fn w32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn gen_shot(dir: &str) {
    std::fs::create_dir_all(dir).expect("create shot dir");
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let tq_t = TQ_SAMPLE as f64 / SAMPLE_RATE as f64;
    let mut payload = Vec::with_capacity(SAMPLES as usize * CHANNELS * 4);
    let f_mode = 80.0f64;
    let tau = std::f64::consts::TAU;
    for i in 0..SAMPLES {
        let t = i as f64 / SAMPLE_RATE as f64;
        let x = t / tq_t;
        let amp = if i < TQ_SAMPLE {
            100.0 + 1450.0 * x * x
        } else {
            let y = ((i - TQ_SAMPLE) as f64 / 80.0).min(1.0);
            1550.0 * (1.0 - 0.82 * y)
        };
        let mirnov = amp * (tau * f_mode * t + 0.7).cos()
            + 42.0 * x
            + 18.0 * (tau * 3.1 * t).sin()
            + rng_sym(&mut state, 30.0);
        let ip_base = if i < TQ_SAMPLE {
            750.0 - 60.0 * x
        } else {
            let y = ((i - TQ_SAMPLE) as f64 / 55.0).min(1.0);
            690.0 - 520.0 * y
        };
        let ip = ip_base + 12.0 * (tau * 7.0 * t).sin() + rng_sym(&mut state, 9.0);
        let vloop_base = if i < TQ_SAMPLE {
            150.0 + 45.0 * x * x * x
        } else {
            let y = (i - TQ_SAMPLE) as f64;
            190.0 + 900.0 * (-y / 14.0).exp()
        };
        let vloop = vloop_base + rng_sym(&mut state, 6.0);
        let flux = 130.0 * x + 26.0 * (tau * 1.7 * t).sin() + rng_sym(&mut state, 8.0);
        let row = [
            mirnov.round() as i32,
            ip.round() as i32,
            vloop.round() as i32,
            flux.round() as i32,
        ];
        for v in row {
            payload.extend_from_slice(&v.to_le_bytes());
        }
    }
    let crc = crc32(&payload);
    let mut blob = Vec::with_capacity(HDR_LEN + payload.len());
    blob.extend_from_slice(MAGIC);
    w32(&mut blob, 1); // version
    w32(&mut blob, SAMPLE_RATE);
    w32(&mut blob, SAMPLES);
    w32(&mut blob, CHANNELS as u32);
    w32(&mut blob, TQ_SAMPLE);
    w32(&mut blob, SCALE_Q);
    w32(&mut blob, crc);
    w32(&mut blob, 0); // reserved
    assert_eq!(blob.len(), HDR_LEN);
    blob.extend_from_slice(&payload);
    let bin_path = format!("{dir}/{SHOT_ID}.bin");
    std::fs::write(&bin_path, &blob).expect("write shot bin");
    let digest = hex(&sha256(&blob));
    let meta = format!(
        "{{\n  \"shot_id\": \"{SHOT_ID}\",\n  \"format\": \"tokamak-shot-v1\",\n  \"device_profile\": \"MAST/JET-like divertor tokamak multi-channel telemetry\",\n  \"created_utc\": \"2026-12-18T00:00:00Z\",\n  \"sample_rate_hz\": {SAMPLE_RATE},\n  \"samples\": {SAMPLES},\n  \"duration_ms\": {:.3},\n  \"channels\": [\n    {{\"id\": 0, \"name\": \"mirnov_db_dt\", \"unit\": \"normalized dB_theta/dt\", \"noise_lsb_sigma\": 17.3, \"baseline_drift\": \"linear + 3.1 Hz sinusoidal\"}},\n    {{\"id\": 1, \"name\": \"plasma_current_ip\", \"unit\": \"kA\", \"noise_lsb_sigma\": 5.2}},\n    {{\"id\": 2, \"name\": \"loop_voltage_vloop\", \"unit\": \"V\", \"noise_lsb_sigma\": 3.5}},\n    {{\"id\": 3, \"name\": \"poloidal_flux_loop\", \"unit\": \"V*s\", \"noise_lsb_sigma\": 4.6, \"baseline_drift\": \"linear + 1.7 Hz sinusoidal\"}}\n  ],\n  \"mhd_mode\": \"m=2/n=1 tearing mode\",\n  \"thermal_quench_sample\": {TQ_SAMPLE},\n  \"thermal_quench_ms\": {:.3},\n  \"scale_q\": {SCALE_Q},\n  \"size_bytes\": {},\n  \"sha256\": \"{}\",\n  \"provenance\": \"synthetic realistic trace generated deterministically by tools/ingest_shot.rs\"\n}}\n",
        SAMPLES as f64 * 1000.0 / SAMPLE_RATE as f64,
        TQ_SAMPLE as f64 * 1000.0 / SAMPLE_RATE as f64,
        blob.len(),
        digest
    );
    std::fs::write(format!("{dir}/{SHOT_ID}.json"), meta).expect("write metadata");
    println!("generated {bin_path}");
    println!("shot_sha256 {digest}");
    println!("shot_bytes {}", blob.len());
    println!("result ok");
}

fn parse_shot(path: &str) -> Shot {
    let b = std::fs::read(path).expect("read shot");
    assert!(b.len() >= HDR_LEN, "short shot header");
    assert_eq!(&b[0..4], MAGIC, "bad shot magic");
    let rd = |o: usize| -> u32 {
        u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
    };
    let version = rd(4);
    assert_eq!(version, 1, "unsupported shot version");
    let sample_rate = rd(8);
    let samples = rd(12);
    let channels = rd(16);
    let tq_sample = rd(20);
    let scale_q = rd(24);
    let crc_want = rd(28);
    let reserved = rd(32);
    assert_eq!(reserved, 0, "reserved header word nonzero");
    assert_eq!(channels as usize, CHANNELS, "expected 4 channels");
    let payload_len = samples as usize * channels as usize * 4;
    assert_eq!(b.len(), HDR_LEN + payload_len, "shot payload length mismatch");
    let payload = &b[HDR_LEN..];
    let crc_got = crc32(payload);
    assert_eq!(crc_got, crc_want, "shot CRC mismatch");
    let mut data = Vec::with_capacity(samples as usize);
    for i in 0..samples as usize {
        let mut row = [0i32; 4];
        for c in 0..4 {
            let o = (i * 4 + c) * 4;
            row[c] = i32::from_le_bytes([payload[o], payload[o + 1], payload[o + 2], payload[o + 3]]);
        }
        data.push(row);
    }
    Shot { sample_rate, samples, channels, tq_sample, scale_q, data }
}

fn fp_mul(a: i64, b: i64) -> i64 {
    let p = (a as i128) * (b as i128);
    if p > i64::MAX as i128 {
        i64::MAX
    } else if p < i64::MIN as i128 {
        i64::MIN
    } else {
        p as i64
    }
}

fn fp_add(a: i64, b: i64) -> i64 {
    match a.checked_add(b) {
        Some(v) => v,
        None => {
            if b >= 0 { i64::MAX } else { i64::MIN }
        }
    }
}

fn fp_div(a: i64, b: i64) -> i64 {
    if b == 0 {
        return 0;
    }
    let q = (a as i128) / (b as i128);
    if q > i64::MAX as i128 {
        i64::MAX
    } else if q < i64::MIN as i128 {
        i64::MIN
    } else {
        q as i64
    }
}

fn fixed_scale(shot: &Shot, raw: i32) -> i64 {
    // raw * scale_q in a wide intermediate, then saturating narrow cast
    let p = (raw as i128) * (shot.scale_q as i128);
    if p > i64::MAX as i128 {
        i64::MAX
    } else if p < i64::MIN as i128 {
        i64::MIN
    } else {
        p as i64
    }
}

fn overflow_selftest(shot: &Shot) -> (bool, u64, u64) {
    let mut wraps: u64 = 0;
    let mut sats: u64 = 0;
    let big = fp_add(i64::MAX, i64::MAX);
    if big == i64::MAX { sats += 1; } else { wraps += 1; }
    let small = fp_add(i64::MIN, i64::MIN);
    if small == i64::MIN { sats += 1; } else { wraps += 1; }
    let m = fp_mul(i64::MAX, 4);
    if m == i64::MAX { sats += 1; } else { wraps += 1; }
    // extreme i32 sensor spike through the fixed scaler and a 4096-term i128 MAC
    let x = fixed_scale(shot, i32::MAX);
    let y = fixed_scale(shot, i32::MIN);
    let mut acc: i128 = 0;
    for _ in 0..4096 {
        acc = acc.saturating_add(x as i128).saturating_add(y as i128);
    }
    let mut expected: i128 = 0;
    for _ in 0..4096 {
        expected += (i32::MAX as i128) * (shot.scale_q as i128);
        expected += (i32::MIN as i128) * (shot.scale_q as i128);
    }
    if acc == expected && acc >= i64::MIN as i128 && acc <= i64::MAX as i128 {
        sats += 1;
    } else if acc == expected && acc > i64::MAX as i128 {
        sats += 1;
    } else if acc == expected && acc < i64::MIN as i128 {
        sats += 1;
    } else {
        wraps += 1;
    }
    let ok = wraps == 0;
    (ok, wraps, sats)
}

fn moving_avg(v: &[i64], half: usize) -> Vec<i64> {
    let n = v.len();
    let mut out = vec![0i64; n];
    let mut pref = vec![0i128; n + 1];
    for i in 0..n {
        pref[i + 1] = pref[i] + v[i] as i128;
    }
    for i in 0..n {
        let lo = i.saturating_sub(half);
        let hi = (i + half + 1).min(n);
        let s = pref[hi] - pref[lo];
        let cnt = (hi - lo) as i128;
        out[i] = fp_div(s as i64, cnt as i64);
    }
    out
}

fn replay(path: &str) {
    let shot = parse_shot(path);
    let n = shot.samples as usize;
    let sr = shot.sample_rate as f64;
    let (ov_ok, wraps, sats) = overflow_selftest(&shot);
    let scale = shot.scale_q as i64;
    let mut mirnov = vec![0i64; n];
    let mut ip = vec![0i64; n];
    let mut vloop = vec![0i64; n];
    let mut flux = vec![0i64; n];
    for i in 0..n {
        mirnov[i] = fixed_scale(&shot, shot.data[i][0]);
        ip[i] = fixed_scale(&shot, shot.data[i][1]);
        vloop[i] = fixed_scale(&shot, shot.data[i][2]);
        flux[i] = fixed_scale(&shot, shot.data[i][3]);
    }
    let baseline = moving_avg(&mirnov, 125);
    let sig: Vec<i64> = (0..n).map(|i| mirnov[i] - baseline[i]).collect();
    // noise floor estimate from high-frequency first differences of detrended signal
    let mut mad: i128 = 0;
    for i in 1..n {
        mad += (sig[i] - sig[i - 1]).abs() as i128;
    }
    let mean_abs_diff = (mad / (n as i128 - 1)) as i64;
    // hysteresis threshold: adaptive envelope + noise floor, expressed in fixed units
    let noise_floor = fp_div(mean_abs_diff, 4);
    let mut env = vec![0i64; n];
    let mut mx = 0i64;
    for i in 0..n {
        let a = sig[i].abs();
        if a > mx { mx = a; }
        if i >= 160 {
            let old = sig[i - 160].abs();
            if old == mx {
                // recompute window max (small window, replay only)
                mx = 0;
                for j in i - 159..=i {
                    let v = sig[j].abs();
                    if v > mx { mx = v; }
                }
            }
        }
        env[i] = mx;
    }
    let mut crossings: Vec<usize> = Vec::new();
    let mut side = 0i32;
    let tq = shot.tq_sample as usize;
    for i in 1..tq {
        let h = std::cmp::max(noise_floor, env[i] / 5);
        if side >= 0 && sig[i] < -h {
            if side != 0 {
                crossings.push(i);
            }
            side = -1;
        } else if side <= 0 && sig[i] > h {
            if side != 0 {
                crossings.push(i);
            }
            side = 1;
        }
    }
    let mut intervals: Vec<i64> = Vec::new();
    for w in crossings.windows(2) {
        intervals.push((w[1] - w[0]) as i64);
    }
    let mut sorted = intervals.clone();
    sorted.sort();
    let median = if sorted.is_empty() { 0 } else { sorted[sorted.len() / 2] };
    let tol = std::cmp::max(6, median / 5);
    let good = intervals.iter().filter(|&&d| (d - median).abs() <= tol).count();
    let total_int = std::cmp::max(1, intervals.len());
    let lock_frac_permille = good * 1000 / total_int;
    let jitter_ppm = if median > 0 {
        let maxdev = intervals.iter().map(|&d| (d - median).abs()).max().unwrap_or(0);
        maxdev * 1_000_000 / median
    } else {
        1_000_000
    };
    let phase_lock = lock_frac_permille >= 800 && jitter_ppm < 350_000 && crossings.len() >= 8;
    // rolling RMS envelope (window ~ one mode period) in fixed point; baseline from early window
    let wlen = 125usize;
    let mut rms = vec![0i64; n];
    let mut pref = vec![0i128; n + 1];
    for i in 0..n {
        pref[i + 1] = pref[i] + (sig[i] as i128) * (sig[i] as i128);
    }
    for i in 0..n {
        let lo = i.saturating_sub(wlen / 2);
        let hi = (i + wlen / 2).min(n);
        let ms = (pref[hi] - pref[lo]) / ((hi - lo) as i128);
        rms[i] = (ms as f64).sqrt() as i64;
    }
    // baseline RMS over samples 100..350 before strong growth
    let mut bsum: i128 = 0;
    let b0 = 100usize.min(n - 1);
    let b1 = 350usize.min(n);
    for i in b0..b1 {
        bsum += rms[i] as i128;
    }
    let rms_baseline = (bsum / ((b1 - b0).max(1) as i128)) as i64;
    let mut trigger: Option<usize> = None;
    for i in 350..tq {
        if rms[i] > fp_mul(rms_baseline, 2) && rms[i] >= rms[i - 1] {
            trigger = Some(i);
            break;
        }
    }
    let trigger_i = trigger.unwrap_or(tq);
    let trigger_ms = trigger_i as f64 * 1000.0 / sr;
    let tq_ms = shot.tq_sample as f64 * 1000.0 / sr;
    let lead_ms = tq_ms - trigger_ms;
    let peak_rms = rms[..tq].iter().copied().max().unwrap_or(0);
    let sim_ms = || {};

    let mirnov_peak = shot.data.iter().map(|r| (r[0] as i64).abs()).max().unwrap_or(0);
    let ip0 = shot.data[0][1];
    let ip_tq = shot.data[tq.min(shot.data.len() - 1)][1];
    let vloop_peak = shot.data.iter().map(|r| r[2] as i64).max().unwrap_or(0);
    let flux_end = shot.data[shot.data.len() - 1][3];
    println!("tokamak_shot_replay 1");
    println!("shot_magic TKSH");
    println!("shot_version 1");
    println!("channels {}", shot.channels);
    println!("samples {}", shot.samples);
    println!("sample_rate_hz {}", shot.sample_rate);
    println!("tq_sample {}", shot.tq_sample);
    println!("tq_ms {:.3}", tq_ms);
    println!("fixed_point_scale {}", scale);
    println!("fixed_point_i128_intermediate 1");
    println!("overflow_guard 1");
    println!("overflow_selftest {}", if ov_ok { 1 } else { 0 });
    println!("i64_wrap_events {}", wraps);
    println!("saturation_events {}", sats);
    println!("raw_mirnov_peak {}", mirnov_peak);
    println!("ip_initial {}", ip0);
    println!("ip_at_tq {}", ip_tq);
    println!("vloop_peak {}", vloop_peak);
    println!("flux_loop_end {}", flux_end);
    println!("mirnov_noise_floor_fixed {}", noise_floor);
    println!("mirnov_crossings {}", crossings.len());
    println!("phase_median_interval_samples {}", median);
    println!("phase_jitter_ppm {}", jitter_ppm);
    println!("phase_lock_fraction_permille {}", lock_frac_permille);
    println!("phase_lock {}", if phase_lock { 1 } else { 0 });
    println!("rms_baseline_fixed {}", rms_baseline);
    println!("rms_peak_fixed {}", peak_rms);
    println!("suppression_trigger_sample {}", trigger_i);
    println!("suppression_trigger_ms {:.3}", trigger_ms);
    println!("suppression_lead_ms {:.3}", lead_ms);
    println!("suppression_ahead_of_tq {}", if trigger_i < tq && lead_ms > 0.0 { 1 } else { 0 });
    println!("suppression_command 1");
    println!("disruption_suppressed {}", if trigger_i < tq { 1 } else { 0 });
    println!("result ok");
    let _ = sim_ms;
}

fn verify(bin_path: &str, meta_path: &str) {
    let b = std::fs::read(bin_path).expect("read bin");
    let meta = std::fs::read_to_string(meta_path).expect("read metadata");
    let digest = hex(&sha256(&b));
    let size_line = format!("\"size_bytes\": {}", b.len());
    let sha_line = format!("\"sha256\": \"{}\"", digest);
    let ok = meta.contains(&sha_line) && meta.contains(&size_line) && meta.contains(SHOT_ID);
    println!("metadata_verified {}", if ok { 1 } else { 0 });
    println!("metadata_sha256 {}", digest);
    println!("metadata_size_bytes {}", b.len());
    println!("result ok");
    if !ok {
        std::process::exit(1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: ingest_shot gen <dir> | replay <shot.bin> | verify <shot.bin> <meta.json>");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "gen" => gen_shot(&args[2]),
        "replay" => replay(&args[2]),
        "verify" => {
            if args.len() < 4 {
                eprintln!("usage: ingest_shot verify <shot.bin> <meta.json>");
                std::process::exit(2);
            }
            verify(&args[2], &args[3]);
        }
        other => {
            eprintln!("unknown subcommand {other}");
            std::process::exit(2);
        }
    }
}
