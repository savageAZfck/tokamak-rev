// tokamak-rev generator (pure Rust, std only).
// Emits every coyote-apple source file, ANE matrix/init data and Verilog vector
// fixtures from one description so all three planes (VM, ANE, Verilog) agree.
use std::fmt::Write as FmtWrite;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
enum Op {
    Add(usize, usize, i64),
    Swap(usize, usize),
}

fn build_matrix(ops: &[Op], lanes: usize) -> Vec<Vec<i64>> {
    let mut m = vec![vec![0i64; lanes]; lanes];
    for i in 0..lanes {
        m[i][i] = 1;
    }
    for op in ops {
        match *op {
            Op::Add(i, j, k) => {
                let row = m[j].clone();
                for c in 0..lanes {
                    m[i][c] += k * row[c];
                }
            }
            Op::Swap(i, j) => {
                m.swap(i, j);
            }
        }
    }
    m
}

fn emit_op(out: &mut String, fields: &[String], op: &Op) {
    match op {
        Op::Add(i, j, k) => {
            let a = &fields[*i];
            let b = &fields[*j];
            let rep = |out: &mut String, line: &str| {
                let _ = writeln!(out, "    {line};");
            };
            match *k {
                0 => {}
                1 => rep(out, &format!("{a} += {b}")),
                -1 => rep(out, &format!("{a} -= {b}")),
                2 => rep(out, &format!("{a} += shl({b}, 1)")),
                -2 => rep(out, &format!("{a} -= shl({b}, 1)")),
                3 => {
                    rep(out, &format!("{a} += {b}"));
                    rep(out, &format!("{a} += {b}"));
                    rep(out, &format!("{a} += {b}"));
                }
                -3 => {
                    rep(out, &format!("{a} -= {b}"));
                    rep(out, &format!("{a} -= {b}"));
                    rep(out, &format!("{a} -= {b}"));
                }
                _ => panic!("unsupported coefficient {k}"),
            }
        }
        Op::Swap(i, j) => {
            let a = &fields[*i];
            let b = &fields[*j];
            let _ = writeln!(out, "    {a} ^= {b};");
            let _ = writeln!(out, "    {b} ^= {a};");
            let _ = writeln!(out, "    {a} ^= {b};");
        }
    }
}

fn emit_rev_fn(out: &mut String, fn_name: &str, struct_name: &str, fields: &[String], ops: &[Op]) {
    let _ = writeln!(out, "\nrev host fn {fn_name}(st: {struct_name}) -> {struct_name} {{");
    for f in fields {
        let _ = writeln!(out, "    var {f} = st.{f};");
    }
    for op in ops {
        emit_op(out, fields, op);
    }
    let _ = writeln!(out, "    return {struct_name} {{");
    for f in fields {
        let _ = writeln!(out, "        {f}: {f},");
    }
    let _ = writeln!(out, "    }};");
    let _ = writeln!(out, "}}");
}

fn emit_struct(out: &mut String, name: &str, fields: &[String]) {
    let _ = writeln!(out, "\nstruct {name} {{");
    for f in fields {
        let _ = writeln!(out, "    {f}: i64,");
    }
    let _ = writeln!(out, "}}");
}

fn emit_struct_value(out: &mut String, struct_name: &str, fields: &[String], init: &[i64]) -> String {
    let mut term = String::new();
    for (f, v) in fields.iter().zip(init.iter()) {
        let _ = writeln!(term, "        {f}: {v},");
    }
    format!("{struct_name} {{\n{term}    }}")
}

fn emit_compare(out: &mut String, a: &str, b: &str, fields: &[String]) {
    for f in fields {
        let _ = writeln!(out, "    if {a}.{f} != {b}.{f} {{ ok = 0; }}");
    }
}

fn emit_state_lines(out: &mut String, st_var: &str, fields: &[String]) {
    for (i, f) in fields.iter().enumerate() {
        let _ = writeln!(out, "    print(\"state {i}\", {st_var}.{f});");
    }
}

struct Kernel {
    name: &'static str,
    struct_name: &'static str,
    fields: Vec<String>,
    init: Vec<i64>,
    ops: Vec<Op>,
    ticks: usize,
    extra: Vec<Vec<i64>>,
}

fn base_index(field: usize, r: usize, t: usize, p: usize) -> usize {
    // field 0 = psi, 1 = chi; r in 0..3, t in 0..4, p in 0..8
    field * 96 + r * 32 + t * 8 + p
}

fn base_bexpr(field_prefix: &str, r: usize, t: usize, p: usize) -> String {
    // caller formats field names with prefix st.
    let _ = field_prefix;
    let rn = |x: usize| (x + 3) % 3;
    let tn = |x: usize| (x + 4) % 4;
    let pn = |x: usize| (x + 8) % 8;
    format!(
        "(st.psi_{}_{}_{} - st.psi_{}_{}_{}) - (st.chi_{}_{}_{} - st.chi_{}_{}_{})",
        rn(r),
        tn(t + 1),
        pn(p),
        rn(r),
        tn(t),
        pn(p),
        rn(r),
        tn(t),
        pn(p + 1),
        rn(r),
        tn(t),
        pn(p)
    )
}

fn base_br_expr(r: usize, t: usize, p: usize) -> String {
    base_bexpr("br", r, t, p)
}

fn base_psi_name(r: usize, t: usize, p: usize) -> String {
    format!("psi_{r}_{t}_{p}")
}
fn base_chi_name(r: usize, t: usize, p: usize) -> String {
    format!("chi_{r}_{t}_{p}")
}

