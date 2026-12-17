// anastasis-verilog-tools — synthesizable Verilog export, gate netlist
// simulator and energy certificate merger for coyote-apple rev_emit JSON.
//
//   emit <netlist.json> <out.v> [fn]
//   sim  <netlist.json> <fn> <vectors.txt>
//   cert <netlist.json> <adiabatic.json> <out.json> [fn]

use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone)]
struct Port {
    name: String,
    bits: usize,
    wire: usize,
}

#[derive(Clone)]
enum Gate {
    Not(usize),
    Cnot(usize, usize),
    Toffoli(usize, usize, usize),
}

#[derive(Clone)]
struct Func {
    name: String,
    bits: usize,
    wires: usize,
    inputs: Vec<Port>,
    outputs: Vec<Port>,
    state: Vec<Port>,
    gates_ir: Vec<Gate>,
    erasure: Value,
}

fn parse_ports(v: &Value) -> Vec<Port> {
    v.as_array()
        .unwrap_or(&vec![])
        .iter()
        .map(|p| Port {
            name: p["name"].as_str().unwrap_or("").to_string(),
            bits: p["bits"].as_u64().unwrap_or(64) as usize,
            wire: p["wire"].as_u64().unwrap_or(0) as usize,
        })
        .collect()
}

fn parse_netlist(path: &str) -> (Value, Vec<Func>) {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {}", path, e));
    let j: Value = serde_json::from_str(&text).expect("parse netlist JSON");
    let mut funcs = Vec::new();
    for f in j["functions"].as_array().cloned().unwrap_or_default() {
        let mut gates_ir = Vec::new();
        for g in f["gates_ir"].as_array().cloned().unwrap_or_default() {
            let arr = g.as_array().unwrap();
            let tag = arr[0].as_str().unwrap();
            match tag {
                "n" => gates_ir.push(Gate::Not(arr[1].as_u64().unwrap() as usize)),
                "c" => gates_ir.push(Gate::Cnot(
                    arr[1].as_u64().unwrap() as usize,
                    arr[2].as_u64().unwrap() as usize,
                )),
                "t" => gates_ir.push(Gate::Toffoli(
                    arr[1].as_u64().unwrap() as usize,
                    arr[2].as_u64().unwrap() as usize,
                    arr[3].as_u64().unwrap() as usize,
                )),
                other => panic!("unsupported gate tag {other}"),
            }
        }
        funcs.push(Func {
            name: f["name"].as_str().unwrap_or("kernel").to_string(),
            bits: f["bits"].as_u64().unwrap_or(64) as usize,
            wires: f["wires"].as_u64().unwrap_or(0) as usize,
            inputs: parse_ports(&f["inputs"]),
            outputs: parse_ports(&f["outputs"]),
            state: parse_ports(&f["state"]),
            gates_ir,
            erasure: f["erasure"].clone(),
        });
    }
    (j, funcs)
}

fn pick_func<'a>(funcs: &'a [Func], name: Option<&str>) -> &'a Func {
    match name {
        Some(n) => funcs
            .iter()
            .find(|f| f.name == n)
            .unwrap_or_else(|| panic!("function {n} not found")),
        None => {
            if funcs.len() == 1 {
                &funcs[0]
            } else {
                panic!("netlist has {} functions; specify function name", funcs.len())
            }
        }
    }
}

fn nbits(f: &Func) -> usize {
    let mut n = f.wires;
    for p in f.inputs.iter().chain(&f.outputs).chain(&f.state) {
        n = n.max(p.wire + p.bits);
    }
    for g in &f.gates_ir {
        match g {
            Gate::Not(t) => n = n.max(t + 1),
            Gate::Cnot(c, t) => n = n.max(c + 1).max(t + 1),
            Gate::Toffoli(a, b, t) => n = n.max(a + 1).max(b + 1).max(t + 1),
        }
    }
    n.max(1)
}

fn sanitize(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else {
            out.push('_');
        }
        if i == 0 && c.is_ascii_digit() {
            out.insert(0, '_');
        }
    }
    out
}

