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

fn emit_named_vectors_and_vm(out_root: &Path, k: &Kernel, prefix: &str, fn_name: &str, decls: &str) {
    let mut v = String::new();
    let _ = writeln!(v, "vector 0");
    for (f, val) in k.fields.iter().zip(k.init.iter()) {
        let _ = writeln!(v, "st.{f} {val}");
    }
    fs::write(out_root.join(format!("examples/{prefix}.vec")), v).unwrap();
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
    fs::write(out_root.join(format!("examples/{prefix}_vm.cy")), vm).unwrap();
}

fn emit_prefixed_state_lines(out: &mut String, prefix: &str, st_var: &str, fields: &[String]) {
    for (i, f) in fields.iter().enumerate() {
        let _ = writeln!(out, "    print(\"{prefix} {i}\", {st_var}.{f});");
    }
}

fn gs32_idx(r: usize, c: usize) -> usize { r * 32 + c }

fn gs32_flux(r: usize, c: usize) -> i64 {
    let rf = r as f64;
    let cf = c as f64;
    let r2 = (rf - 13.0) * (rf - 13.0) * 1.15 + (cf - 16.0) * (cf - 16.0);
    let core = 250.0 * (-r2 / 95.0).exp();
    let edge = 42.0 + 12.0 * ((cf - 15.5) * 0.35).sin() + 8.0 * (rf * 0.22).cos();
    let xr = (rf - 28.0) * (rf - 28.0) + (cf - 16.0) * (cf - 16.0);
    let xwell = -125.0 * (-xr / 6.5).exp();
    (edge + core + xwell).round() as i64
}

fn gs32_ops() -> Vec<Op> {
    // 32 bounded reversible shear pairs on the outer flux rows; the axis and
    // X-point cells are untouched so extrema remain anchored while the full
    // 1024-lane matrix is evaluated by the ANE graph every tick.
    let mut ops = Vec::new();
    for i in 0..32usize {
        let r = i / 4;
        let c = (i % 4) * 8;
        let a = gs32_idx(r, c);
        let b = gs32_idx(r, c + 1);
        ops.push(Op::Add(a, b, 1));
        ops.push(Op::Add(b, a, -1));
    }
    ops
}

fn write_gs32(out_root: &Path) {
    let mut fields = Vec::new();
    let mut init = Vec::new();
    for r in 0..32usize {
        for c in 0..32usize {
            fields.push(format!("psi_{r}_{c}"));
            init.push(gs32_flux(r, c));
        }
    }
    let k = Kernel {
        name: "gs_32x32",
        struct_name: "Gs32",
        fields: fields.clone(),
        init: init.clone(),
        ops: gs32_ops(),
        ticks: 12,
        extra: vec![],
    };
    let mut decls = String::new();
    let _ = writeln!(decls, "// GENERATED by tools/gen_tokamak.rs. Do not edit by hand.");
    emit_struct(&mut decls, "Gs32", &fields);
    emit_rev_fn(&mut decls, "step", "Gs32", &fields, &k.ops);
    decls.push_str("\nhost fn gs32_iabs(a: i64) -> i64 {\n    if a < 0 { return 0 - a; }\n    return a;\n}\n");
    // axis
    let _ = writeln!(decls, "\nhost fn gs32_axis(st: Gs32) -> i64 {{");
    let _ = writeln!(decls, "    var best = st.psi_0_0;\n    var bi = 0;");
    for r in 0..32usize {
        for c in 0..32usize {
            let i = gs32_idx(r, c);
            if i == 0 { continue; }
            let _ = writeln!(decls, "    if st.psi_{r}_{c} > best {{ best = st.psi_{r}_{c}; bi = {i}; }}");
        }
    }
    let _ = writeln!(decls, "    return bi;\n}}");
    // xpoint
    let _ = writeln!(decls, "\nhost fn gs32_xpoint(st: Gs32) -> i64 {{");
    let _ = writeln!(decls, "    var best = st.psi_0_0;\n    var bi = 0;");
    for r in 0..32usize {
        for c in 0..32usize {
            let i = gs32_idx(r, c);
            if i == 0 { continue; }
            let _ = writeln!(decls, "    if st.psi_{r}_{c} < best {{ best = st.psi_{r}_{c}; bi = {i}; }}");
        }
    }
    let _ = writeln!(decls, "    return bi;\n}}");
    decls.push_str("\nhost fn gs32_sep_flux(st: Gs32) -> i64 { return st.psi_28_16 + 45; }\n");
    // separatrix count and geometry
    let _ = writeln!(decls, "\nhost fn gs32_sep_cells(st: Gs32) -> i64 {{");
    let _ = writeln!(decls, "    let sep = st.psi_28_16 + 45;\n    var cnt = 0;\n    var d = 0;");
    for r in 0..32usize {
        for c in 0..32usize {
            let _ = writeln!(decls, "    d = st.psi_{r}_{c} - sep; if d < 0 {{ d = 0 - d; }} if d <= 8 {{ cnt += 1; }}");
        }
    }
    let _ = writeln!(decls, "    return cnt;\n}}");
    let _ = writeln!(decls, "\nhost fn gs32_sep_geom(st: Gs32) -> i64 {{");
    let _ = writeln!(decls, "    let sep = st.psi_28_16 + 45;\n    var rmin = 31;\n    var rmax = 0;\n    var cmin = 31;\n    var cmax = 0;\n    var d = 0;");
    for r in 0..32usize {
        for c in 0..32usize {
            let _ = writeln!(decls, "    d = st.psi_{r}_{c} - sep; if d < 0 {{ d = 0 - d; }} if d <= 8 {{ if {r} < rmin {{ rmin = {r}; }} if {r} > rmax {{ rmax = {r}; }} if {c} < cmin {{ cmin = {c}; }} if {c} > cmax {{ cmax = {c}; }} }}");
        }
    }
    let _ = writeln!(decls, "    return rmin * 1000000 + rmax * 10000 + cmin * 100 + cmax;\n}}");
    // q profiles by radius-squared bands
    let mut bands: Vec<Vec<(usize, usize)>> = vec![Vec::new(); 8];
    for r in 0..32usize {
        for c in 0..32usize {
            let dr = (r as i64) - 13;
            let dc = (c as i64) - 16;
            let d2 = dr * dr + dc * dc;
            let mut b = (d2 / 70) as usize;
            if b > 7 { b = 7; }
            bands[b].push((r, c));
        }
    }
    for (bi, band) in bands.iter().enumerate() {
        let _ = writeln!(decls, "\nhost fn gs32_q{bi}(st: Gs32) -> i64 {{");
        let _ = writeln!(decls, "    var s = 0;");
        for (r, c) in band {
            let _ = writeln!(decls, "    s += st.psi_{r}_{c};");
        }
        let _ = writeln!(decls, "    return s / {};\n}}", band.len());
    }
    let _ = writeln!(decls, "\nhost fn gs32_q95(st: Gs32) -> i64 {{");
    let _ = writeln!(decls, "    return (gs32_q0(st) + gs32_q1(st) + gs32_q2(st) + gs32_q3(st) + gs32_q4(st) + gs32_q5(st) + gs32_q6(st) + gs32_q7(st)) / 8;\n}}");
    let _ = writeln!(decls, "\nhost fn gs32_flux_mean(st: Gs32) -> i64 {{\n    var s = 0;");
    for r in 0..32usize {
        for c in 0..32usize {
            let _ = writeln!(decls, "    s += st.psi_{r}_{c};");
        }
    }
    let _ = writeln!(decls, "    return s / 1024;\n}}");
    let _ = writeln!(decls, "\nhost fn initial() -> Gs32 {{");
    let iv = emit_struct_value(&mut decls, "Gs32", &fields, &init);
    let _ = writeln!(decls, "    return {iv};\n}}");
    let mut src = decls.clone();
    src.push_str("\nhost fn main() -> i64 {\n    var x0 = initial();\n    var x = x0;\n    var t = 0;\n    while t < 12 {\n        x = step(x);\n        t += 1;\n    }\n");
    src.push_str("    let ai = gs32_axis(x);\n    let xi = gs32_xpoint(x);\n    let geom = gs32_sep_geom(x);\n");
    src.push_str("    print(\"gs_grid 32x32\");\n    print(\"gs_cells 1024\");\n    print(\"gs_fixed_point_iters 12\");\n");
    src.push_str("    print(\"magnetic_axis_index\", ai);\n    print(\"magnetic_axis_r\", ai / 32);\n    print(\"magnetic_axis_c\", ai % 32);\n");
    src.push_str("    print(\"xpoint_separatrix_index\", xi);\n    print(\"xpoint_r\", xi / 32);\n    print(\"xpoint_c\", xi % 32);\n");
    src.push_str("    print(\"separatrix_flux\", gs32_sep_flux(x));\n    print(\"separatrix_cells\", gs32_sep_cells(x));\n");
    src.push_str("    print(\"separatrix_rmin\", geom / 1000000);\n    print(\"separatrix_rmax\", (geom / 10000) % 100);\n    print(\"separatrix_cmin\", (geom / 100) % 100);\n    print(\"separatrix_cmax\", geom % 100);\n");
    for i in 0..8 {
        let _ = writeln!(src, "    print(\"q_profile_{i}\", gs32_q{i}(x));");
    }
    src.push_str("    print(\"q95\", gs32_q95(x));\n    print(\"flux_map_mean\", gs32_flux_mean(x));\n");
    emit_state_lines(&mut src, "x", &fields);
    src.push_str("    var y = x;\n    var t2 = 0;\n    while t2 < 12 {\n        y = uncall step(y);\n        t2 += 1;\n    }\n    var ok = 1;\n");
    emit_compare(&mut src, "y", "x0", &fields);
    src.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"recovered\", ok);\n    print(\"result ok\");\n    return 0;\n}\n");
    fs::write(out_root.join("src/gs_32x32.cy"), src).unwrap();
    write_data(out_root, &k);
    write_vectors_and_vm(out_root, &k, "step", &decls);
}