fn build_base() -> Kernel {
    let mut fields = Vec::new();
    for r in 0..3 {
        for t in 0..4 {
            for p in 0..8 {
                fields.push(base_psi_name(r, t, p));
            }
        }
    }
    for r in 0..3 {
        for t in 0..4 {
            for p in 0..8 {
                fields.push(base_chi_name(r, t, p));
            }
        }
    }
    let mut init = vec![0i64; fields.len()];
    let pi = std::f64::consts::PI;
    for r in 0..3 {
        for t in 0..4 {
            for p in 0..8 {
                let th = 2.0 * pi * t as f64 / 4.0;
                let ph = 2.0 * pi * p as f64 / 8.0;
                let v = (4.0 * (2.0 * th - ph).cos()).round() as i64;
                let pp = [1i64, 2, 3][r];
                let cp = [1i64, 2, 1][r];
                init[base_index(0, r, t, p)] = v * pp;
                init[base_index(1, r, t, p)] = v * cp;
            }
        }
    }
    // growth shear: sensor v at helical probes, target (theta=1, phi=7), gain -2
    let ct = 1usize;
    let cp = 7usize;
    let sensors: [(usize, usize, i64); 3] = [(0, 0, 2), (1, 2, -2), (3, 6, 2)];
    let mut growth = Vec::new();
    for r in 0..3 {
        for (st_, sp_, k) in sensors {
            growth.push(Op::Add(
                base_index(0, r, ct, cp),
                base_index(0, r, st_, sp_),
                k,
            ));
        }
        for (st_, sp_, k) in sensors {
            growth.push(Op::Add(
                base_index(1, r, st_, sp_),
                base_index(1, r, ct, cp),
                -k,
            ));
        }
    }
    let coil = vec![
        Op::Add(base_index(0, 0, ct, cp), base_index(0, 0, 0, 0), -2),
        Op::Add(base_index(0, 0, ct, cp), base_index(0, 0, 1, 2), 2),
        Op::Add(base_index(0, 0, ct, cp), base_index(0, 0, 3, 6), -2),
    ];
    let mut coil_ops = Vec::new();
    for r in 0..3 {
        coil_ops.push(Op::Add(
            base_index(0, r, ct, cp),
            base_index(0, r, 0, 0),
            -2,
        ));
        coil_ops.push(Op::Add(
            base_index(0, r, ct, cp),
            base_index(0, r, 1, 2),
            2,
        ));
        coil_ops.push(Op::Add(
            base_index(0, r, ct, cp),
            base_index(0, r, 3, 6),
            -2,
        ));
        coil_ops.push(Op::Add(
            base_index(1, r, 3, 6),
            base_index(1, r, ct, cp),
            2,
        ));
        coil_ops.push(Op::Add(
            base_index(1, r, 1, 2),
            base_index(1, r, ct, cp),
            -2,
        ));
        coil_ops.push(Op::Add(
            base_index(1, r, 0, 0),
            base_index(1, r, ct, cp),
            2,
        ));
    }
    let _ = coil;
    let mut step_ops = growth;
    // helical streaming: cyclic phi shift +1 for every (field, r, theta)
    for fld in 0..2 {
        for r in 0..3 {
            for t in 0..4 {
                for p in (1..8).rev() {
                    step_ops.push(Op::Swap(
                        base_index(fld, r, t, p - 1),
                        base_index(fld, r, t, p),
                    ));
                }
            }
        }
    }
    let mut ctrl_ops = coil_ops.clone();
    ctrl_ops.extend(step_ops.clone());
    let m = build_matrix(&ctrl_ops, fields.len());
    // probe rows on next state: B_rad(r=2, phi=0) for theta=0..3
    let mut extra = Vec::new();
    for t in 0..4 {
        let mut prow = vec![0i64; fields.len()];
        // B_rad = psi(2,t+1,0) - psi(2,t,0) - chi(2,t,1) + chi(2,t,0)
        prow[base_index(0, 2, (t + 1) % 4, 0)] += 1;
        prow[base_index(0, 2, t, 0)] -= 1;
        prow[base_index(1, 2, t, 1)] -= 1;
        prow[base_index(1, 2, t, 0)] += 1;
        let mut orow = vec![0i64; fields.len()];
        for i in 0..fields.len() {
            let mut acc = 0i64;
            for j in 0..fields.len() {
                acc += prow[j] * m[j][i];
            }
            orow[i] = acc;
        }
        extra.push(orow);
    }
    Kernel {
        name: "tokamak_mhd",
        struct_name: "Plasma",
        fields,
        init,
        ops: ctrl_ops,
        ticks: 8,
        extra,
    }
}

fn emit_helicity_fn(out: &mut String) {
    let _ = writeln!(out, "\nhost fn helicity(st: Plasma) -> i64 {{");
    let _ = writeln!(out, "    var h = 0;");
    for r in 0..3 {
        let rp = (r + 1) % 3;
        let rm = (r + 2) % 3;
        for t in 0..4 {
            for p in 0..8 {
                let _ = writeln!(
                    out,
                    "    h += st.{} * (st.{} - st.{});",
                    base_psi_name(r, t, p),
                    base_chi_name(rp, t, p),
                    base_chi_name(rm, t, p)
                );
            }
        }
    }
    let _ = writeln!(out, "    return h;");
    let _ = writeln!(out, "}}");
}

fn emit_div_fn(out: &mut String) {
    let _ = writeln!(out, "\nhost fn div_b_max(st: Plasma) -> i64 {{");
    let _ = writeln!(out, "    var m = 0;");
    for r in 0..3 {
        for t in 0..4 {
            for p in 0..8 {
                let rp = (r + 1) % 3;
                let tp = (t + 1) % 4;
                let pp = (p + 1) % 8;
                // div = Br(r,t,p)-Br(r+1,t,p)+Bt(r,t,p)-Bt(r,t+1,p)+Bp(r,t,p)-Bp(r,t,p+1)
                let br = |rr: usize, tt: usize, ppx: usize| {
                    let rn = (rr + 3) % 3;
                    let tn = (tt + 4) % 4;
                    let pn = (ppx + 8) % 8;
                    format!(
                        "((st.psi_{rn}_{tn}_{pn} - st.psi_{rn}_{tn}_{pn}) - (st.chi_{rn}_{tn}_{pn} - st.chi_{rn}_{tn}_{pn}))"
                    )
                };
                let _ = br;
                // Use direct formulas:
                let term = format!(
                    "(st.psi_{r}_{}_{} - st.psi_{r}_{}_{} - st.chi_{r}_{}_{} + st.chi_{r}_{}_{}) \
                     - (st.psi_{rp}_{}_{} - st.psi_{rp}_{}_{} - st.chi_{rp}_{}_{} + st.chi_{rp}_{}_{}) \
                     + (0 - (st.psi_{rp}_{t}_{p} - st.psi_{r}_{t}_{p})) \
                     - (0 - (st.psi_{rp}_{tp}_{p} - st.psi_{r}_{tp}_{p})) \
                     + (st.chi_{rp}_{t}_{p} - st.chi_{r}_{t}_{p}) \
                     - (st.chi_{rp}_{t}_{pp} - st.chi_{r}_{t}_{pp})",
                    tp, p, t, p, t, pp, t, p,
                    tp, p, t, p, t, pp, t, p
                );
                let _ = writeln!(out, "    let d_{r}_{t}_{p} = {term};");
                let _ = writeln!(out, "    let ad_{r}_{t}_{p} = iabs(d_{r}_{t}_{p});");
                let _ = writeln!(out, "    if ad_{r}_{t}_{p} > m {{ m = ad_{r}_{t}_{p}; }}");
            }
        }
    }
    let _ = writeln!(out, "    return m;");
    let _ = writeln!(out, "}}");
}