fn emit(netlist: &str, out_v: &str, fn_name: Option<&str>) {
    let (_j, funcs) = parse_netlist(netlist);
    let f = pick_func(&funcs, fn_name);
    let n = nbits(f);
    let mut cur: Vec<String> = vec!["1'b0".to_string(); n];
    let mut input_decls = Vec::new();
    let mut output_decls = Vec::new();
    for p in &f.inputs {
        let sn = sanitize(&p.name);
        if p.bits == 1 {
            input_decls.push(format!("input {}", sn));
            cur[p.wire] = sn;
        } else {
            input_decls.push(format!("input [{}:0] {}", p.bits - 1, sn));
            for b in 0..p.bits {
                cur[p.wire + b] = format!("{}[{}]", sn, b);
            }
        }
    }
    for p in &f.outputs {
        let sn = sanitize(&p.name);
        if p.bits == 1 {
            output_decls.push(format!("output {}", sn));
        } else {
            output_decls.push(format!("output [{}:0] {}", p.bits - 1, sn));
        }
    }
    let mut wire_decls = Vec::new();
    let mut assigns = Vec::new();
    for (k, g) in f.gates_ir.iter().enumerate() {
        let w = format!("g{k}");
        wire_decls.push(format!("  wire {w};"));
        match g {
            Gate::Not(t) => {
                assigns.push(format!("  assign {w} = ~{};", cur[*t]));
                cur[*t] = w;
            }
            Gate::Cnot(c, t) => {
                assigns.push(format!("  assign {w} = {} ^ {};", cur[*t], cur[*c]));
                cur[*t] = w;
            }
            Gate::Toffoli(a, b, t) => {
                assigns.push(format!(
                    "  assign {w} = {} ^ ({} & {});",
                    cur[*t], cur[*a], cur[*b]
                ));
                cur[*t] = w;
            }
        }
    }
    let mut fout = String::new();
    fout.push_str(&format!(
        "// Synthesizable structural Verilog export from coyote-apple rev_emit\n// source: {}  function: {}  gates: {}  wires: {}\n",
        netlist, f.name, f.gates_ir.len(), n
    ));
    fout.push_str("module rev_kernel(\n");
    let mut header = Vec::new();
    header.extend(input_decls.iter().cloned());
    header.extend(output_decls.iter().cloned());
    fout.push_str(&header.join(",\n"));
    fout.push_str("\n);\n");
    for line in wire_decls {
        fout.push_str(&line);
        fout.push('\n');
    }
    for line in assigns {
        fout.push_str(&line);
        fout.push('\n');
    }
    for p in &f.outputs {
        let sn = sanitize(&p.name);
        if p.bits == 1 {
            fout.push_str(&format!("  assign {sn} = {};\n", cur[p.wire]));
        } else {
            for b in 0..p.bits {
                fout.push_str(&format!(
                    "  assign {sn}[{b}] = {};\n",
                    cur[p.wire + b]
                ));
            }
        }
    }
    fout.push_str("endmodule\n");
    std::fs::write(out_v, &fout).expect("write Verilog");
    println!("emitted_verilog {}", out_v);
    println!("function {}", f.name);
    println!("gates {}", f.gates_ir.len());
    println!("wires {}", n);
    println!("inputs {}", f.inputs.len());
    println!("outputs {}", f.outputs.len());
    println!("verilog_bytes {}", fout.len());
    println!("verilog_lines {}", fout.lines().count());
}

fn parse_u64(s: &str) -> u64 {
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).expect("hex value")
    } else if let Some(n) = s.strip_prefix('-') {
        let v: i64 = n.parse().expect("decimal value");
        (-v) as u64
    } else {
        s.parse().expect("decimal value")
    }
}

fn sim(netlist: &str, fn_name: &str, vectors_path: &str) {
    let (_j, funcs) = parse_netlist(netlist);
    let f = pick_func(&funcs, Some(fn_name));
    let n = nbits(f);
    let text = std::fs::read_to_string(vectors_path).expect("read vectors");
    let mut vectors: Vec<(String, HashMap<String, u64>)> = Vec::new();
    let mut cur_id = "0".to_string();
    let mut cur_map: HashMap<String, u64> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let flds: Vec<&str> = line.split_whitespace().collect();
        if flds[0] == "vector" {
            if !cur_map.is_empty() {
                vectors.push((cur_id.clone(), std::mem::take(&mut cur_map)));
            }
            cur_id = flds.get(1).copied().unwrap_or("0").to_string();
        } else if flds.len() >= 2 {
            cur_map.insert(flds[0].to_string(), parse_u64(flds[1]));
        }
    }
    if !cur_map.is_empty() {
        vectors.push((cur_id, cur_map));
    }
    if vectors.is_empty() {
        vectors.push(("0".to_string(), HashMap::new()));
    }
    for (vid, map) in vectors {
        let mut cur = vec![false; n];
        for p in &f.inputs {
            let val = *map.get(&p.name).unwrap_or(&0);
            for b in 0..p.bits {
                cur[p.wire + b] = ((val >> b) & 1) != 0;
            }
        }
        for g in &f.gates_ir {
            match g {
                Gate::Not(t) => cur[*t] = !cur[*t],
                Gate::Cnot(c, t) => cur[*t] ^= cur[*c],
                Gate::Toffoli(a, b, t) => cur[*t] ^= cur[*a] & cur[*b],
            }
        }
        for p in &f.outputs {
            let mut v = 0u64;
            for b in 0..p.bits {
                if cur[p.wire + b] {
                    v |= 1u64 << b;
                }
            }
            let signed = if p.bits == 64 { v as i64 } else { v as i64 };
            println!("out {} {} {}", vid, p.name, signed);
        }
    }
}