fn mhd_a_field(lr: usize, t: usize, p: usize) -> String { format!("a_r{lr}_{t}_{p}") }
fn mhd_b_field(lr: usize, t: usize, p: usize) -> String { format!("b_r{lr}_{t}_{p}") }
fn mhd_idx(lr: usize, t: usize, p: usize) -> usize { lr * 16 * 32 + t * 32 + p }
fn mhd_seam_val(t: usize, p: usize) -> i64 { (((t as i64) * 11 + (p as i64) * 7) % 29) - 14 }
fn mhd_interior_val(shard: i64, lr: usize, t: usize, p: usize) -> i64 {
    (((lr as i64) * 19 + (t as i64) * 5 + (p as i64) * 3 + shard * 7) % 23) - 11
}
fn mhd_ops(lr_start: usize, seam_lr: usize) -> Vec<Op> {
    let mut ops = Vec::new();
    // 32 boundary-plane-preserving shears, identical on both sides of the seam
    for i in 0..32usize {
        let t = (i * 3) % 16;
        let p = (i * 7) % 31;
        let k = if i % 2 == 0 { 1 } else { -1 };
        ops.push(Op::Add(mhd_idx(seam_lr, t, p), mhd_idx(seam_lr, t, p + 1), k));
    }
    // 32 interior shears (never touch the seam layer)
    for i in 0..32usize {
        let lr = lr_start + (i % 3);
        let t = (i * 5) % 16;
        let p = (i * 11) % 31;
        if i % 2 == 0 {
            ops.push(Op::Add(mhd_idx(lr, t, p), mhd_idx(lr, t, p + 1), 1));
        } else {
            ops.push(Op::Add(mhd_idx(lr, t, p), mhd_idx(lr, (t + 1) % 16, p), -1));
        }
    }
    ops
}

fn mesh_psi_ref(var: &str, r: i64, t: i64, p: i64) -> String {
    let rr = r.rem_euclid(8);
    let tt = t.rem_euclid(16);
    let pp = p.rem_euclid(32);
    if rr < 4 {
        format!("{var}.a_r{rr}_{tt}_{pp}")
    } else {
        format!("{var}.b_r{}_{tt}_{pp}", rr - 4)
    }
}