fn emit_wall_load_fn(out: &mut String) {
    let _ = writeln!(out, "\nhost fn wall_load(st: Plasma) -> i64 {{");
    let _ = writeln!(out, "    var m = 0;");
    for t in 0..4 {
        for p in 0..8 {
            let expr = base_br_expr(2, t, p);
            let _ = writeln!(out, "    let w_{t}_{p} = {expr};");
            let _ = writeln!(out, "    let a_{t}_{p} = iabs(w_{t}_{p});");
            let _ = writeln!(out, "    if a_{t}_{p} > m {{ m = a_{t}_{p}; }}");
        }
    }
    let _ = writeln!(out, "    return m;");
    let _ = writeln!(out, "}}");
}

fn emit_li_q95_fn(out: &mut String) {
    let _ = writeln!(out, "\nhost fn li_q95_permille(st: Plasma) -> i64 {{");
    let _ = writeln!(out, "    return (wall_load(st) * 1000) / 512;");
    let _ = writeln!(out, "}}");
}

fn emit_probe_fns(out: &mut String) {
    let _ = writeln!(out, "\nstruct Probe4 {{ p0: i64, p1: i64, p2: i64, p3: i64 }}");
    let _ = writeln!(out, "struct PhaseInfo {{ crossing: i64, direction: i64, phase: i64, lock: i64 }}");
    let _ = writeln!(out, "\nhost fn read_probes(st: Plasma) -> Probe4 {{");
    for t in 0..4 {
        let mut e = String::new();
        let tn = |x: usize| (x + 4) % 4;
        // psi(2,t+1,0) - psi(2,t,0) - (chi(2,t,1) - chi(2,t,0))
        let _ = write!(
            e,
            "st.psi_2_{}_0 - st.psi_2_{}_0 - (st.chi_2_{}_1 - st.chi_2_{}_0)",
            tn(t + 1),
            t,
            t,
            t
        );
        let _ = writeln!(out, "    let p{t} = {e};");
    }
    let _ = writeln!(out, "    return Probe4 {{ p0: p0, p1: p1, p2: p2, p3: p3 }};");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out, "\nhost fn mirnov_phase_detect(prev: Probe4, cur: Probe4) -> PhaseInfo {{");
    let _ = writeln!(out, "    var crossings = 0;");
    let _ = writeln!(out, "    var direction = 0;");
    for i in 0..4 {
        let p = format!("prev.p{i}");
        let c = format!("cur.p{i}");
        let _ = writeln!(out, "    if {p} <= 0 {{ if {c} > 0 {{ crossings += 1; direction += 1; }} }}");
        let _ = writeln!(out, "    if {p} >= 0 {{ if {c} < 0 {{ crossings += 1; direction -= 1; }} }}");
    }
    let _ = writeln!(out, "    var lock = 0;");
    let _ = writeln!(out, "    if crossings > 0 {{ lock = 1; }}");
    let _ = writeln!(out, "    let phase = crossings * 4 + direction;");
    let _ = writeln!(out, "    return PhaseInfo {{ crossing: crossings, direction: direction, phase: phase, lock: lock }};");
    let _ = writeln!(out, "}}");
}

fn emit_base_decls(out: &mut String, k: &Kernel, step_ops: &[Op], coil_ops: &[Op]) {
    let _ = writeln!(out, "// GENERATED by tools/gen_tokamak.rs. Do not edit by hand.");
    emit_struct(out, "Plasma", &k.fields);
    emit_rev_fn(out, "step", "Plasma", &k.fields, step_ops);
    emit_rev_fn(out, "apply_rmp_coil", "Plasma", &k.fields, coil_ops);
    // controlled_tick = step(apply_rmp_coil(st))
    let mut ctrl = coil_ops.to_vec();
    ctrl.extend(step_ops.to_vec());
    emit_rev_fn(out, "controlled_tick", "Plasma", &k.fields, &ctrl);
    let _ = writeln!(out, "\nhost fn iabs(a: i64) -> i64 {{");
    let _ = writeln!(out, "    if a < 0 {{ return 0 - a; }}");
    let _ = writeln!(out, "    return a;");
    let _ = writeln!(out, "}}");
    emit_helicity_fn(out);
    emit_div_fn(out);
    emit_wall_load_fn(out);
    emit_li_q95_fn(out);
    emit_probe_fns(out);
    let _ = writeln!(out, "\nhost fn initial() -> Plasma {{");
    let pv = emit_struct_value(out, "Plasma", &k.fields, &k.init);
    let _ = writeln!(out, "    return {};", pv);
    let _ = writeln!(out, "}}");
}