fn cert(netlist: &str, adi_path: &str, out_json: &str, fn_name: Option<&str>) {
    let (top, funcs) = parse_netlist(netlist);
    let f = pick_func(&funcs, fn_name);
    let adi_text = std::fs::read_to_string(adi_path).expect("read adiabatic JSON");
    let adi: Value = serde_json::from_str(&adi_text).expect("parse adiabatic JSON");
    let af = adi["functions"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"].as_str() == Some(f.name.as_str())))
        .unwrap_or_else(|| panic!("adiabatic function {} not found", f.name));
    let gates = f.gates_ir.len() as u64;
    let adi_gates = af["gates"].as_u64().unwrap_or(0);
    let garbage = f
        .erasure["garbage_bits_max"]
        .as_u64()
        .unwrap_or(u64::MAX);
    let ancilla = f.erasure["ancilla_bits"].as_u64().unwrap_or(0);
    let landauer_net = f.erasure["landauer_floor_joules"].as_f64().unwrap_or(f64::NAN);
    let landauer_adi = af["landauer_floor_j"].as_f64().unwrap_or(f64::NAN);
    let conv_heat = af["conventional_heat_j"].as_f64().unwrap_or(f64::NAN);
    let periods = af["by_period"].as_array().cloned().unwrap_or_default();
    let best = periods
        .iter()
        .max_by(|a, b| {
            a["recovery"]
                .as_f64()
                .unwrap_or(0.0)
                .partial_cmp(&b["recovery"].as_f64().unwrap_or(0.0))
                .unwrap()
        })
        .cloned()
        .unwrap_or_else(|| json!({}));
    let recovery = best["recovery"].as_f64().unwrap_or(0.0);
    let period = best["period_s"].as_f64().unwrap_or(0.0);
    let diss = best["dissipation_j"].as_f64().unwrap_or(0.0);
    let pass = garbage == 0
        && gates == adi_gates
        && gates > 0
        && recovery > 1.0
        && landauer_net.is_finite();
    let out = json!({
        "mode": "energy_certificate",
        "source": top["file"],
        "function": f.name,
        "gates": gates,
        "garbage_bits_max": garbage,
        "ancilla_bits": ancilla,
        "landauer_floor_joules_netlist": landauer_net,
        "landauer_floor_joules_adiabatic": landauer_adi,
        "conventional_heat_joules": conv_heat,
        "best_recovery": recovery,
        "best_period_s": period,
        "best_dissipation_joules": diss,
        "energy_saved_joules": conv_heat - diss,
        "verdict": if pass { "pass" } else { "fail" }
    });
    let pretty = serde_json::to_string_pretty(&out).expect("serialize cert");
    if let Some(parent) = Path::new(out_json).parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    std::fs::write(out_json, pretty).expect("write cert");
    println!("cert_file {}", out_json);
    println!("function {}", f.name);
    println!("gates {}", gates);
    println!("garbage_bits_max {}", garbage);
    println!("ancilla_bits {}", ancilla);
    println!("landauer_floor_joules {:.17e}", landauer_net);
    println!("conventional_heat_joules {:.6e}", conv_heat);
    println!("best_recovery {:.14}", recovery);
    println!("best_period_s {:.1e}", period);
    println!("energy_saved_joules {:.6e}", conv_heat - diss);
    println!("verdict {}", if pass { "pass" } else { "fail" });
    if !pass {
        std::process::exit(1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("emit") => {
            if args.len() < 4 {
                eprintln!("usage: emit <netlist.json> <out.v> [fn]");
                std::process::exit(2);
            }
            emit(&args[2], &args[3], args.get(4).map(|s| s.as_str()));
        }
        Some("sim") => {
            if args.len() < 5 {
                eprintln!("usage: sim <netlist.json> <fn> <vectors.txt>");
                std::process::exit(2);
            }
            sim(&args[2], &args[3], &args[4]);
        }
        Some("cert") => {
            if args.len() < 5 {
                eprintln!("usage: cert <netlist.json> <adiabatic.json> <out.json> [fn]");
                std::process::exit(2);
            }
            cert(&args[2], &args[3], &args[4], args.get(5).map(|s| s.as_str()));
        }
        _ => {
            eprintln!("usage: anastasis-verilog-tools <emit|sim|cert> ...");
            std::process::exit(2);
        }
    }
}