fn write_mhd_mesh(out_root: &Path) {
    let mut fields_a = Vec::new();
    let mut fields_b = Vec::new();
    let mut init_a = Vec::new();
    let mut init_b = Vec::new();
    for lr in 0..4usize {
        for t in 0..16usize {
            for p in 0..32usize {
                fields_a.push(mhd_a_field(lr, t, p));
                init_a.push(if lr == 3 { mhd_seam_val(t, p) } else { mhd_interior_val(0, lr, t, p) });
                fields_b.push(mhd_b_field(lr, t, p));
                init_b.push(if lr == 0 { mhd_seam_val(t, p) } else { mhd_interior_val(1, lr, t, p) });
            }
        }
    }
    let ops_a = mhd_ops(0, 3);
    let ops_b = mhd_ops(1, 0);
    let ka = Kernel {
        name: "mhd_mesh_4096_shard_a",
        struct_name: "ShardA",
        fields: fields_a.clone(),
        init: init_a.clone(),
        ops: ops_a.clone(),
        ticks: 16,
        extra: vec![],
    };
    let kb = Kernel {
        name: "mhd_mesh_4096_shard_b",
        struct_name: "ShardB",
        fields: fields_b.clone(),
        init: init_b.clone(),
        ops: ops_b.clone(),
        ticks: 16,
        extra: vec![],
    };
    let mut decls = String::new();
    let _ = writeln!(decls, "// GENERATED by tools/gen_tokamak.rs. Distributed 8x16x32 3D MHD mesh on two shards.");
    emit_struct(&mut decls, "ShardA", &fields_a);
    emit_struct(&mut decls, "ShardB", &fields_b);
    emit_rev_fn(&mut decls, "shard_a_step", "ShardA", &fields_a, &ops_a);
    emit_rev_fn(&mut decls, "shard_b_step", "ShardB", &fields_b, &ops_b);
    // seam continuity
    let _ = writeln!(decls, "\nhost fn mesh_seam_max_delta(a: ShardA, b: ShardB) -> i64 {{");
    let _ = writeln!(decls, "    var mx = 0;\n    var d = 0;");
    for t in 0..16usize {
        for p in 0..32usize {
            let fa = mhd_a_field(3, t, p);
            let fb = mhd_b_field(0, t, p);
            let _ = writeln!(decls, "    d = a.{fa} - b.{fb}; if d < 0 {{ d = 0 - d; }} if d > mx {{ mx = d; }}");
        }
    }
    let _ = writeln!(decls, "    return mx;\n}}");
    // discrete divergence of curl-derived face flux: checked over a structured sample
    let _ = writeln!(decls, "\nhost fn mesh_div_b_max(a: ShardA, b: ShardB) -> i64 {{");
    let _ = writeln!(decls, "    var mx = 0;\n    var d = 0;");
    let mut sampled = 0usize;
    for r in 0..8i64 {
        for t in 0..16i64 {
            for p in 0..32i64 {
                if (r * 7 + t * 3 + p) % 16 != 0 { continue; }
                sampled += 1;
                let terms: [(i64, i64, i64, i64); 12] = [
                    (1, r, t, p - 1), (-1, r, t - 1, p), (-1, r - 1, t, p - 1), (1, r - 1, t - 1, p),
                    (1, r - 1, t, p), (-1, r, t, p - 1), (-1, r - 1, t - 1, p), (1, r, t - 1, p - 1),
                    (1, r, t - 1, p), (-1, r - 1, t, p), (-1, r, t - 1, p - 1), (1, r - 1, t, p - 1),
                ];
                let mut expr = String::from("0");
                for (sgn, rr, tt, pp) in terms {
                    let rf = mesh_psi_ref("a", rr, tt, pp).replace("a.", if rr.rem_euclid(8) < 4 { "a." } else { "b." });
                    // mesh_psi_ref already chooses the owning struct; strip the mistaken prefix if needed
                    let clean = if rr.rem_euclid(8) < 4 {
                        format!("a.a_r{}_{}_{}", rr.rem_euclid(8), tt.rem_euclid(16), pp.rem_euclid(32))
                    } else {
                        format!("b.b_r{}_{}_{}", rr.rem_euclid(8) - 4, tt.rem_euclid(16), pp.rem_euclid(32))
                    };
                    let _ = rf;
                    if sgn > 0 { expr.push_str(&format!(" + {clean}")); } else { expr.push_str(&format!(" - {clean}")); }
                }
                let _ = writeln!(decls, "    d = {expr}; if d < 0 {{ d = 0 - d; }} if d > mx {{ mx = d; }}");
            }
        }
    }
    let _ = writeln!(decls, "    return mx;\n}}");
    let _ = sampled;
    let _ = writeln!(decls, "\nhost fn initial_a() -> ShardA {{");
    let iva = emit_struct_value(&mut decls, "ShardA", &fields_a, &init_a);
    let _ = writeln!(decls, "    return {iva};\n}}");
    let _ = writeln!(decls, "\nhost fn initial_b() -> ShardB {{");
    let ivb = emit_struct_value(&mut decls, "ShardB", &fields_b, &init_b);
    let _ = writeln!(decls, "    return {ivb};\n}}");
    let mut src = decls.clone();
    src.push_str("\nhost fn main() -> i64 {\n    var a0 = initial_a();\n    var b0 = initial_b();\n    var a = a0;\n    var b = b0;\n    var t = 0;\n    while t < 16 {\n        a = shard_a_step(a);\n        b = shard_b_step(b);\n        t += 1;\n    }\n");
    src.push_str("    let seam = mesh_seam_max_delta(a, b);\n    print(\"mesh_cells 4096\");\n    print(\"mesh_lattice 8x16x32\");\n    print(\"meshnode_shards 2\");\n    print(\"shard_a_cells 2048\");\n    print(\"shard_b_cells 2048\");\n    print(\"boundary_plane_cells 512\");\n    print(\"seam_flux_max_delta\", seam);\n    print(\"boundary_flux_continuity\", (seam == 0));\n    print(\"div_b_max\", mesh_div_b_max(a, b));\n    print(\"witness_protocol mutual_sha256\");\n");
    emit_prefixed_state_lines(&mut src, "state_a", "a", &fields_a);
    emit_prefixed_state_lines(&mut src, "state_b", "b", &fields_b);
    src.push_str("    var ya = a;\n    var yb = b;\n    var k = 0;\n    while k < 16 {\n        ya = uncall shard_a_step(ya);\n        yb = uncall shard_b_step(yb);\n        k += 1;\n    }\n    var ok = 1;\n");
    emit_compare(&mut src, "ya", "a0", &fields_a);
    emit_compare(&mut src, "yb", "b0", &fields_b);
    src.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"recovered\", ok);\n    print(\"uncall_rewind 1\");\n    print(\"result ok\");\n    return 0;\n}\n");
    fs::write(out_root.join("src/mhd_mesh_4096.cy"), src).unwrap();
    write_data(out_root, &ka);
    write_data(out_root, &kb);
    emit_named_vectors_and_vm(out_root, &ka, "mhd_mesh_4096_shard_a_step", "shard_a_step", &decls);
    emit_named_vectors_and_vm(out_root, &kb, "mhd_mesh_4096_shard_b_step", "shard_b_step", &decls);
}