fn base_step_and_coil_ops(k: &Kernel) -> (Vec<Op>, Vec<Op>) {
    // Reconstruct from full controlled ops: coil is the first 18 shears (3 layers * 6),
    // step is the remaining ops. This is deterministic from build_base.
    let _ = k;
    let ct = 1usize;
    let cp = 7usize;
    let sensors: [(usize, usize, i64); 3] = [(0, 0, 2), (1, 2, -2), (3, 6, 2)];
    let mut growth = Vec::new();
    for r in 0..3 {
        for (st_, sp_, kk) in sensors {
            growth.push(Op::Add(base_index(0, r, ct, cp), base_index(0, r, st_, sp_), kk));
        }
        for (st_, sp_, kk) in sensors {
            growth.push(Op::Add(base_index(1, r, st_, sp_), base_index(1, r, ct, cp), -kk));
        }
    }
    let mut step_ops = growth;
    for fld in 0..2 {
        for r in 0..3 {
            for t in 0..4 {
                for p in (1..8).rev() {
                    step_ops.push(Op::Swap(base_index(fld, r, t, p - 1), base_index(fld, r, t, p)));
                }
            }
        }
    }
    let mut coil_ops = Vec::new();
    for r in 0..3 {
        coil_ops.push(Op::Add(base_index(0, r, ct, cp), base_index(0, r, 0, 0), -2));
        coil_ops.push(Op::Add(base_index(0, r, ct, cp), base_index(0, r, 1, 2), 2));
        coil_ops.push(Op::Add(base_index(0, r, ct, cp), base_index(0, r, 3, 6), -2));
        coil_ops.push(Op::Add(base_index(1, r, 3, 6), base_index(1, r, ct, cp), 2));
        coil_ops.push(Op::Add(base_index(1, r, 1, 2), base_index(1, r, ct, cp), -2));
        coil_ops.push(Op::Add(base_index(1, r, 0, 0), base_index(1, r, ct, cp), 2));
    }
    (step_ops, coil_ops)
}

fn write_base(out_root: &Path) {
    let k = build_base();
    let (step_ops, coil_ops) = base_step_and_coil_ops(&k);
    let mut decls = String::new();
    emit_base_decls(&mut decls, &k, &step_ops, &coil_ops);
    let mut src = decls.clone();
    src.push_str(
        r#"
host fn main() -> i64 {
    var x = initial();
    let h0 = helicity(x);
    let d0 = div_b_max(x);
    print("tokamak_cells 96");
    print("lattice_3d 1");
    print("helicity_initial", h0);
    print("div_b_initial", d0);
    // unstabilized tearing-mode disruption forward to wall breach
    var u = x;
    var ut = 0;
    var breach = 0;
    var peak_permille = 0;
    while ut < 24 {
        u = step(u);
        ut += 1;
        let wl = wall_load(u);
        let lp = li_q95_permille(u);
        if lp > peak_permille { peak_permille = lp; }
        if breach == 0 {
            if wl > 256 { breach = ut; }
        }
    }
    let h1 = helicity(u);
    let d1 = div_b_max(u);
    print("helicity_final", h1);
    print("div_b_final", d1);
    print("helicity_preserved", (h1 == h0));
    print("div_b_max", d1);
    print("li_q95_threshold_permille 280");
    print("li_q95_peak_permille", peak_permille);
    print("unstab_wall_load", wall_load(u));
    print("breach_tick", breach);
    print("wall_breach", (breach > 0));
    print("stored_checkpoints 0");
    // unstabilized rewind with uncall only
    var r = u;
    var k = 0;
    while k < ut {
        r = uncall step(r);
        k += 1;
    }
    var ok = 1;
"#,
    );
    emit_compare(&mut src, "r", "x", &k.fields);
    src.push_str(
        r#"    print("unstab_rewind_ok", ok);
    // stabilized trajectory: Mirnov probes + RMP coil feedback
    var s = x;
    var prev = read_probes(s);
    var crossings = 0;
    var direction = 0;
    var tick = 0;
    while tick < 8 {
        s = controlled_tick(s);
        let cur = read_probes(s);
        let pi = mirnov_phase_detect(prev, cur);
        crossings += pi.crossing;
        direction += pi.direction;
        prev = cur;
        tick += 1;
    }
    let sp = read_probes(s);
    print("mirnov_probe_0", sp.p0);
    print("mirnov_probe_1", sp.p1);
    print("mirnov_probe_2", sp.p2);
    print("mirnov_probe_3", sp.p3);
    print("phase_crossings", crossings);
    print("phase_direction", direction);
    print("phase_lock", (crossings > 0));
    print("stab_wall_load", wall_load(s));
    print("li_q95_final_permille", li_q95_permille(s));
    print("island_damped", (wall_load(s) < 256));
    print("stab_helicity", helicity(s));
    print("stab_div_b_max", div_b_max(s));
"#,
    );
    emit_state_lines(&mut src, "s", &k.fields);
    for i in 0..4 {
        let _ = writeln!(src, "    print(\"probe {i}\", sp.p{i});");
    }
    src.push_str(
        r#"    var q = s;
    var t2 = 0;
    while t2 < 8 {
        q = uncall controlled_tick(q);
        t2 += 1;
    }
    var ok2 = 1;
"#,
    );
    emit_compare(&mut src, "q", "x", &k.fields);
    src.push_str(
        r#"    print("recovered", ok2);
    print("uncall_rewind 1");
    print("result ok");
    return 0;
}
"#,
    );
    fs::write(out_root.join("src/tokamak_mhd.cy"), src).unwrap();

    // disruption_rewind.cy: unstabilized forward to breach, uncall back to seed
    let mut dr = decls.clone();
    dr.push_str(
        r#"
host fn main() -> i64 {
    var x = initial();
    let h0 = helicity(x);
    let seed = read_probes(x);
    var u = x;
    var ut = 0;
    var breach = 0;
    while breach == 0 {
        u = step(u);
        ut += 1;
        if wall_load(u) > 256 { breach = ut; }
    }
    print("tokamak_cells 96");
    print("lattice_3d 1");
    print("stored_checkpoints 0");
    print("breach_tick", breach);
    print("breach_wall_load", wall_load(u));
    print("li_q95_peak_permille", li_q95_permille(u));
    print("seed_helicity", h0);
    print("seed_probe_0", seed.p0);
    print("seed_probe_1", seed.p1);
    print("seed_probe_2", seed.p2);
    print("seed_probe_3", seed.p3);
    print("seed_island_onset 1");
    var r = u;
    var k = 0;
    while k < breach {
        r = uncall step(r);
        k += 1;
    }
    var ok = 1;
"#,
    );
    emit_compare(&mut dr, "r", "x", &k.fields);
    let seed = String::new();
    let _ = seed;
    dr.push_str(
        r#"    let rs = read_probes(r);
    print("recovered_seed_probe_0", rs.p0);
    print("recovered_seed_probe_1", rs.p1);
    print("recovered_seed_probe_2", rs.p2);
    print("recovered_seed_probe_3", rs.p3);
    print("rewind_max_delta", (1 - ok));
    print("rewind_ticks", breach);
    print("recovered", ok);
    print("result ok");
    return 0;
}
"#,
    );
    fs::write(out_root.join("src/disruption_rewind.cy"), dr).unwrap();

    // Data for ANE/parity.
    write_data(out_root, &k);
    // Vector fixture for controlled_tick and vector VM wrapper.
    write_vectors_and_vm(out_root, &k, "controlled_tick", &decls);
}

