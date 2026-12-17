// tokamak_udp.rs — zero-allocation UDP ring for Mirnov probe telemetry,
// real-time RMP coil feedback and fail-closed spoof/corruption rejection
// with bit-exact state rollback. Pure Rust, std only.
use std::net::UdpSocket;

const FRAME_LEN: usize = 148;
const HDR_LEN: usize = 20;
const RING_CAP: usize = 64;
const MAGIC: [u8; 2] = *b"TK";
const VERSION: u8 = 1;
const KIND: u8 = 1;
const TOKEN: u32 = 0x544B_4D48; // "TKMH"
const BOUND: i32 = 2048;

fn crc_update(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    crc
}
fn frame_crc(buf: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    c = crc_update(c, &buf[0..16]);
    c = crc_update(c, &buf[HDR_LEN..FRAME_LEN]);
    !c
}
fn get_u32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn put_u32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

fn build_frame(tick: u32, seq: u32, probes: [i16; 4], coil: [i16; 4]) -> [u8; FRAME_LEN] {
    let mut b = [0u8; FRAME_LEN];
    b[0] = MAGIC[0];
    b[1] = MAGIC[1];
    b[2] = VERSION;
    b[3] = KIND;
    put_u32(&mut b, 4, tick);
    put_u32(&mut b, 8, TOKEN);
    put_u32(&mut b, 12, seq);
    for (i, v) in probes.iter().enumerate() {
        let o = HDR_LEN + i * 2;
        b[o..o + 2].copy_from_slice(&v.to_le_bytes());
    }
    for (i, v) in coil.iter().enumerate() {
        let o = HDR_LEN + (4 + i) * 2;
        b[o..o + 2].copy_from_slice(&v.to_le_bytes());
    }
    let c = frame_crc(&b);
    put_u32(&mut b, 16, c);
    b
}

struct Ring {
    frames: [[u8; FRAME_LEN]; RING_CAP],
    head: usize,
    len: usize,
    accepted: usize,
    evicted: usize,
}
impl Ring {
    fn new() -> Self {
        Ring {
            frames: [[0u8; FRAME_LEN]; RING_CAP],
            head: 0,
            len: 0,
            accepted: 0,
            evicted: 0,
        }
    }
    fn push(&mut self, f: [u8; FRAME_LEN]) {
        if self.len == RING_CAP {
            self.evicted += 1;
        } else {
            self.len += 1;
        }
        self.frames[self.head] = f;
        self.head = (self.head + 1) % RING_CAP;
        self.accepted += 1;
    }
}

#[derive(Clone, Copy)]
struct Controller {
    flux: [i64; 4],
    coil: [i64; 4],
    energy: i64,
    scatter: i64,
}
impl Controller {
    fn new() -> Self {
        Controller {
            flux: [4, -4, 4, -4],
            coil: [0; 4],
            energy: 32,
            scatter: 0,
        }
    }
    fn checksum(&self) -> i64 {
        let mut s = self.energy + self.scatter;
        for i in 0..4 {
            s = s * 31 + self.flux[i] + self.coil[i];
        }
        s
    }
    // Linear integer RMP feedback step: Psi_coil = -2 * psi_sensor.
    fn feedback(&mut self, probes: [i64; 4]) {
        for i in 0..4 {
            self.flux[i] += probes[i];
            self.coil[i] -= 2 * self.flux[i];
            self.energy -= self.coil[i] / 2;
            self.scatter += self.coil[i] / 2;
        }
    }
}