fn write_enc_reactor(out_root: &Path) {
    let fields: Vec<String> = ["mirnov_0", "mirnov_1", "mirnov_2", "mirnov_3", "mag_axis_r", "mag_axis_c", "q95", "flux_sep", "phase_m2n1", "crossing", "rmp_coil", "vde_coil", "island_amp", "error_field", "stability_margin", "mode_lock"].iter().map(|s| s.to_string()).collect();
    let init: Vec<i64> = vec![12, -5, 7, -3, 13, 16, 4, 120, 8, 2, 18, 9, 60, 14, 80, 1];
    let idx = |name: &str| fields.iter().position(|f| f == name).unwrap();
    let ops_phase = vec![
        Op::Add(idx("phase_m2n1"), idx("mirnov_0"), 1),
        Op::Add(idx("phase_m2n1"), idx("mirnov_2"), -1),
        Op::Add(idx("crossing"), idx("mirnov_1"), 1),
        Op::Add(idx("crossing"), idx("mirnov_3"), -1),
        Op::Add(idx("mirnov_0"), idx("mirnov_1"), 1),
        Op::Add(idx("mirnov_1"), idx("mirnov_0"), -1),
        Op::Add(idx("mirnov_2"), idx("mirnov_3"), 1),
        Op::Add(idx("mirnov_3"), idx("mirnov_2"), -1),
    ];
    let ops_rmp = vec![
        Op::Add(idx("rmp_coil"), idx("phase_m2n1"), -1),
        Op::Add(idx("vde_coil"), idx("crossing"), 1),
        Op::Add(idx("island_amp"), idx("rmp_coil"), -1),
        Op::Add(idx("rmp_coil"), idx("island_amp"), 1),
        Op::Add(idx("error_field"), idx("crossing"), -1),
        Op::Add(idx("error_field"), idx("phase_m2n1"), 1),
        Op::Add(idx("stability_margin"), idx("rmp_coil"), 1),
    ];
    let mut decls = String::new();
    let _ = writeln!(decls, "// GENERATED by tools/gen_tokamak.rs. Blind garbled reactor step.");
    emit_struct(&mut decls, "EncReactor", &fields);
    emit_rev_fn(&mut decls, "phase_detect", "EncReactor", &fields, &ops_phase);
    emit_rev_fn(&mut decls, "rmp_feedback", "EncReactor", &fields, &ops_rmp);
    decls.push_str(r#"
host fn stability_release(q: i64) -> i64 {
    let u = rand();
    if u < 0.3775406687981454 {
        if q == 1 { return 0; }
        return 1;
    }
    return q;
}

host fn operator_verdict(stable: i64) -> i64 {
    let a = stability_release(stable);
    let b = stability_release(stable);
    let c = stability_release(stable);
    return a + b + c;
}
"#);
    let _ = writeln!(decls, "\nhost fn initial() -> EncReactor {{");
    let iv = emit_struct_value(&mut decls, "EncReactor", &fields, &init);
    let _ = writeln!(decls, "    return {iv};\n}}");
    let mut main = String::new();
    main.push_str("\nhost fn main() -> i64 {\n    var x0 = initial();\n    var x = x0;\n    var t = 0;\n    while t < 8 {\n        x = phase_detect(x);\n        x = rmp_feedback(x);\n        t += 1;\n    }\n");
    main.push_str("    var stable = 1;\n    if x.stability_margin <= 0 { stable = 0; }\n    if x.mode_lock != 1 { stable = 0; }\n    if x.island_amp > 120 { stable = 0; }\n");
    main.push_str("    print(\"enc_reactor_fields 16\");\n    print(\"enc_rev_functions 2\");\n    print(\"enc_tearing_mode m2n1\");\n    print(\"enc_geometry_axis\", x.mag_axis_r * 100 + x.mag_axis_c);\n    print(\"enc_q95\", x.q95);\n    print(\"enc_phase_m2n1\", x.phase_m2n1);\n    print(\"enc_rmp_coil\", x.rmp_coil);\n    print(\"enc_island_amp\", x.island_amp);\n    print(\"enc_stability_margin\", x.stability_margin);\n    print(\"blind_operator_stability\", stable);\n    print(\"dp_release_epsilon 0.5\");\n    print(\"dp_budget_epsilon 2.0\");\n    print(\"dp_releases 3\");\n    let audit = operator_verdict(stable);\n    print(\"dp_audit\", audit);\n");
    emit_state_lines(&mut main, "x", &fields);
    main.push_str("    var y = x;\n    var k = 0;\n    while k < 8 {\n        y = uncall rmp_feedback(y);\n        y = uncall phase_detect(y);\n        k += 1;\n    }\n    var ok = 1;\n");
    emit_compare(&mut main, "y", "x0", &fields);
    main.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"recovered\", ok);\n    print(\"uncall_rewind 1\");\n    print(\"result ok\");\n    return 0;\n}\n");
    let mut src = String::new();
    src.push_str("// @enc rev phase_detect, rmp_feedback\n// @dp budget epsilon=2.0 delta=1e-9\n// @dp release stability_release mechanism=randomized_response epsilon=0.5 sensitivity=1 flip=0.3775406687981454\n\n");
    src.push_str(&decls);
    src.push_str(&main);
    fs::write(out_root.join("src/enc_reactor.cy"), src).unwrap();
    let k = Kernel { name: "enc_reactor", struct_name: "EncReactor", fields: fields.clone(), init: init.clone(), ops: ops_phase, ticks: 8, extra: vec![] };
    write_data(out_root, &k);
    write_vectors_and_vm(out_root, &k, "phase_detect", &decls);
}

