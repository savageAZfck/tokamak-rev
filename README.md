# tokamak-rev

Deterministic, reversible tokamak disruption-control stack in pure `coyote-apple` (`.cy`) kernels and Rust tooling. It uses no Python, no CoreML, and no external scientific libraries. Every control kernel is bit-reversible with zero ancilla garbage, zero Landauer energy, and three-plane bit-exact parity across `Verilog sim == Coyote VM == HWX/e5rt ANE`.

## Quick start

```sh
make build                      # build generator, tools, ANE runner, Verilog exporter
make gen                        # regenerate all .cy modules, fixtures, and shot trace
make prove                      # run every fail-closed proof harness
```

`COYOTE` overrides the `coyote-apple` binary path (default `$HOME/coyote-apple/target/release/coyote-apple`). `FFMPEG` overrides the video encoder path used by `make demo`.

## Proof targets

```sh
make prove_tokamak              # base 96-cell MHD, seed isolation, zero-checkpoint rewind
make prove_ane_latency          # single-tick gates and 10,000-tick tail-latency gates
make prove_verilog              # structural Verilog, energy certs, sim/VM/ANE parity
make prove_vde                  # VDE vertical hold and counter-pulse
make prove_gs                   # 4x4 Grad-Shafranov solver
make prove_re_mitigation        # runaway-electron Alfven mitigation
make prove_tokamap              # Tokamap symplectic chaos tracker
make prove_reactor_core         # 235-lane reactor core, UDP hook, demo artifact
make prove_hi_res               # 32x32 Grad-Shafranov + 8x16x32 distributed MHD
make prove_real_shot            # real-shot ingestion, replay, noise lock, suppression
make prove_enc_reactor          # garbled circuit reactor + differential privacy
make prove_gyro                 # gyrofluid zonal-flow ITB suppression
make prove_elm                  # peeling-ballooning ELM pellet pacer
make prove_coil_revtrain        # wall-impedance adaptation + exact unlearning
make prove_seu                  # dual-shard neutron SEU detection + self-healing
make prove                      # all of the above
```

## What is in this repository

### Frontier modules

| Path | Capability |
| --- | --- |
| `src/gs_32x32.cy` | `32x32` (1,024-cell) fixed-point Grad-Shafranov solver with high-resolution X-point separatrix geometry and `q` profile. |
| `src/mhd_mesh_4096.cy` | `8x16x32` (4,096-cell) 3D MHD split across two `meshnode` shards with a 512-cell seam plane, boundary flux continuity, SHA-256 mutual witnessing, and exact rewind. |
| `tools/ingest_shot.rs` | Pure-Rust binary shot ingestor, deterministic trace generator, metadata verifier, and fixed-point replay with overflow guard, Mirnov phase lock, and pre-TQ suppression. |
| `examples/shots/` | `disruption_shot_01.bin` (32,804 bytes) and provenance metadata JSON for a four-channel MAST/JET-like disruption trace (`dB_theta/dt`, `I_p`, `V_loop`, flux loop; 10 kHz, 2,048 samples). |
| `src/enc_reactor.cy` | Blind reactor: `m=2/n=1` tearing-mode phase detector and RMP coil feedback lowered through `enc_rev` Yao garbled circuits with DP budget annotations. |
| `src/gyro_turbulence.cy` | Integer Hasegawa-Wakatani drift-wave turbulence vs. `E x B` zonal-flow shear; suppresses anomalous heat flux and triggers an Internal Transport Barrier. |
| `src/elm_pacer.cy` | Peeling-ballooning edge pedestal limit and bootstrap-current check; fires deterministic micro-ELM pellet pulses before a giant ELM erupts. |
| `src/coil_revtrain.cy` | Reversible RMP/VDE coil gain adaptation to vessel wall resistivity drift, with bit-exact `uncall` unlearning back to birth gains. |
| `src/seu_selfheal.cy` | Dual mutually-witnessed reactor shards with SHA-256 witness checks, 14.1 MeV neutron bit-flip detection, rollback, and zero missed ticks. |

### Base modules and tools