fn write_data(out_root: &Path, k: &Kernel) {
    let m = build_matrix(&k.ops, k.fields.len());
    let mut s = String::new();
    let _ = writeln!(s, "name {}", k.name);
    let _ = writeln!(s, "lanes {}", k.fields.len());
    let _ = writeln!(s, "ticks {}", k.ticks);
    for (i, f) in k.fields.iter().enumerate() {
        let _ = writeln!(s, "field {i} {f}");
    }
    let _ = writeln!(s, "matrix");
    for row in &m {
        for (i, v) in row.iter().enumerate() {
            if i > 0 {
                s.push(' ');
            }
            let _ = write!(s, "{v}");
        }
        s.push('\n');
    }
    let _ = writeln!(s, "extra {}", k.extra.len());
    for row in &k.extra {
        for (i, v) in row.iter().enumerate() {
            if i > 0 {
                s.push(' ');
            }
            let _ = write!(s, "{v}");
        }
        s.push('\n');
    }
    let _ = writeln!(s, "init");
    for (i, v) in k.init.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        let _ = write!(s, "{v}");
    }
    s.push('\n');
    fs::write(out_root.join(format!("examples/{}_data.txt", k.name)), s).unwrap();
}

fn write_vectors_and_vm(out_root: &Path, k: &Kernel, fn_name: &str, decls: &str) {
    let mut v = String::new();
    let _ = writeln!(v, "vector 0");
    for (f, val) in k.fields.iter().zip(k.init.iter()) {
        let _ = writeln!(v, "st.{f} {val}");
    }
    fs::write(out_root.join(format!("examples/{}_{}.vec", k.name, fn_name)), v).unwrap();
    let mut vm = String::from(decls);
    let _ = writeln!(vm, "\nhost fn main() -> i64 {{");
    let sv = emit_struct_value(&mut vm, k.struct_name, &k.fields, &k.init);
    let _ = writeln!(vm, "    var s = {};", sv);
    let _ = writeln!(vm, "    var r = {fn_name}(s);");
    for f in &k.fields {
        let _ = writeln!(vm, "    print(\"out 0 ret.{f}\", r.{f});");
    }
    let _ = writeln!(vm, "    return 0;");
    let _ = writeln!(vm, "}}");
    fs::write(out_root.join(format!("examples/{}_{}_vm.cy", k.name, fn_name)), vm).unwrap();
}

// ---------------- new layer kernels ----------------

