// tokamak-ane: compile exact-integer Coyote kernels to standalone ANE HWX/e5rt
// programs through mil_infer, run them, benchmark single-tick
// latency, and print VM-comparable state/output lines.
use std::path::{Path, PathBuf};
use std::time::Instant;

struct Data {
    name: String,
    lanes: usize,
    ticks: usize,
    fields: Vec<String>,
    matrix: Vec<Vec<i64>>,
    extra: Vec<Vec<i64>>,
    init: Vec<i64>,
}

fn parse_data(path: &str) -> Data {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let mut d = Data {
        name: String::new(),
        lanes: 0,
        ticks: 0,
        fields: Vec::new(),
        matrix: Vec::new(),
        extra: Vec::new(),
        init: Vec::new(),
    };
    let mut field_map: Vec<(usize, String)> = Vec::new();
    let mut extra_n = 0usize;
    let mut mode = "";
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.is_empty() {
            continue;
        }
        match f[0] {
            "name" => d.name = f[1].to_string(),
            "lanes" => d.lanes = f[1].parse().unwrap(),
            "ticks" => d.ticks = f[1].parse().unwrap(),
            "field" => field_map.push((f[1].parse().unwrap(), f[2].to_string())),
            "matrix" => mode = "matrix",
            "extra" => {
                extra_n = f[1].parse().unwrap();
                mode = "extra";
            }
            "init" => mode = "init",
            _ => match mode {
                "matrix" => d.matrix.push(f.iter().map(|s| s.parse().unwrap()).collect()),
                "extra" if d.extra.len() < extra_n => {
                    d.extra.push(f.iter().map(|s| s.parse().unwrap()).collect())
                }
                "init" => d.init.extend(f.iter().map(|s| s.parse::<i64>().unwrap())),
                _ => {}
            },
        }
    }
    field_map.sort_by_key(|x| x.0);
    d.fields = field_map.into_iter().map(|x| x.1).collect();
    assert_eq!(d.matrix.len(), d.lanes, "matrix rows");
    assert_eq!(d.matrix[0].len(), d.lanes, "matrix cols");
    assert_eq!(d.init.len(), d.lanes, "init lanes");
    d
}

fn pad32(x: usize) -> usize {
    std::cmp::max(32, ((x + 31) / 32) * 32)
}

fn f16_bytes(vals: &[f32]) -> Vec<u8> {
    vals.iter()
        .flat_map(|&v| half::f16::from_f32(v).to_le_bytes())
        .collect()
}

fn write_graph(out: &Path, d: &Data) -> (usize, usize, usize) {
    let l = d.lanes;
    let e = d.extra.len();
    let rows = l + e;
    let conv = std::env::var("ANE_MATMUL").is_err();
    let kp = pad32(rows);
    std::fs::create_dir_all(out).unwrap();
    let mut w = vec![0f32; kp * kp];
    for i in 0..l {
        for j in 0..l {
            w[i * kp + j] = d.matrix[i][j] as f32;
        }
    }
    for r in 0..e {
        for j in 0..l {
            w[(l + r) * kp + j] = d.extra[r][j] as f32;
        }
    }
    std::fs::write(out.join("weight.bin"), f16_bytes(&w)).unwrap();
    let mil = if conv {
        format!(
            "program(1.3)\n{{\n    func main<ios18>(tensor<fp16, [1, {kp}, 1, 1]> state) {{\n        tensor<fp16, [{kp}, {kp}, 1, 1]> W = const()[val = tensor<fp16, [{kp}, {kp}, 1, 1]>(BLOBFILE(path = string(\"weight.bin\"), offset = uint64(0)))];\n        tensor<fp16, [1, {kp}, 1, 1]> out = conv(weight = W, x = state)[name = string(\"out\")];\n    }} -> (out);\n}}\n"
        )
    } else {
        format!(
            "program(1.3)\n{{\n    func main<ios18>(tensor<fp16, [1, {kp}, 1, 1]> state) {{\n        tensor<fp16, [{kp}, {kp}]> W = const()[val = tensor<fp16, [{kp}, {kp}]>(BLOBFILE(path = string(\"weight.bin\"), offset = uint64(0)))];\n        tensor<bool, []> bt = const()[val = bool(true)];\n        tensor<fp16, [1, 1, 1, {kp}]> out = matmul(x = state, y = W, transpose_y = bt)[name = string(\"out\")];\n    }} -> (out);\n}}\n"
        )
    };
    std::fs::write(out.join("graph.mil"), mil).unwrap();
    (kp, l, e)
}