| Path | Purpose |
| --- | --- |
| `src/tokamak_mhd.cy` | Base 3x4x8 staggered MHD lattice (192 lanes): exact `div B = 0`, helicity preservation, wall-breach growth, Mirnov phase lock, RMP stabilization, rewind. |
| `src/disruption_rewind.cy` | Fail-closed seed isolation and zero-checkpoint rewind proof. |
| `src/vde_governor.cy` | Vertical Displacement Event reference governor with coil-current clamp and counter-pulse. |
| `src/grad_shafranov.cy` | Base 4x4 fixed-point Grad-Shafranov solver. |
| `src/runaway_alfven.cy` | Runaway-electron avalanche and Alfven mitigation kernel. |
| `src/tokamap_symplectic.cy` | Reversible symplectic Tokamap chaos and transport-barrier tracker. |
| `src/reactor_core.cy` | Unified 235-lane reactor (`GS -> Tokamap -> VDE -> MHD RMP + RE`) per tick. |
| `tools/gen_tokamak.rs` | Deterministic generator for all `.cy` modules, data fixtures, vectors, VM wrappers, and constant wall state. |
| `tools/sha256.rs` | Pure-Rust SHA-256 helper used by the shot ingestor. |
| `tools/mesh_witness.rs` | Parses two-shard MHD state dumps, verifies seam continuity, computes mutual SHA-256 witness transcripts, and tests single-bit tamper detection. |
| `tools/ane_tokamak/` | MIL/HWX builder and e5rt runner with exact integer I/O, ANE/VM parity, `bench` (10,000-tick tail latency), and `wallcheck` (4 MiB constant-state graph). |
| `tools/verilog_export/` | Structural Verilog emitter, gate-level simulator, and energy certificate generator. |
| `tools/tokamak_udp.rs` | Fixed-ring UDP telemetry/RMP hook with CRC, token, replay, length, and bounds rejection plus bit-exact rollback selftest. |
| `demo/render.rs` | Pure-Rust raw RGB renderer piped to `ffmpeg` for `demo/tokamak_reactor_showcase.mp4`. |
| `tests/prove_*.sh` | Fail-closed harnesses for every proof gate. |

Generated fixtures under `examples/` and artifacts under `artifacts/` (logs, netlists, HWX containers, certificates) are reproducible with `make gen` and `make prove`.

## Measured receipts

Recorded from the latest full `make prove` run on this machine.

### Shared invariants

Every new module passes:

- `check`: type and structure check passes.
- `revcheck`: `max|Δ| 0.000000` on every reversible pair.
- `rev_emit`: `garbage_bits_max 0`, `landauer_floor_joules 0.0` (`0.000e0 J`).
- Structural Verilog: exactly one `assign` per gate, zero `always` / `initial` blocks.
- Three-plane parity: `Verilog sim == Coyote VM == HWX/e5rt ANE` with bit-exact outputs.

### Reversible kernels and parity

| Kernel / function | Rev pairs | Gates | Parity fields | ANE single tick (us) |
| --- | ---: | ---: | ---: | ---: |
| `tokamak_mhd` `controlled_tick` | 3 | 169,716 | 192 | 44.000 |
| `grad_shafranov` `step` | 1 | 28,016 | 16 | 44.542 |
| `vde_governor` `step` | 1 | 17,005 | 9 | 40.791 |
| `runaway_alfven` `step` | 1 | 13,304 | 10 | 44.500 |
| `tokamap_symplectic` `step` | 1 | 14,008 | 8 | — |
| `reactor_core` `reactor_tick` | 6 | 242,049 | 235 | 40.750 |
| `gs_32x32` `step` | 1 | 173,504 | 1,024 | 71.792 |
| `mhd_mesh_4096` `shard_a_step` | 2 | 239,040 | 2,048 | 190.209 |
| `mhd_mesh_4096` `shard_b_step` | 2 | 239,040 | 2,048 | 193.542 |
| `enc_reactor` `phase_detect` | 2 | 14,520 | 16 | 41.542 |
| `enc_reactor` `rmp_feedback` | 2 | 12,417 | — | — |
| `gyro_turbulence` `step` | 1 | 20,180 | 12 | 43.292 |
| `elm_pacer` `step` | 2 | 5,852 | 12 | 44.166 |
| `coil_revtrain` `wall_adapt` | 1 | 38,302 | 20 | 40.667 |
| `seu_selfheal` `shard_step` | 1 | 19,604 | 16 | 43.792 |

### 10,000-tick ANE benchmark