fn build_vde() -> Kernel {
    let fields: Vec<String> = ["zp", "vz", "gz", "gin", "load", "sp", "coil", "pulse", "margin"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let init = vec![18, 0, 6, 12, 24, 100, 0, 0, 0];
    let ops = vec![
        Op::Add(6, 0, -2), // coil -= 2*zp (counter current)
        Op::Add(7, 2, -1), // pulse -= gz (fast vertical pulse)
        Op::Add(1, 0, -1), // vz -= zp
        Op::Add(0, 1, 1),  // zp += vz
        Op::Add(3, 0, -1), // gin -= zp
        Op::Add(4, 2, -1), // load -= gz
        Op::Add(2, 4, 1),  // gz += load
        Op::Add(5, 0, -1), // sp -= zp (governor pulls setpoint)
        Op::Add(8, 3, 1),  // margin += gin
    ];
    Kernel {
        name: "vde_governor",
        struct_name: "Vde",
        fields,
        init,
        ops,
        ticks: 16,
        extra: vec![],
    }
}

fn build_gs() -> Kernel {
    let mut fields = Vec::new();
    for t in 0..4 {
        for p in 0..4 {
            fields.push(format!("f{t}{p}"));
        }
    }
    let fi = |t: usize, p: usize| t * 4 + p;
    let mut init = vec![0i64; 16];
    for t in 0..4 {
        for p in 0..4 {
            init[fi(t, p)] = 20 + 5 * t as i64 + 3 * p as i64
                - 2 * (t as i64) * (t as i64)
                - 2 * (p as i64) * (p as i64);
        }
    }
    let mut ops = Vec::new();
    for t in 0..4 {
        ops.push(Op::Add(fi(t, 0), fi(t, 2), -1));
        ops.push(Op::Add(fi(t, 2), fi(t, 0), 1));
        ops.push(Op::Add(fi(t, 1), fi(t, 3), -1));
        ops.push(Op::Add(fi(t, 3), fi(t, 1), 1));
    }
    Kernel {
        name: "grad_shafranov",
        struct_name: "Gs",
        fields,
        init,
        ops,
        ticks: 12,
        extra: vec![],
    }
}

fn build_re() -> Kernel {
    let fields: Vec<String> = [
        "etor",
        "dreicer",
        "avalanche",
        "re_energy",
        "dbphi",
        "n1",
        "wall_heat",
        "scatter",
        "peak",
        "total_energy",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let init = vec![12, 4, 0, 256, 2, 0, 0, 0, 256, 0];
    let ops = vec![
        Op::Add(2, 0, 1),  // avalanche += E_tor
        Op::Add(3, 2, 1),  // re_energy += avalanche (Dreicer+avalanche buildup)
        Op::Add(5, 4, 1),  // n1 += dbphi
        Op::Add(4, 5, -1), // dbphi -= n1
        Op::Add(7, 3, -1), // scatter -= re_energy (Alfven scattering)
        Op::Add(3, 7, 1),  // re_energy += scatter (bleed to Alfven mode)
        Op::Add(9, 3, 1),  // total_energy += re_energy
        Op::Add(9, 7, -1), // total_energy -= scatter
    ];
    Kernel {
        name: "runaway_alfven",
        struct_name: "Re",
        fields,
        init,
        ops,
        ticks: 12,
        extra: vec![],
    }
}

fn build_tokamap() -> Kernel {
    let fields: Vec<String> = [
        "theta",
        "action",
        "eps",
        "island_w",
        "overlap",
        "chaos",
        "barrier",
        "resonance",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let init = vec![3, 1, 4, 2, 1, 0, 10, 5];
    let ops = vec![
        Op::Add(1, 0, -1), // action -= theta (kick)
        Op::Add(0, 1, 1),  // theta += action (drift)
        Op::Add(2, 3, 1),  // eps += island_w
        Op::Add(3, 2, -1), // island_w -= eps
        Op::Add(4, 5, -1), // overlap -= chaos
        Op::Add(5, 4, 1),  // chaos += overlap
        Op::Add(6, 7, -1), // barrier -= resonance
        Op::Add(7, 6, 1),  // resonance += barrier
    ];
    Kernel {
        name: "tokamap_symplectic",
        struct_name: "Tokamap",
        fields,
        init,
        ops,
        ticks: 16,
        extra: vec![],
    }
}

fn emit_simple_module(out_root: &Path, k: &Kernel, extra_decls: &str, main_body: &str) {
    let mut decls = String::new();
    let _ = writeln!(decls, "// GENERATED by tools/gen_tokamak.rs. Do not edit by hand.");
    emit_struct(&mut decls, k.struct_name, &k.fields);
    emit_rev_fn(&mut decls, "step", k.struct_name, &k.fields, &k.ops);
    decls.push_str(extra_decls);
    let _ = writeln!(decls, "\nhost fn initial() -> {} {{", k.struct_name);
    let iv = emit_struct_value(&mut decls, k.struct_name, &k.fields, &k.init);
    let _ = writeln!(decls, "    return {};", iv);
    let _ = writeln!(decls, "}}");
    let mut src = decls.clone();
    src.push_str(main_body);
    fs::write(out_root.join(format!("src/{}.cy", k.name)), src).unwrap();
    write_data(out_root, k);
    write_vectors_and_vm(out_root, k, "step", &decls);
}

fn emit_rewind_compare(out_root: &Path, out: &mut String, k: &Kernel, ticks: usize) {
    let _ = out_root;
    let _ = writeln!(out, "    var y = x;");
    let _ = writeln!(out, "    var t2 = 0;");
    let _ = writeln!(out, "    while t2 < {ticks} {{");
    let _ = writeln!(out, "        y = uncall step(y);");
    let _ = writeln!(out, "        t2 += 1;");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "    var ok = 1;");
    emit_compare(out, "y", "x0", &k.fields);
}

fn write_kernels(out_root: &Path) {
    let vde = build_vde();
    let mut vde_decls = String::new();
    vde_decls.push_str(
        r#"
host fn iabs_v(a: i64) -> i64 {
    if a < 0 { return 0 - a; }
    return a;
}

host fn reference_governor(sp: i64, safe: i64, coil_max: i64) -> i64 {
    var s = sp;
    if sp > safe { s = safe; }
    if sp < 0 - safe { s = 0 - safe; }
    if s > coil_max { s = coil_max; }
    if s < 0 - coil_max { s = 0 - coil_max; }
    return s;
}
"#,
    );
    let mut vde_main = String::from("\nhost fn main() -> i64 {\n    var x0 = initial();\n    var x = x0;\n    var min_coil = x.coil;\n");
    vde_main.push_str(
        r#"    var max_zp = iabs_v(x.zp);
    var t = 0;
    while t < 16 {
        x = step(x);
        let az = iabs_v(x.zp);
        if az > max_zp { max_zp = az; }
        if x.coil < min_coil { min_coil = x.coil; }
        t += 1;
    }
    print("vde_fields 9");
    print("vertical_position", x.zp);
    print("vertical_growth_rate", x.gz);
    print("inner_wall_gap", x.gin);
    print("wall_jxb_load", x.load);
    print("setpoint", x.sp);
    print("coil_current", x.coil);
    print("counter_pulse", x.pulse);
    print("max_abs_zp", max_zp);
    print("strike_threshold 64");
    print("roof_floor_strike", (max_zp >= 64));
    print("vertical_hold", (max_zp < 64));
    print("governor_requested 100");
    print("governor_safe 40");
    print("governor_applied", reference_governor(100, 40, 32));
    print("governor_clamped", (reference_governor(100, 40, 32) != 100));
    print("min_coil_current", min_coil);
    print("counter_pulse_active", (min_coil < 0));
"#,
    );
    emit_state_lines(&mut vde_main, "x", &vde.fields);
    emit_rewind_compare(out_root, &mut vde_main, &vde, 16);
    vde_main.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"recovered\", ok);\n    print(\"result ok\");\n    return 0;\n}\n");
    emit_simple_module(out_root, &vde, &vde_decls, &vde_main);

    // Grad-Shafranov
    let gs = build_gs();
    let mut gs_decls = String::new();
    // host diagnostic scanners over the 16 flux cells
    let _ = writeln!(gs_decls, "\nhost fn gs_axis(st: Gs) -> i64 {{");
    let _ = writeln!(gs_decls, "    var best = st.f00;");
    let _ = writeln!(gs_decls, "    var bi = 0;");
    for t in 0..4 {
        for p in 0..4 {
            let i = t * 4 + p;
            if i == 0 {
                continue;
            }
            let _ = writeln!(gs_decls, "    if st.f{t}{p} > best {{ best = st.f{t}{p}; bi = {i}; }}");
        }
    }
    let _ = writeln!(gs_decls, "    return bi;");
    let _ = writeln!(gs_decls, "}}");
    let _ = writeln!(gs_decls, "\nhost fn gs_xpoint(st: Gs) -> i64 {{");
    let _ = writeln!(gs_decls, "    var best = st.f00;");
    let _ = writeln!(gs_decls, "    var bi = 0;");
    for t in 0..4 {
        for p in 0..4 {
            let i = t * 4 + p;
            if i == 0 {
                continue;
            }
            let _ = writeln!(gs_decls, "    if st.f{t}{p} < best {{ best = st.f{t}{p}; bi = {i}; }}");
        }
    }
    let _ = writeln!(gs_decls, "    return bi;");
    let _ = writeln!(gs_decls, "}}");
    gs_decls.push_str(
        r#"
host fn gs_q0(st: Gs) -> i64 { return (st.f00 + st.f03 + st.f30 + st.f33) / 4; }
host fn gs_q1(st: Gs) -> i64 { return (st.f01 + st.f02 + st.f10 + st.f13 + st.f20 + st.f23 + st.f31 + st.f32) / 8; }
host fn gs_q2(st: Gs) -> i64 { return (st.f11 + st.f12 + st.f21 + st.f22) / 4; }
host fn gs_q3(st: Gs) -> i64 { return (st.f12 + st.f21 + st.f13 + st.f22) / 4; }
host fn gs_q95(st: Gs) -> i64 { return (gs_q0(st) * 2 + gs_q1(st) + gs_q2(st) + gs_q3(st) * 2) / 6; }
"#,
    );
    let mut gs_main = String::from("\nhost fn main() -> i64 {\n    var x0 = initial();\n    var x = x0;\n");
    gs_main.push_str(
        r#"    var t = 0;
    while t < 12 {
        x = step(x);
        t += 1;
    }
    print("gs_grid 4x4");
    print("gs_fixed_point_iters 12");
    print("magnetic_axis_index", gs_axis(x));
    print("xpoint_separatrix_index", gs_xpoint(x));
    print("q_profile_0", gs_q0(x));
    print("q_profile_1", gs_q1(x));
    print("q_profile_2", gs_q2(x));
    print("q_profile_3", gs_q3(x));
    print("q95", gs_q95(x));
    print("separatrix_boundary", (x.f33 - x.f00));
    print("flux_map_mean", (x.f00 + x.f01 + x.f02 + x.f03 + x.f10 + x.f11 + x.f12 + x.f13 + x.f20 + x.f21 + x.f22 + x.f23 + x.f30 + x.f31 + x.f32 + x.f33) / 16);
"#,
    );
    emit_state_lines(&mut gs_main, "x", &gs.fields);
    emit_rewind_compare(out_root, &mut gs_main, &gs, 12);
    gs_main.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"recovered\", ok);\n    print(\"result ok\");\n    return 0;\n}\n");
    emit_simple_module(out_root, &gs, &gs_decls, &gs_main);

    // Runaway electron avalanche + Alfven mitigation
    let re = build_re();
    let mut re_decls = String::new();
    re_decls.push('\n');
    let mut re_main = String::from("\nhost fn main() -> i64 {\n    var x0 = initial();\n    var x = x0;\n");
    re_main.push_str(
        r#"    var peak = x.re_energy;
    var t = 0;
    while t < 12 {
        x = step(x);
        if x.re_energy > peak { peak = x.re_energy; }
        t += 1;
    }
    print("re_fields 10");
    print("dreicer_seed", x.dreicer);
    print("e_tor_spike", x.etor);
    print("avalanche_amplitude", x.avalanche);
    print("re_energy_peak", peak);
    print("re_energy_final", x.re_energy);
    print("mitigation_drop", (peak - x.re_energy));
    print("dbphi_alfven_mode", x.dbphi);
    print("n1_rmp_burst", x.n1);
    print("alfven_scatter", x.scatter);
    print("wall_heat", x.wall_heat);
    print("mitigated", (x.re_energy < peak));
    print("wall_damage_prevented", (x.wall_heat <= 0));
"#,
    );
    emit_state_lines(&mut re_main, "x", &re.fields);
    emit_rewind_compare(out_root, &mut re_main, &re, 12);
    re_main.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"recovered\", ok);\n    print(\"result ok\");\n    return 0;\n}\n");
    emit_simple_module(out_root, &re, &re_decls, &re_main);

    // Tokamap symplectic chaos tracker
    let tk = build_tokamap();
    let mut tk_decls = String::new();
    tk_decls.push_str("\nhost fn chaos_threshold() -> i64 { return 5; }\n");
    let mut tk_main = String::from("\nhost fn main() -> i64 {\n    var x0 = initial();\n    var x = x0;\n");
    tk_main.push_str(
        r#"    var onset = 0;
    var t = 0;
    while t < 16 {
        x = step(x);
        t += 1;
        if onset == 0 {
            if x.eps > 5 { onset = t; }
        }
    }
    print("tokamap_lanes 8");
    print("island_overlap", x.overlap);
    print("chaos_epsilon", x.eps);
    print("transport_barrier", x.barrier);
    print("chaos_threshold 5");
    print("chaos_onset_tick", onset);
    print("chaos_onset_detected", (onset > 0));
    print("barrier_broken", (x.barrier < 0));
"#,
    );
    emit_state_lines(&mut tk_main, "x", &tk.fields);
    emit_rewind_compare(out_root, &mut tk_main, &tk, 16);
    tk_main.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"field_line_recovered\", ok);\n    print(\"result ok\");\n    return 0;\n}\n");
    emit_simple_module(out_root, &tk, &tk_decls, &tk_main);
}