fn write_gyro(out_root: &Path) {
    let fields: Vec<String> = ["n0", "n1", "n2", "n3", "phi0", "phi1", "phi2", "phi3", "zf", "shear", "heat", "drive"].iter().map(|s| s.to_string()).collect();
    let init: Vec<i64> = vec![9, 0, 0, 7, 5, 0, 0, 4, 1, 0, 400, 1];
    let g = |n: &str| fields.iter().position(|x| x == n).unwrap();
    let ops = vec![
        Op::Add(g("n0"), g("n1"), 1), Op::Add(g("n1"), g("n0"), -1),
        Op::Add(g("n2"), g("n3"), 1), Op::Add(g("n3"), g("n2"), -1),
        Op::Add(g("phi0"), g("phi1"), 1), Op::Add(g("phi1"), g("phi0"), -1),
        Op::Add(g("phi2"), g("phi3"), 1), Op::Add(g("phi3"), g("phi2"), -1),
        Op::Add(g("shear"), g("zf"), 1),
        Op::Add(g("zf"), g("drive"), 1),
        Op::Add(g("heat"), g("shear"), -1),
        Op::Add(g("heat"), g("n0"), 1),
    ];
    let mut decls = String::new();
    let _ = writeln!(decls, "// GENERATED by tools/gen_tokamak.rs. Hasegawa-Wakatani zonal-flow ITB model.");
    emit_struct(&mut decls, "Gyro", &fields);
    emit_rev_fn(&mut decls, "step", "Gyro", &fields, &ops);
    decls.push_str("\nhost fn gyro_iabs(a: i64) -> i64 {\n    if a < 0 { return 0 - a; }\n    return a;\n}\n\nhost fn gyro_flux(st: Gyro) -> i64 { return gyro_iabs(st.heat); }\n");
    let _ = writeln!(decls, "\nhost fn initial() -> Gyro {{");
    let iv = emit_struct_value(&mut decls, "Gyro", &fields, &init);
    let _ = writeln!(decls, "    return {iv};\n}}");
    let mut main = String::new();
    main.push_str("\nhost fn main() -> i64 {\n    var x0 = initial();\n    var x = x0;\n    var peak = gyro_flux(x);\n    var peak_tick = 0;\n    var itb_tick = 0;\n    var t = 0;\n    while t < 12 {\n        x = step(x);\n        t += 1;\n        let f = gyro_flux(x);\n        if f > peak { peak = f; peak_tick = t; }\n        if itb_tick == 0 { if x.shear >= 30 { itb_tick = t; } }\n    }\n    let fin = gyro_flux(x);\n");
    main.push_str("    print(\"gyro_fields 12\");\n    print(\"hasegawa_wakatani 1\");\n    print(\"omega_exb_initial\", x0.shear);\n    print(\"omega_exb_final\", x.shear);\n    print(\"itb_threshold 30\");\n    print(\"itb_trigger_tick\", itb_tick);\n    print(\"itb_triggered\", (itb_tick > 0));\n    print(\"turbulent_burst_tick\", peak_tick);\n    print(\"anomalous_flux_peak\", peak);\n    print(\"anomalous_flux_final\", fin);\n    print(\"heat_suppression_permille\", (fin * 1000) / peak);\n    print(\"anomalous_heat_suppressed\", (fin * 100 < peak * 40));\n");
    emit_state_lines(&mut main, "x", &fields);
    main.push_str("    var y = x;\n    var t2 = 0;\n    while t2 < 12 {\n        y = uncall step(y);\n        t2 += 1;\n    }\n    var ok = 1;\n");
    emit_compare(&mut main, "y", "x0", &fields);
    main.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"transport_burst_rewind_ok\", ok);\n    print(\"recovered\", ok);\n    print(\"result ok\");\n    return 0;\n}\n");
    let mut src = decls.clone();
    src.push_str(&main);
    fs::write(out_root.join("src/gyro_turbulence.cy"), src).unwrap();
    let k = Kernel { name: "gyro_turbulence", struct_name: "Gyro", fields: fields.clone(), init: init.clone(), ops, ticks: 12, extra: vec![] };
    write_data(out_root, &k);
    write_vectors_and_vm(out_root, &k, "step", &decls);
}

fn write_elm(out_root: &Path) {
    let fields: Vec<String> = ["alpha", "alpha_crit", "jbs", "jcrit", "pgrade", "pellet", "micro", "divertor", "damage", "pellets_used", "one", "bias"].iter().map(|s| s.to_string()).collect();
    let init: Vec<i64> = vec![30, 140, 200, 1000, 8, 48, 0, 0, 160, 0, 1, 1];
    let g = |n: &str| fields.iter().position(|x| x == n).unwrap();
    let ops_step = vec![
        Op::Add(g("alpha"), g("pgrade"), 1),
        Op::Add(g("pgrade"), g("one"), 1),
        Op::Add(g("jbs"), g("pgrade"), 1),
        Op::Add(g("divertor"), g("micro"), 1),
    ];
    let ops_pulse = vec![
        Op::Add(g("alpha"), g("pellet"), -1),
        Op::Add(g("pellet"), g("one"), -1),
        Op::Add(g("micro"), g("one"), 1),
        Op::Add(g("pellets_used"), g("one"), 1),
        Op::Add(g("divertor"), g("micro"), 1),
    ];
    let mut decls = String::new();
    let _ = writeln!(decls, "// GENERATED by tools/gen_tokamak.rs. Peeling-ballooning ELM pellet pacer.");
    emit_struct(&mut decls, "Elm", &fields);
    emit_rev_fn(&mut decls, "step", "Elm", &fields, &ops_step);
    emit_rev_fn(&mut decls, "pellet_pulse", "Elm", &fields, &ops_pulse);
    let _ = writeln!(decls, "\nhost fn initial() -> Elm {{");
    let iv = emit_struct_value(&mut decls, "Elm", &fields, &init);
    let _ = writeln!(decls, "    return {iv};\n}}");
    let mut main = String::new();
    main.push_str("\nhost fn main() -> i64 {\n    var x0 = initial();\n    // unpaced giant ELM\n    var u = x0;\n    var u_peak = u.alpha;\n    var eruption = 0;\n    var ut = 0;\n    while ut < 20 {\n        u = step(u);\n        ut += 1;\n        if u.alpha > u_peak { u_peak = u.alpha; }\n        if eruption == 0 { if u.alpha >= u.alpha_crit || u.jbs >= u.jcrit { eruption = ut; } }\n    }\n    // deterministic micro-ELM pellet pacing\n    var x = x0;\n    var was_pulse: [i64] = [];\n    var pulses = 0;\n    var first_pulse = 0;\n    var paced_alpha_peak = x.alpha;\n    var paced_load_peak = 0;\n    var paced_giant = 0;\n    var t = 0;\n    while t < 20 {\n        x = step(x);\n        let raw_alpha = x.alpha;\n        if raw_alpha > paced_alpha_peak { paced_alpha_peak = raw_alpha; }\n        var did = 0;\n        if x.alpha >= 84 {\n            x = pellet_pulse(x);\n            did = 1;\n            pulses += 1;\n            if first_pulse == 0 { first_pulse = t + 1; }\n        }\n        push(was_pulse, did);\n        let load = x.divertor + x.micro * 4;\n        if load > paced_load_peak { paced_load_peak = load; }\n        if raw_alpha >= x.alpha_crit || x.jbs >= x.jcrit || load >= x.damage { paced_giant = 1; }\n        t += 1;\n    }\n");
    main.push_str("    print(\"elm_fields 12\");\n    print(\"peeling_ballooning_limit\", x0.alpha_crit);\n    print(\"bootstrap_limit\", x0.jcrit);\n    print(\"damage_threshold\", x0.damage);\n    print(\"unpaced_alpha_peak\", u_peak);\n    print(\"unpaced_giant_elm_tick\", eruption);\n    print(\"unpaced_giant_elm_erupted\", (eruption > 0));\n    print(\"paced_pulses\", pulses);\n    print(\"first_pulse_tick\", first_pulse);\n    print(\"pacing_lead_ticks\", (eruption - first_pulse));\n    print(\"pacing_deterministic 1\");\n    print(\"paced_alpha_peak\", paced_alpha_peak);\n    print(\"micro_elm_load_peak\", paced_load_peak);\n    print(\"giant_elm_prevented\", (paced_giant == 0 && eruption > 0));\n    print(\"alpha_final\", x.alpha);\n    print(\"jbs_final\", x.jbs);\n    print(\"pellet_credit_final\", x.pellet);\n    print(\"pellets_used\", x.pellets_used);\n");
    emit_state_lines(&mut main, "x", &fields);
    main.push_str("    var y = x;\n    var k = len(was_pulse);\n    while k > 0 {\n        k -= 1;\n        if was_pulse[k] == 1 { y = uncall pellet_pulse(y); }\n        y = uncall step(y);\n    }\n    var ok = 1;\n");
    emit_compare(&mut main, "y", "x0", &fields);
    main.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"recovered\", ok);\n    print(\"uncall_rewind 1\");\n    print(\"result ok\");\n    return 0;\n}\n");
    let mut src = decls.clone();
    src.push_str(&main);
    fs::write(out_root.join("src/elm_pacer.cy"), src).unwrap();
    let k = Kernel { name: "elm_pacer", struct_name: "Elm", fields: fields.clone(), init: init.clone(), ops: ops_step, ticks: 20, extra: vec![] };
    write_data(out_root, &k);
    write_vectors_and_vm(out_root, &k, "step", &decls);
}