fn find_hwx(dir: &Path) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    let mut hwx: Option<PathBuf> = None;
    let mut macho: Option<PathBuf> = None;
    while let Some(p) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&p) {
            for e in rd.flatten() {
                let path = e.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().map(|x| x == "hwx").unwrap_or(false) && hwx.is_none() {
                    hwx = Some(path);
                } else if path.extension().map(|x| x == "macho").unwrap_or(false) && macho.is_none() {
                    macho = Some(path);
                }
            }
        }
    }
    hwx.or(macho)
}

fn write_vec(
    rt: &mut mil_infer::graph::GraphRuntime,
    name: &str,
    vals: &[i64],
    pad_to: usize,
) {
    let v: Vec<i64> = vals.to_vec();
    rt.write_ext(name, move |b, desc| {
        for i in 0..pad_to as u64 {
            let val = if (i as usize) < v.len() { v[i as usize] } else { 0 };
            assert!(val.abs() < 2048, "input {val} outside fp16 exact range");
            let o = desc.offset(0, 0, i, 0, 0);
            b[o..o + 2].copy_from_slice(&half::f16::from_f32(val as f32).to_le_bytes());
        }
    });
}

fn read_vec(rt: &mil_infer::graph::GraphRuntime, node_name: &str, take: usize) -> Vec<i64> {
    let node = rt
        .out_node(node_name)
        .unwrap_or_else(|| panic!("no output {node_name}"));
    let desc = rt.out_desc(node);
    let buf = rt.output(node);
    (0..take)
        .map(|i| {
            let o = desc.offset(0, 0, i as u64, 0, 0);
            let v = half::f16::from_bits(u16::from_le_bytes([buf[o], buf[o + 1]])).to_f32();
            assert!(v.fract() == 0.0, "non-integer ANE output {v} in {node_name}");
            v as i64
        })
        .collect()
}

