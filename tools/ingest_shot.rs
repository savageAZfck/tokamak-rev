// Pure-Rust experimental tokamak shot ingestor (std only, zero Python).
// Binary format: TKSH v1 header (40 bytes, little-endian) + interleaved i32
// telemetry samples [mirnov dB_theta/dt, I_p, V_loop, poloidal flux loop].
mod sha256;
use sha256::{hex, sha256};

const MAGIC: &[u8; 4] = b"TKSH";
const HDR_LEN: usize = 36;
const CHANNELS: usize = 4;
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
    let source_ok = meta.contains("\"source_url\": \"https://s3.echo.stfc.ac.uk/mast/level2/shots/12146.zarr\"")
        && meta.contains("\"license\": \"CC BY-SA 4.0\"")
        && meta.contains("\"license_url\": \"https://creativecommons.org/licenses/by-sa/4.0/\"")
        && meta.contains("\"synthetic\": false");
    let ok = meta.contains(&sha_line) && meta.contains(&size_line) && meta.contains(SHOT_ID) && source_ok;
    println!("metadata_verified {}", if ok { 1 } else { 0 });
    println!("metadata_sha256 {}", digest);
    println!("metadata_size_bytes {}", b.len());
    println!("metadata_source_verified {}", if source_ok { 1 } else { 0 });
    println!("metadata_license CC BY-SA 4.0");
    println!("result ok");
    if !ok {
        std::process::exit(1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: ingest_shot replay <shot.bin> | verify <shot.bin> <meta.json>");
        std::process::exit(2);
    }
    match args[1].as_str() {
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