Cold `.hwx` load, wired IOSurface buffers, direct precompiled e5rt path, 10,000 consecutive feedback ticks:

| Run | Cold `.hwx` load (us) | min (us) | p50 (us) | p95 (us) | p99 (us) | max (us) | Gate |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Base stabilization | 6,820.750 | 68.333 | 85.917 | 121.875 | 131.292 | 161.875 | p99 < 150, max < 500 |
| `32x32` Grad-Shafranov | 7,061.250 | 69.917 | 85.250 | 104.708 | 121.875 | 145.875 | p99 < 250, max < 250 |

### Supercomputer comparison

This compares the `tokamak-rev` nuclear fusion control loop with a full-physics tokamak simulation on a leadership-class supercomputer. It is a class comparison, not a like-for-like solver benchmark: `tokamak-rev` runs reduced-order exact-integer fusion control kernels, while XGC simulates trillions of gyrokinetic particles.

| Platform | Fusion tokamak workload | Latency per step | Power draw | Source |
| --- | --- | ---: | ---: | --- |
| Apple M4 ANE (this 13-inch MacBook Air, Mac16,12, 16 GB) | `tokamak-rev` fusion control kernels: 235-lane reactor core, MHD, Grad-Shafranov, VDE and runaway-electron ticks | ~42 µs per tick (single-tick ANE gates 40.7–44.5 µs) | 0.50 W average, 0.77 W peak on the ANE rail during repeated 10,000-tick runs; 0.03 W idle. Whole-system power excluded. | [ANE single-tick table](#reversible-kernels-and-parity); power measured 2026-12-26 on this machine with `powermetrics --samplers ane_power` while running 8 repeated `tokamak-ane bench` runs (`32x32` Grad-Shafranov, 10,000 ticks each) |
| Summit, Oak Ridge National Laboratory (200 PF, 27,648 NVIDIA V100 GPUs) | XGC ITER fusion edge-plasma simulation: 2 trillion particles, more than 1,000 time steps, using most of Summit | one full day or longer per simulation (about 86 s per step at one day / 1,000 steps) | 13 MW peak | [OLCF news, 2021-02-18](https://www.olcf.ornl.gov/2021/02/18/scientists-use-supercomputers-to-study-reliable-fusion-reactor-design-operation); [OLCF Summit system specifications](https://www.olcf.ornl.gov/olcf-resources/compute-systems/summit) |

One full day per 1,000 steps is about 86 s per step. Against the ~42 µs ANE tick, that is about **2.1×10^6 times longer per step**. Summit's 13 MW peak is about **1.7×10^7 times** the measured 0.77 W ANE peak (about **2.6×10^7 times** the 0.50 W average). `powermetrics` reports estimated rail power, and the supercomputer number is for a much higher-fidelity simulation, so the claim is fusion control-class latency at sub-watt ANE power, not that a laptop replaces a supercomputer solver.

### Capability receipts

```text
GS 32x32: cells 1024, grid 32x32, axis 433 (13,17), X-point 912 (28,16),
          separatrix flux -12, separatrix cells 3, q95 83, flux mean 105,
          rewind_max_delta 0, recovered 1
MHD 4096: cells 4096, lattice 8x16x32, shards 2 (2048 cells each),
          boundary plane 512, seam_flux_max_delta 0, boundary_flux_continuity true,
          div_b_max 0, witness_protocol mutual_sha256, mutual_witness_verified 1,
          single_bit_tamper_detected 1, rewind_max_delta 0, uncall_rewind 1
Real shot: 4 channels, 2048 samples, 10 kHz, magic TKSH, 32804 bytes,
          metadata_verified 1, overflow_selftest 1, i64_wrap_events 0,
          mirnov_crossings 25, phase_lock 1 (1000 permille, jitter 95238 ppm),
          noise floor 1822, trigger 54.100 ms, TQ 153.600 ms, lead 99.500 ms,
          suppression_ahead_of_tq 1, disruption_suppressed 1
Enc reactor: 16 fields, 2 rev functions, blind_operator_stability 1,
          enc_rev faithful=true inverse_labels=true wrong-key collisions=0,
          DP releases 3 (epsilon 0.5 each), composed eps=1.5 delta=0 <= budget eps=2/1e-9,
          over-budget eps=1 fails closed
Gyro:     fields 12, omega_E×B 0 -> 78 > threshold 30, ITB tick 8,
          anomalous flux 408 -> 36, suppression 88 permille, rewind_max_delta 0
ELM:      fields 12, alpha limit 140, damage threshold 160, unpaced giant tick 10,
          7 paced pulses, first pulse tick 6, lead 4, micro-ELM load 101,
          giant_elm_prevented true, rewind_max_delta 0
Coil:     20 fields, 4 MiB constant state (2,097,152 fp16 entries),
          wall resistivity 0 -> 64, gain 1200 -> -880, margin 200 -> -120 (degraded),
          unlearn 64 steps max_delta 0, birth gains restored, margin 200,
          revtrain verdict pass (gates 38302, max_diff 0.0, garbage_bits 0),
          e5rt wall graph identity_ok 1 with wired buffers
SEU:      2 shards, 16 fields, SHA-256 witness, 14.1 MeV bitflips injected 3,
          detected 3, healed 3, first detected tick 7, missed ticks 0,
          stabilization ticks 32, final witness match 1, rewind_max_delta 0
```

Base proofs also hold: MHD `div_b_max 0`, helicity preserved, wall breach
detected and rewound; VDE `vertical_hold true`; RE `wall_heat 0`; Tokamap
barrier break and field-line recovery; unified reactor `mhd_div_b_max 0`,
`re_wall_heat 0`, `uncall_rewind 1`; UDP hook rejects CRC/token/replay/short/
bounds/header faults and `rollback_bit_exact 1`.

## Demo

`demo/tokamak_reactor_showcase.mp4` is a 1920x1080, 30 fps H.264 MP4 rendered from pure Rust framing code with four scenes: Grad-Shafranov X-point reconstruction, VDE vertical hold, `m=2/n=1` tearing-mode RMP damping with Mirnov phase lock, and bit-exact zero-checkpoint rewind with live residual readout.

`demo/tokamak_reactor_showcase_4k60.mp4` is the 40 s 4K60 cinematic cut (`make demo_hq`): 3840x2160 H.264 High CRF 15, 60 fps, AAC 48 kHz stereo procedural soundtrack, CoreText Avenir Next + Menlo typography, antialiased analytic graphics and six chapters (intro, Grad-Shafranov 32x32 separatrix, MHD 4096 + RMP, real-shot replay and pre-TQ suppression, bit-exact rewind, outro).

## Layout and conventions

- Kernel sources are generated by `tools/gen_tokamak.rs`; edit the generator, then run `make gen`.
- New proof targets are fail-closed shell harnesses under `tests/` and must be added to `prove` in the `Makefile`.
- ANE graphs run on bare `HWX/e5rt` through `mil_infer` with IOSurface wired buffers; `external_model_runtime 0`.
- Shot metadata uses SHA-256 plus CRC-32 and size verification; the replay path uses `i128` intermediates and saturation guards.

## License

Tokamak-Rev is released under the same source-available proprietary license as Coyote-Apple and Bad Apple. See `LICENSE` for the full terms. For commercial licensing and permissions: savagetism@icloud.com.

## Foundational references

1. H. Grad and H. Rubin, "Hydromagnetic equilibria and force-free fields", *Proc. Second United Nations International Conference on the Peaceful Uses of Atomic Energy* 31, 190-197 (1958).
2. V. D. Shafranov, "Plasma equilibrium in a magnetic field", *Reviews of Plasma Physics* 2, 103-151 (1966).
3. J. Blum, C. Boulbe and B. Faugeras, "Real-Time Equilibrium Reconstruction in a Tokamak", arXiv:0909.1761 (2009).
4. H. R. Strauss, "Eliminating Tokamak Disruptions with Feedback", arXiv:2508.13105 (2025).
5. B. Rao et al., "Fast island phase identification for tearing mode feedback control on J-TEXT tokamak", *Review of Scientific Instruments* 87, 11D425 (2016), doi:10.1063/1.4960166.
6. R. Landauer, "Irreversibility and heat generation in the computing process", *IBM Journal of Research and Development* 5, 183-191 (1961).
7. C. H. Bennett, "Logical reversibility of computation", *IBM Journal of Research and Development* 17, 525-532 (1973).
8. B. V. Chirikov, "A universal instability of many-dimensional oscillator systems", *Physics Reports* 52, 263-379 (1979).