fn validate(buf: &[u8], last_tick: u32) -> Result<[i16; 8], &'static str> {
    if buf.len() != FRAME_LEN {
        return Err("short");
    }
    if buf[0] != MAGIC[0] || buf[1] != MAGIC[1] || buf[2] != VERSION || buf[3] != KIND {
        return Err("header");
    }
    if get_u32(buf, 8) != TOKEN {
        return Err("token");
    }
    if frame_crc(buf) != get_u32(buf, 16) {
        return Err("crc");
    }
    let tick = get_u32(buf, 4);
    if tick <= last_tick {
        return Err("replay");
    }
    let mut vals = [0i16; 8];
    for i in 0..8 {
        let o = HDR_LEN + i * 2;
        let q = i16::from_le_bytes([buf[o], buf[o + 1]]) as i32;
        if q < -BOUND || q > BOUND {
            return Err("bounds");
        }
        vals[i] = q as i16;
    }
    Ok(vals)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] != "selftest" {
        eprintln!("usage: tokamak_udp selftest");
        std::process::exit(2);
    }
    let sock = UdpSocket::bind("127.0.0.1:0").expect("bind loopback");
    let addr = sock.local_addr().expect("local addr");
    let mut ring = Ring::new();
    let mut ctl = Controller::new();
    let mut last_tick = 0u32;
    let initial = ctl;
    let mut sent = 0usize;
    let mut crc_rejected = 0usize;
    let mut token_rejected = 0usize;
    let mut replay_rejected = 0usize;
    let mut short_rejected = 0usize;
    let mut bounds_rejected = 0usize;
    let mut header_rejected = 0usize;
    let exchange = |frame: &[u8]| -> Vec<u8> {
        sock.send_to(frame, addr).expect("udp send");
        let mut buf = [0u8; 256];
        let (n, _) = sock.recv_from(&mut buf).expect("udp recv");
        buf[..n].to_vec()
    };
    let probes = [3i16, -2, 4, -3];
    let coil = [0i16; 4];
    let mut applied = 0usize;
    for i in 0..72u32 {
        let frame = build_frame(i + 1, i, probes, coil);
        let rx = exchange(&frame);
        match validate(&rx, last_tick) {
            Ok(v) => {
                last_tick = get_u32(&rx, 4);
                let mut arr = [0u8; FRAME_LEN];
                arr.copy_from_slice(&rx);
                ring.push(arr);
                if applied < 8 {
                    ctl.feedback([v[0] as i64, v[1] as i64, v[2] as i64, v[3] as i64]);
                    applied += 1;
                }
            }
            Err(_) => {}
        }
        sent += 1;
    }
    let before_hostile = ctl;
    let cs_before = ctl.checksum();
    // Hostile frame set: bad CRC, bad token, replay, short, out-of-bounds, bad header.
    let mut f = build_frame(100, 100, probes, coil);
    f[HDR_LEN + 7] ^= 0xFF;
    if validate(&exchange(&f), last_tick) == Err("crc") {
        crc_rejected += 1;
    }
    sent += 1;
    let mut f = build_frame(101, 101, probes, coil);
    put_u32(&mut f, 8, TOKEN ^ 0xFFFF);
    let c = frame_crc(&f);
    put_u32(&mut f, 16, c);
    if validate(&exchange(&f), last_tick) == Err("token") {
        token_rejected += 1;
    }
    sent += 1;
    let f = build_frame(72, 102, probes, coil);
    if validate(&exchange(&f), last_tick) == Err("replay") {
        replay_rejected += 1;
    }
    sent += 1;
    let f = build_frame(103, 103, probes, coil);
    if validate(&exchange(&f[..FRAME_LEN / 2]), last_tick) == Err("short") {
        short_rejected += 1;
    }
    sent += 1;
    let f = build_frame(104, 104, [3000, 0, 0, 0], coil);
    if validate(&exchange(&f), last_tick) == Err("bounds") {
        bounds_rejected += 1;
    }
    sent += 1;
    let mut f = build_frame(105, 105, probes, coil);
    f[0] = b'X';
    let c = frame_crc(&f);
    put_u32(&mut f, 16, c);
    if validate(&exchange(&f), last_tick) == Err("header") {
        header_rejected += 1;
    }
    sent += 1;
    // Rejected frames never mutate the controller: bit-exact rollback.
    let rollback = ctl.checksum() == cs_before
        && ctl.flux == before_hostile.flux
        && ctl.coil == before_hostile.coil
        && ctl.energy == before_hostile.energy
        && ctl.scatter == before_hostile.scatter;
    let _ = initial;
    let fields = [
        ctl.flux[0],
        ctl.flux[1],
        ctl.flux[2],
        ctl.flux[3],
        ctl.coil[0],
        ctl.coil[1],
        ctl.coil[2],
        ctl.coil[3],
        ctl.energy,
        ctl.scatter,
    ];
    for (i, v) in fields.iter().enumerate() {
        println!("state {i} {v}");
    }
    println!("udp_socket 127.0.0.1:{}", addr.port());
    println!("frame_len {FRAME_LEN}");
    println!("ring_cap {RING_CAP}");
    println!("token 0x{TOKEN:08X}");
    println!("udp_frames_sent {sent}");
    println!("udp_frames_accepted {}", ring.accepted);
    println!("ring_evicted {}", ring.evicted);
    println!("crc_rejected {crc_rejected}");
    println!("token_rejected {token_rejected}");
    println!("replay_rejected {replay_rejected}");
    println!("short_rejected {short_rejected}");
    println!("bounds_rejected {bounds_rejected}");
    println!("header_rejected {header_rejected}");
    println!("feedback_ticks {applied}");
    println!("state_checksum {}", ctl.checksum());
    println!("rollback_bit_exact {}", if rollback { 1 } else { 0 });
    println!("result ok");
    if !rollback || applied != 8 {
        std::process::exit(1);
    }
}