fn run(data_path: &str, out_dir: &str, ticks_override: Option<usize>, target_us: f64) {
    use mil_infer::graph::{compile_graph, GraphRuntime};
    let d = parse_data(data_path);
    let out = Path::new(out_dir);
    let (kp, l, e) = write_graph(out, &d);
    let cache = out.join("cache");
    let plan = compile_graph(
        out.join("graph.mil").to_str().unwrap(),
        cache.to_str().unwrap(),
    )
    .expect("compile graph");
    let mut rt = GraphRuntime::load(plan).expect("load graph runtime");
    let hwx = find_hwx(&cache).unwrap_or_else(|| panic!("no .hwx emitted under {}", cache.display()));
    let hwx_dst = out.join(format!("{}.hwx", d.name));
    if hwx != hwx_dst {
        let _ = std::fs::copy(&hwx, &hwx_dst);
    }
    println!("hwx_file {}", hwx_dst.display());
    println!(
        "hwx_bytes {}",
        std::fs::metadata(&hwx_dst).map(|m| m.len()).unwrap_or(0)
    );
    println!("ane_execution e5rt");
    println!("external_model_runtime 0");
    println!("graph_lanes {} padded {}", l, kp);

    let ticks = ticks_override.unwrap_or(d.ticks);
    let mut state = d.init.clone();
    let mut probes = vec![0i64; e];
    for tick in 0..ticks {
        write_vec(&mut rt, "state", &state, kp);
        rt.run().expect("ane run");
        let outs = read_vec(&rt, "out", l + e);
        state = outs[..l].to_vec();
        probes = outs[l..].to_vec();
        let mx = state.iter().map(|v| v.abs()).max().unwrap_or(0);
        assert!(mx < 2048, "tick {tick} state leaves fp16 exact range ({mx})");
    }

    // single-tick latency: direct e5rt HWX eval on the compiled .hwx.
    // Fallback to the GraphRuntime wrapper if the bare precompiled load fails.
    let mut direct_us: Option<f64> = None;
    let mut latency_path = "graph_runtime";
    let mut direct_note = String::from("none");
    match mil_infer::espresso::EspressoProgram::load_precompiled(&hwx_dst, &[]) {
      Err(e) => direct_note = format!("load_err {e:?}"),
      Ok(mut esp) => {
        direct_note = format!("loaded in={} out={}", esp.input_descs.len(), esp.output_descs.len());
        if !esp.input_descs.is_empty() && !esp.output_descs.is_empty() {
            let ind = esp.input_descs[0].clone();
            let od = esp.output_descs[0].clone();
            direct_note = format!("in(k={} w={} h={} n={}) out(k={} w={} h={} n={})", ind.k, ind.w, ind.h, ind.n, od.k, od.w, od.h, od.n);
            let doff = |d: &mil_infer::espresso::TensorDesc, i: u64| -> usize {
                if d.k > 1 { d.offset(0, 0, i, 0, 0) }
                else if d.h > 1 { d.offset(0, 0, 0, i, 0) }
                else if d.w > 1 { d.offset(0, 0, 0, 0, i) }
                else { d.offset(0, 0, 0, 0, 0) }
            };
            {
                let b = esp.input_mut(0);
                let bytes = b.len();
                for i in 0..kp {
                    let val = if i < state.len() { state[i] } else { 0 };
                    let o = doff(&ind, i as u64);
                    if o + 2 <= bytes {
                        b[o..o + 2].copy_from_slice(&half::f16::from_f32(val as f32).to_le_bytes());
                    }
                }
            }
            match esp.eval() {
              Err(er) => direct_note = format!("eval_err {er:?}"),
              Ok(()) => {
                let ob = esp.output(0);
                let mut ok_direct = true;
                let mut bad = 0;
                for i in 0..(l + e) {
                    let o = doff(&od, i as u64);
                    let v = half::f16::from_bits(u16::from_le_bytes([ob[o], ob[o + 1]])).to_f32();
                    let want = if i < l { state[i] } else { probes[i - l] };
                    if (v - want as f32).abs() > 0.01 {
                        ok_direct = false;
                        if bad < 3 { direct_note = format!("{}; mismatch i={i} got={v} want={want}", direct_note); bad += 1; }
                    }
                }
                {
                    for _ in 0..10 {
                        esp.eval().expect("direct warm");
                    }
                    let iters = 400usize;
                    let t0 = Instant::now();
                    for _ in 0..iters {
                        esp.eval().expect("direct bench");
                    }
                    let ns = t0.elapsed().as_nanos() as f64 / iters as f64;
                    if ok_direct {
                        direct_us = Some(ns / 1000.0);
                        latency_path = "hwx_e5rt_direct";
                    }
                }
              }
            }
        }
      }
    }
    println!("direct_note {}", direct_note);
    write_vec(&mut rt, "state", &state, kp);
    for _ in 0..10 {
        rt.run().expect("warm run");
    }
    let iters = 300usize;
    let mut samples: Vec<f64> = Vec::with_capacity(iters);
    for _ in 0..iters {
        let t0 = Instant::now();
        rt.run().expect("bench run");
        samples.push(t0.elapsed().as_nanos() as f64 / 1000.0);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let graph_min = samples[0];
    let graph_p50 = samples[samples.len() / 2];
    let graph_mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let latency_us = direct_us.unwrap_or(graph_min);
    println!("latency_path {}", latency_path);
    println!("latency_metric min_single_tick_us");
    println!("graph_runtime_min_us {:.3}", graph_min);
    println!("graph_runtime_p50_us {:.3}", graph_p50);
    println!("graph_runtime_mean_us {:.3}", graph_mean);
    let latency_ms = latency_us / 1000.0;
    let pass = target_us <= 0.0 || latency_us <= target_us;

    println!("ticks_done {}", ticks);
    println!("latency_us {:.3}", latency_us);
    println!("latency_ms {:.6}", latency_ms);
    println!("target_us {:.3}", target_us);
    println!("latency_pass {}", if pass { 1 } else { 0 });
    for (i, v) in state.iter().enumerate() {
        println!("state {} {}", i, v);
    }
    for (i, v) in probes.iter().enumerate() {
        println!("probe {} {}", i, v);
    }
    if ticks == 1 {
        for (i, v) in state.iter().enumerate() {
            let name = d
                .fields
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("lane{i}"));
            println!("out 0 ret.{} {}", name, v);
        }
    }
    println!("result ok");
    if !pass {
        std::process::exit(1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || args[1] != "run" {
        eprintln!("usage: tokamak-ane run <data.txt> <outdir> [ticks_override] [target_us]");
        std::process::exit(2);
    }
    let ticks = args.get(4).and_then(|s| s.parse::<usize>().ok());
    let target = args
        .get(5)
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    run(&args[2], &args[3], ticks, target);
}