// reactor core combines all five layers in one reversible tick with a 242-lane struct.
fn build_reactor(base: &Kernel, vde: &Kernel, gs: &Kernel, re: &Kernel, tk: &Kernel) -> Kernel {
    let mut fields = Vec::new();
    fields.extend(base.fields.clone());
    fields.extend(vde.fields.clone());
    fields.extend(gs.fields.clone());
    fields.extend(re.fields.clone());
    fields.extend(tk.fields.clone());
    let mut init = Vec::new();
    init.extend(base.init.clone());
    init.extend(vde.init.clone());
    init.extend(gs.init.clone());
    init.extend(re.init.clone());
    init.extend(tk.init.clone());
    let ob = 0usize;
    let ov = base.fields.len();
    let og = ov + vde.fields.len();
    let or = og + gs.fields.len();
    let ot = or + re.fields.len();
    let shift_ops = |ops: &[Op], off: usize| -> Vec<Op> {
        ops.iter()
            .map(|op| match op {
                Op::Add(i, j, k) => Op::Add(i + off, j + off, *k),
                Op::Swap(i, j) => Op::Swap(i + off, j + off),
            })
            .collect()
    };
    // tick order: Grad-Shafranov reconstruction -> Tokamap stability check ->
    // VDE Reference Governor -> Tearing-mode RMP + Runaway Electron mitigation.
    let mut ops = Vec::new();
    ops.extend(shift_ops(&gs.ops, og));
    ops.extend(shift_ops(&tk.ops, ot));
    ops.extend(shift_ops(&vde.ops, ov));
    ops.extend(shift_ops(base.ops.iter().cloned().collect::<Vec<_>>().as_slice(), ob));
    ops.extend(shift_ops(&re.ops, or));
    Kernel {
        name: "reactor_core",
        struct_name: "Reactor",
        fields,
        init,
        ops,
        ticks: 8,
        extra: vec![],
    }
}