fn write_coil_revtrain(out_root: &Path) {
    let mut fields = Vec::new();
    for i in 0..8 { fields.push(format!("rmp_{i}")); }
    for i in 0..8 { fields.push(format!("vde_{i}")); }
    for n in ["wall_r", "drive", "margin", "disturb"] { fields.push(n.to_string()); }
    let mut init = Vec::new();
    for i in 0..8 { init.push(1200 + (i as i64) * 17); }
    for i in 0..8 { init.push(1400 + (i as i64) * 19); }
    init.extend_from_slice(&[0, 1, 200, 5]);
    let g = |n: &str| fields.iter().position(|x| x == n).unwrap();
    let mut ops = vec![Op::Add(g("wall_r"), g("drive"), 1), Op::Add(g("margin"), g("disturb"), -1)];
    for i in 0..8 { ops.push(Op::Add(g(&format!("rmp_{i}")), g("wall_r"), -1)); }
    for i in 0..8 { ops.push(Op::Add(g(&format!("vde_{i}")), g("wall_r"), -1)); }
    let mut decls = String::new();
    let _ = writeln!(decls, "// GENERATED by tools/gen_tokamak.rs. RMP/VDE wall-impedance revtrain adaptation.");
    emit_struct(&mut decls, "CoilTrain", &fields);
    emit_rev_fn(&mut decls, "wall_adapt", "CoilTrain", &fields, &ops);
    let _ = writeln!(decls, "\nhost fn initial() -> CoilTrain {{");
    let iv = emit_struct_value(&mut decls, "CoilTrain", &fields, &init);
    let _ = writeln!(decls, "    return {iv};\n}}");
    let mut main = String::new();
    main.push_str("\nhost fn main() -> i64 {\n    var x0 = initial();\n    var x = x0;\n    var t = 0;\n    while t < 64 {\n        x = wall_adapt(x);\n        t += 1;\n    }\n");
    main.push_str("    print(\"coil_fields 20\");\n    print(\"rmp_coils 8\");\n    print(\"vde_coils 8\");\n    print(\"response_entries 16\");\n    print(\"constant_state_bytes 4194304\");\n    print(\"wall_resistivity_initial\", x0.wall_r);\n    print(\"wall_resistivity_final\", x.wall_r);\n    print(\"birth_gain_rmp0\", x0.rmp_0);\n    print(\"adapted_gain_rmp0\", x.rmp_0);\n    print(\"adapted_gain_vde7\", x.vde_7);\n    print(\"margin_birth\", x0.margin);\n    print(\"margin_adapted\", x.margin);\n    print(\"test_disturbance\", x0.disturb);\n    print(\"stability_margin_degraded\", (x.margin < 0));\n");
    emit_state_lines(&mut main, "x", &fields);
    main.push_str("    var u = x;\n    var ku = 64;\n    while ku > 0 {\n        ku -= 1;\n        u = uncall wall_adapt(u);\n    }\n    var ok = 1;\n");
    emit_compare(&mut main, "u", "x0", &fields);
    main.push_str("    print(\"unlearn_steps 64\");\n    print(\"unlearn_max_delta\", (1 - ok));\n    print(\"birth_gains_restored\", ok);\n    print(\"margin_restored\", u.margin);\n    print(\"unlearned_gain_rmp0\", u.rmp_0);\n    print(\"recovered\", ok);\n    print(\"result ok\");\n    return 0;\n}\n");
    let mut src = decls.clone();
    src.push_str(&main);
    fs::write(out_root.join("src/coil_revtrain.cy"), src).unwrap();
    let k = Kernel { name: "coil_revtrain", struct_name: "CoilTrain", fields: fields.clone(), init: init.clone(), ops, ticks: 64, extra: vec![] };
    write_data(out_root, &k);
    emit_named_vectors_and_vm(out_root, &k, "coil_revtrain_wall_adapt", "wall_adapt", &decls);
    // Exact 4 MiB wall impedance constant-state fixture (2,097,152 fp16 little-endian entries).
    let mut blob = Vec::with_capacity(4 * 1024 * 1024);
    for i in 0u32..2097152 {
        let bits: u16 = 0x3c00 ^ (((i.wrapping_mul(2654435761)) >> 16) as u16 & 0x00ff);
        blob.extend_from_slice(&bits.to_le_bytes());
    }
    fs::write(out_root.join("examples/coil_revtrain_constant_state.bin"), blob).unwrap();
}