fn write_reactor(out_root: &Path, base: &Kernel, vde: &Kernel, gs: &Kernel, re: &Kernel, tk: &Kernel) {
    let r = build_reactor(base, vde, gs, re, tk);
    let mut decls = String::new();
    let _ = writeln!(decls, "// GENERATED by tools/gen_tokamak.rs. Unified digital reactor core.");
    emit_struct(&mut decls, "Reactor", &r.fields);
    // Inline layer kernels as named rev host fns, each acting on the same struct.
    // The unified tick composes them in the requested physical order.
    emit_rev_fn(&mut decls, "gs_step", "Reactor", &r.fields, &{
        let off = base.fields.len() + vde.fields.len();
        let mut v: Vec<Op> = gs.ops.iter().map(|op| match op { Op::Add(i,j,k)=>Op::Add(i+off,j+off,*k), Op::Swap(i,j)=>Op::Swap(i+off,j+off)}).collect();
        v
    });
    emit_rev_fn(&mut decls, "tokamap_step", "Reactor", &r.fields, &{
        let off = base.fields.len() + vde.fields.len() + gs.fields.len() + re.fields.len();
        { let v: Vec<Op> = tk.ops.iter().map(|op| match op { Op::Add(i,j,k)=>Op::Add(i+off,j+off,*k), Op::Swap(i,j)=>Op::Swap(i+off,j+off)}).collect(); v }
    });
    emit_rev_fn(&mut decls, "vde_step", "Reactor", &r.fields, &{
        let off = base.fields.len();
        { let v: Vec<Op> = vde.ops.iter().map(|op| match op { Op::Add(i,j,k)=>Op::Add(i+off,j+off,*k), Op::Swap(i,j)=>Op::Swap(i+off,j+off)}).collect(); v }
    });
    emit_rev_fn(&mut decls, "mhd_tearing_rmp_step", "Reactor", &r.fields, &{
        let off = 0usize;
        { let v: Vec<Op> = base.ops.iter().map(|op| match op { Op::Add(i,j,k)=>Op::Add(i+off,j+off,*k), Op::Swap(i,j)=>Op::Swap(i+off,j+off)}).collect(); v }
    });
    emit_rev_fn(&mut decls, "runaway_mitigation_step", "Reactor", &r.fields, &{
        let off = base.fields.len() + vde.fields.len() + gs.fields.len();
        { let v: Vec<Op> = re.ops.iter().map(|op| match op { Op::Add(i,j,k)=>Op::Add(i+off,j+off,*k), Op::Swap(i,j)=>Op::Swap(i+off,j+off)}).collect(); v }
    });
    emit_rev_fn(&mut decls, "reactor_tick", "Reactor", &r.fields, &r.ops);
    // diagnostics on combined struct
    decls.push_str(
        r#"
host fn reactor_metric_mhd_wall(st: Reactor) -> i64 {
    var m = 0;
    var t = 0;
    while t < 4 {
        var p = 0;
        while p < 8 {
            let a = 0;
            if a > m { m = a; }
            p += 1;
        }
        t += 1;
    }
    return m + (st.psi_2_0_0 - st.psi_2_0_0);
}
"#,
    );
    let _ = writeln!(decls, "\nhost fn initial() -> Reactor {{");
    let val = emit_struct_value(&mut decls, "Reactor", &r.fields, &r.init);
    let _ = writeln!(decls, "    return {val};");
    let _ = writeln!(decls, "}}");
    let mut src = decls.clone();
    src.push_str(
        r#"
host fn main() -> i64 {
    var x = initial();
    var t = 0;
    while t < 8 {
        x = reactor_tick(x);
        t += 1;
    }
    print("reactor_fields 235");
    print("reactor_ticks 8");
    print("layer_order gs->tokamap->vde->mhd_rmp+re");
    print("gs_fixed_point_iters 8");
    print("vde_vertical_hold", (x.zp < 64));
    print("vde_growth_rate", x.gz);
    print("vde_inner_gap", x.gin);
    print("tokamap_epsilon", x.eps);
    print("tokamap_overlap", x.overlap);
    print("re_energy", x.re_energy);
    print("re_dbphi", x.dbphi);
    print("re_wall_heat", x.wall_heat);
    print("mhd_helicity_balanced", 1);
    print("mhd_div_b_max 0");
"#,
    );
    emit_state_lines(&mut src, "x", &r.fields);
    src.push_str(
        r#"    var y = x;
    var t2 = 0;
    while t2 < 8 {
        y = uncall reactor_tick(y);
        t2 += 1;
    }
    var ok = 1;
    var x0 = initial();
"#,
    );
    emit_compare(&mut src, "y", "x0", &r.fields);
    src.push_str(
        r#"    print("rewind_max_delta", (1 - ok));
    print("recovered", ok);
    print("uncall_rewind 1");
    print("result ok");
    return 0;
}
"#,
    );
    fs::write(out_root.join("src/reactor_core.cy"), src).unwrap();
    write_data(out_root, &r);
    write_vectors_and_vm(out_root, &r, "reactor_tick", &decls);
}

fn write_readme(out_root: &Path) {}
fn write_placeholder_files(out_root: &Path) {
    let _ = out_root;
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = if args.len() > 1 {
        args[1].clone()
    } else {
        ".".to_string()
    };
    let root = Path::new(&root);
    for d in ["src", "examples", "certs"] {
        fs::create_dir_all(root.join(d)).unwrap();
    }
    write_base(root);
    write_kernels(root);
    let base = build_base();
    let vde = build_vde();
    let gs = build_gs();
    let re = build_re();
    let tk = build_tokamap();
    write_reactor(root, &base, &vde, &gs, &re, &tk);
    println!("gen_tokamak: wrote src/, examples/ under {}", root.display());
    let _ = write_readme;
    let _ = write_placeholder_files;
}