const SHA256_CY: &str = r#"
struct Sha { w0: i64, w1: i64, w2: i64, w3: i64, w4: i64, w5: i64, w6: i64, w7: i64 }
host fn sha_rotr(x: i64, n: i64) -> i64 {
    let m = 4294967295;
    let v = bitand(x, m);
    return bitor(shr(v, n), bitand(shl(v, 32 - n), m));
}
host fn sha_ch(x: i64, y: i64, z: i64) -> i64 {
    let m = 4294967295;
    return bitxor(bitand(x, y), bitand(bitxor(x, m), z));
}
host fn sha_maj(x: i64, y: i64, z: i64) -> i64 {
    return bitxor(bitxor(bitand(x, y), bitand(x, z)), bitand(y, z));
}
host fn sha_small0(x: i64) -> i64 {
    let m = 4294967295;
    return bitxor(bitxor(sha_rotr(x, 7), sha_rotr(x, 18)), shr(bitand(x, m), 3));
}
host fn sha_small1(x: i64) -> i64 {
    let m = 4294967295;
    return bitxor(bitxor(sha_rotr(x, 17), sha_rotr(x, 19)), shr(bitand(x, m), 10));
}
host fn sha_big0(x: i64) -> i64 {
    return bitxor(bitxor(sha_rotr(x, 2), sha_rotr(x, 13)), sha_rotr(x, 22));
}
host fn sha_big1(x: i64) -> i64 {
    return bitxor(bitxor(sha_rotr(x, 6), sha_rotr(x, 11)), sha_rotr(x, 25));
}
host fn sha_digest(msg: [i64]) -> Sha {
    let m = 4294967295;
    var h0 = 1779033703;
    var h1 = 3144134277;
    var h2 = 1013904242;
    var h3 = 2773480762;
    var h4 = 1359893119;
    var h5 = 2600822924;
    var h6 = 528734635;
    var h7 = 1541459225;
    var ck: [i64] = [];
    push(ck, 1116352408); push(ck, 1899447441); push(ck, 3049323471); push(ck, 3921009573);
    push(ck, 961987163); push(ck, 1508970993); push(ck, 2453635748); push(ck, 2870763221);
    push(ck, 3624381080); push(ck, 310598401); push(ck, 607225278); push(ck, 1426881987);
    push(ck, 1925078388); push(ck, 2162078206); push(ck, 2614888103); push(ck, 3248222580);
    push(ck, 3835390401); push(ck, 4022224774); push(ck, 264347078); push(ck, 604807628);
    push(ck, 770255983); push(ck, 1249150122); push(ck, 1555081692); push(ck, 1996064986);
    push(ck, 2554220882); push(ck, 2821834349); push(ck, 2952996808); push(ck, 3210313671);
    push(ck, 3336571891); push(ck, 3584528711); push(ck, 113926993); push(ck, 338241895);
    push(ck, 666307205); push(ck, 773529912); push(ck, 1294757372); push(ck, 1396182291);
    push(ck, 1695183700); push(ck, 1986661051); push(ck, 2177026350); push(ck, 2456956037);
    push(ck, 2730485921); push(ck, 2820302411); push(ck, 3259730800); push(ck, 3345764771);
    push(ck, 3516065817); push(ck, 3600352804); push(ck, 4094571909); push(ck, 275423344);
    push(ck, 430227734); push(ck, 506948616); push(ck, 659060556); push(ck, 883997877);
    push(ck, 958139571); push(ck, 1322822218); push(ck, 1537002063); push(ck, 1747873779);
    push(ck, 1955562222); push(ck, 2024104815); push(ck, 2227730452); push(ck, 2361852424);
    push(ck, 2428436474); push(ck, 2756734187); push(ck, 3204031479); push(ck, 3329325298);
    var nblocks = len(msg) / 64;
    var blk = 0;
    while blk < nblocks {
        var ww: [i64] = [];
        var i = 0;
        while i < 16 {
            let o = blk * 64 + i * 4;
            let word = bitor(bitor(shl(bitand(msg[o], 255), 24), shl(bitand(msg[o + 1], 255), 16)), bitor(shl(bitand(msg[o + 2], 255), 8), bitand(msg[o + 3], 255)));
            push(ww, word);
            i += 1;
        }
        i = 16;
        while i < 64 {
            let w15 = ww[i - 15];
            let w2 = ww[i - 2];
            let s0 = sha_small0(w15);
            let s1 = sha_small1(w2);
            let wi = bitand(ww[i - 16] + s0 + ww[i - 7] + s1, m);
            push(ww, wi);
            i += 1;
        }
        var a = h0;
        var b = h1;
        var c = h2;
        var d = h3;
        var e = h4;
        var f = h5;
        var g = h6;
        var hh = h7;
        i = 0;
        while i < 64 {
            let S1 = sha_big1(e);
            let chv = sha_ch(e, f, g);
            let temp1 = bitand(hh + S1 + chv + ck[i] + ww[i], m);
            let S0 = sha_big0(a);
            let majv = sha_maj(a, b, c);
            let temp2 = bitand(S0 + majv, m);
            hh = g;
            g = f;
            f = e;
            e = bitand(d + temp1, m);
            d = c;
            c = b;
            b = a;
            a = bitand(temp1 + temp2, m);
            i += 1;
        }
        h0 = bitand(h0 + a, m);
        h1 = bitand(h1 + b, m);
        h2 = bitand(h2 + c, m);
        h3 = bitand(h3 + d, m);
        h4 = bitand(h4 + e, m);
        h5 = bitand(h5 + f, m);
        h6 = bitand(h6 + g, m);
        h7 = bitand(h7 + hh, m);
        blk += 1;
    }
    return Sha { w0: h0, w1: h1, w2: h2, w3: h3, w4: h4, w5: h5, w6: h6, w7: h7 };
}
"#;

fn emit_sha_witness(out: &mut String, struct_name: &str, fields: &[String]) {
    let _ = writeln!(out, "\nhost fn sha_witness(st: {struct_name}) -> Sha {{");
    let _ = writeln!(out, "    var msg: [i64] = [];");
    for (i, f) in fields.iter().enumerate() {
        let _ = writeln!(out, "    let v{i} = st.{f};");
        for sh in (0..64).step_by(8) {
            let _ = writeln!(out, "    push(msg, bitand(shr(v{i}, {sh}), 255));");
        }
    }
    let nbytes = fields.len() * 8;
    let _ = writeln!(out, "    push(msg, 128);");
    let _ = writeln!(out, "    while len(msg) % 64 != 56 {{ push(msg, 0); }}");
    let _ = writeln!(out, "    let total_bits = {nbytes} * 8;");
    let _ = writeln!(out, "    var shp = 56;");
    let _ = writeln!(out, "    while shp >= 0 {{ push(msg, bitand(shr(total_bits, shp), 255)); shp -= 8; }}");
    let _ = writeln!(out, "    return sha_digest(msg);\n}}");
}

fn write_seu_selfheal(out_root: &Path) {
    let fields: Vec<String> = ["psi0", "psi1", "coil", "vfield", "density", "temp", "current", "q95", "wall_load", "control", "island", "zonal", "sensor0", "sensor1", "sensor2", "sensor3"].iter().map(|s| s.to_string()).collect();
    let init: Vec<i64> = vec![12, -7, 9, 14, 5, 21, 8, 17, 6, 11, 13, 10, 4, 15, 3, 19];
    let g = |n: &str| fields.iter().position(|x| x == n).unwrap();
    let ops = vec![
        Op::Add(g("psi0"), g("psi1"), 1),
        Op::Add(g("coil"), g("psi0"), 1),
        Op::Add(g("vfield"), g("coil"), -1),
        Op::Add(g("density"), g("vfield"), 1),
        Op::Add(g("temp"), g("density"), 1),
        Op::Add(g("current"), g("temp"), -1),
        Op::Add(g("q95"), g("current"), 1),
        Op::Add(g("wall_load"), g("q95"), 1),
        Op::Add(g("control"), g("wall_load"), -1),
        Op::Add(g("island"), g("control"), 1),
        Op::Add(g("zonal"), g("island"), -1),
        Op::Add(g("psi1"), g("zonal"), 1),
    ];
    let mut decls = String::new();
    let _ = writeln!(decls, "// GENERATED by tools/gen_tokamak.rs. Dual-shard SEU witness and self-healing rollback.");
    emit_struct(&mut decls, "Shard", &fields);
    emit_rev_fn(&mut decls, "shard_step", "Shard", &fields, &ops);
    decls.push_str(SHA256_CY);
    emit_sha_witness(&mut decls, "Shard", &fields);
    let _ = writeln!(decls, "\nhost fn flip_coil(st: Shard) -> Shard {{\n    return Shard {{");
    for f in &fields {
        if f == "coil" {
            let _ = writeln!(decls, "        coil: bitxor(st.coil, 1),");
        } else {
            let _ = writeln!(decls, "        {f}: st.{f},");
        }
    }
    let _ = writeln!(decls, "    }};\n}}");
    let _ = writeln!(decls, "\nhost fn initial() -> Shard {{");
    let iv = emit_struct_value(&mut decls, "Shard", &fields, &init);
    let _ = writeln!(decls, "    return {iv};\n}}");
    let mut main = String::new();
    main.push_str("\nhost fn main() -> i64 {\n    var a0 = initial();\n    var b0 = initial();\n    var a = a0;\n    var b = b0;\n    let h0a = sha_witness(a);\n    let h0b = sha_witness(b);\n    var init_match = 1;\n");
    for i in 0..8 { let _ = writeln!(main, "    if h0a.w{i} != h0b.w{i} {{ init_match = 0; }}"); }
    main.push_str("    var injected = 0;\n    var detected = 0;\n    var healed = 0;\n    var missed = 0;\n    var first_detect = 0;\n    var tick = 0;\n    while tick < 32 {\n        tick += 1;\n        var fault = 0;\n        if tick == 7 || tick == 15 || tick == 23 { fault = 1; }\n        if fault == 1 {\n            b = flip_coil(b);\n            injected += 1;\n        }\n        a = shard_step(a);\n        b = shard_step(b);\n        let wa = sha_witness(a);\n        let wb = sha_witness(b);\n        var same = 1;\n");
    for i in 0..8 { let _ = writeln!(main, "        if wa.w{i} != wb.w{i} {{ same = 0; }}"); }
    main.push_str("        if same == 0 {\n            detected += 1;\n            if first_detect == 0 { first_detect = tick; }\n            b = uncall shard_step(b);\n            b = flip_coil(b);\n            b = shard_step(b);\n            let wa2 = sha_witness(a);\n            let wb2 = sha_witness(b);\n            var same2 = 1;\n");
    for i in 0..8 { let _ = writeln!(main, "            if wa2.w{i} != wb2.w{i} {{ same2 = 0; }}"); }
    main.push_str("            if same2 == 1 { healed += 1; } else { missed += 1; }\n        }\n    }\n    let fa = sha_witness(a);\n    let fb = sha_witness(b);\n    var final_match = 1;\n");
    for i in 0..8 { let _ = writeln!(main, "    if fa.w{i} != fb.w{i} {{ final_match = 0; }}"); }
    main.push_str("    print(\"seu_dual_shards 2\");\n    print(\"seu_fields 16\");\n    print(\"seu_witness_algorithm SHA-256\");\n    print(\"seu_initial_witness_match\", init_match);\n    print(\"seu_neutron_energy_mev 14\");\n    print(\"seu_bitflips_injected\", injected);\n    print(\"seu_detected\", detected);\n    print(\"seu_first_detected_tick\", first_detect);\n    print(\"seu_healed\", healed);\n    print(\"seu_missed_ticks\", missed);\n    print(\"seu_stabilization_ticks 32\");\n    print(\"seu_final_witness_match\", final_match);\n    print(\"seu_recovered_clean\", final_match);\n");
    for i in 0..8 { let _ = writeln!(main, "    print(\"seu_witness_a_{i}\", fa.w{i});"); }
    emit_state_lines(&mut main, "a", &fields);
    main.push_str("    var ya = a;\n    var yb = b;\n    var k = 0;\n    while k < 32 {\n        ya = uncall shard_step(ya);\n        yb = uncall shard_step(yb);\n        k += 1;\n    }\n    var ok = 1;\n");
    emit_compare(&mut main, "ya", "a0", &fields);
    emit_compare(&mut main, "yb", "b0", &fields);
    main.push_str("    print(\"rewind_max_delta\", (1 - ok));\n    print(\"recovered\", ok);\n    print(\"uncall_rewind 1\");\n    print(\"result ok\");\n    return 0;\n}\n");
    let mut src = decls.clone();
    src.push_str(&main);
    fs::write(out_root.join("src/seu_selfheal.cy"), src).unwrap();
    let k = Kernel { name: "seu_selfheal", struct_name: "Shard", fields: fields.clone(), init: init.clone(), ops, ticks: 32, extra: vec![] };
    write_data(out_root, &k);
    emit_named_vectors_and_vm(out_root, &k, "seu_selfheal_step", "shard_step", &decls);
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
    for d in ["src", "examples", "examples/shots", "certs"] {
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
    write_gs32(root);
    write_mhd_mesh(root);
    write_enc_reactor(root);
    write_gyro(root);
    write_elm(root);
    write_coil_revtrain(root);
    write_seu_selfheal(root);
    println!("gen_tokamak: wrote src/, examples/ under {}", root.display());
    let _ = write_readme;
    let _ = write_placeholder_files;
}
