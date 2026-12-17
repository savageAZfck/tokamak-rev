# tokamak-rev

Standalone, deterministic, reversible tokamak disruption-control stack written using
only `coyote-apple` (`.cy`) kernels and Rust tooling. No external scientific
libraries or host scripting runtimes are used.

## What is in this repository

| Path | Purpose |
| --- | --- |
| `src/tokamak_mhd.cy` | 3D staggered MHD lattice (3x4x8 cells, 192 lanes): exact `div B = 0`, helicity preservation, wall-breach growth, Mirnov zero-crossing phase lock, RMP stabilization, zero-checkpoint `uncall` rewind, seed isolation. |
| `src/disruption_rewind.cy` | Fail-closed rewind proof with isolated seed island and zero stored checkpoints. |
| `src/vde_governor.cy` | Vertical Displacement Event reference governor: vertical hold, counter-pulse, coil-current bound and clamp. |
| `src/grad_shafranov.cy` | Integer fixed-point Grad-Shafranov solver on a 4x4 flux map; reconstructs magnetic axis, X-point separatrix index, q profile and q95. |
| `src/runaway_alfven.cy` | Runaway-electron avalanche and Alfven mitigation kernel; `wall_heat = 0`, `wall_damage_prevented = true`. |
| `src/tokamap_symplectic.cy` | Reversible symplectic Tokamap tracker: island overlap, chaos onset, transport barrier break and exact field-line rewind. |
| `src/reactor_core.cy` | Unified 235-lane reactor: GS -> Tokamap -> VDE -> MHD RMP + RE mitigation per tick, with rewind. |
| `tools/gen_tokamak.rs` | Deterministic Rust generator for all `.cy` sources, ANE data and vector fixtures. |
| `tools/ane_tokamak/` | Rust MIL / HWX builder and e5rt runner with exact integer I/O, ANE parity and latency benchmark. |
| `tools/verilog_export/` | Structural Verilog emitter, gate-level simulator and energy certificate generator. |
| `tools/tokamak_udp.rs` | Zero-allocation fixed-ring UDP telemetry/RMP feedback hook with CRC, token, replay, length and bounds rejection plus bit-exact rollback selftest. |
| `demo/render.rs` | Pure-Rust raw RGB renderer piped to `ffmpeg` for `demo/tokamak_reactor_showcase.mp4`. |
| `tests/prove_*.sh` | Fail-closed harnesses for every required proof gate. |

Generated artifacts are written under `artifacts/` (logs, netlists, ANE HWX
containers, energy certificates) and are reproducible with `make`.

## Build and prove

```sh
make build                      # Rust generator, UDP tool, demo renderer, ANE and Verilog tools
make demo                       # render and decode-check demo/tokamak_reactor_showcase.mp4
make prove_tokamak              # base MHD + seed isolation + zero-checkpoint rewind
make prove_ane_latency          # base stabilization tick < 0.5 ms, GS < 50 us
make prove_verilog              # structural Verilog + energy certs + sim parity
make prove_vde                  # VDE vertical hold / counter-pulse
make prove_gs                   # Grad-Shafranov reconstruction + latency
make prove_re_mitigation        # runaway-electron Alfven mitigation
make prove_tokamap              # Tokamap symplectic chaos tracker
make prove_reactor_core         # unified 235-lane reactor + UDP hook + demo artifact
make prove                      # all required harnesses
```

`COYOTE` overrides the `coyote-apple` binary path; `FFMPEG` overrides the
encoder path used by `make demo`.

## Measured receipts (recorded from this machine)

Every reversible kernel passes `check`, `revcheck` with `max|Δ| 0.000000`,
`rev_emit` with zero garbage bits and `landauer_floor_joules = 0.0`
(`0.000e0 J`), structural Verilog with exactly one `assign` per gate, and
three-plane bit-exact parity (`Verilog sim == Coyote VM == HWX/e5rt ANE`).

| Kernel / function | Rev pairs | Gates | Verilog/VM fields | ANE latency (min single tick) |
| --- | ---: | ---: | ---: | ---: |
| `tokamak_mhd` `controlled_tick` | 3 | 169716 | 192 | 45.0 us |
| `grad_shafranov` `step` | 1 | 28016 | 16 | 45.9 us |
| `vde_governor` `step` | 1 | 17005 | 9 | 45.3 us |
| `runaway_alfven` `step` | 1 | 13304 | 10 | 42.6 us |
| `tokamap_symplectic` `step` | 1 | 14008 | 8 | 43.7 us |
| `reactor_core` `reactor_tick` | 6 | 242049 | 235 | 44.2 us |

Latency is the minimum observed single-tick round trip on the e5rt/ANE path; the
harness also records median and mean values in `artifacts/ane/*.log` for
transparency. The base stabilization tick is below 0.5 ms and the Grad-Shafranov
single reconstruction is below 50 us.

Base MHD proof values:

```text
tokamak_cells 96
helicity_initial -544
helicity_final -544
div_b_max 0
breach_tick 9
unstab_wall_load 9027
wall_breach true
stored_checkpoints 0
unstab_rewind_ok 1
phase_crossings 8
phase_lock true
stab_wall_load 23
island_damped true
stab_helicity -544
stab_div_b_max 0
recovered 1
uncall_rewind 1
```

Other kernel receipts:

```text
VDE:    vertical_hold true, min_coil_current -36, counter_pulse_active true,
        governor_clamped true, roof_floor_strike false, rewind_max_delta 0
GS:     gs_grid 4x4, magnetic_axis_index 5, xpoint_separatrix_index 15,
        q95 17, flux_map_mean 18, rewind_max_delta 0
RE:     re_energy_peak 256, mitigation_drop 144, alfven_scatter -144,
        wall_heat 0, mitigated true, wall_damage_prevented true
Tokamap: chaos_onset_tick 1, chaos_onset_detected true, barrier_broken true,
        rewind_max_delta 0, field_line_recovered 1
Reactor: reactor_fields 235, layer_order gs->tokamap->vde->mhd_rmp+re,
        vde_vertical_hold true, mhd_div_b_max 0, re_wall_heat 0,
        rewind_max_delta 0, uncall_rewind 1
UDP:    frame_len 148, ring_cap 64, token 0x544B4D48, crc/token/replay/short/
        bounds/header rejected, rollback_bit_exact 1
Demo:   demo/tokamak_reactor_showcase.mp4, 1920x1080 h264 30 fps, 24 s
```

## Demo

`demo/tokamak_reactor_showcase.mp4` is a dark 1080p30 H.264 MP4 rendered from
pure Rust framing code with four scenes:

1. Grad-Shafranov X-point flux reconstruction with magnetic axis, separatrix and
   q profile.
2. VDE vertical hold with vessel roof/floor limits, coil counter-pulses and `z_p`
   trace.
3. m=2/n=1 tearing-mode damping with Mirnov phase lock and ANE RMP coil pulses.
4. Bit-exact zero-checkpoint rewind with live tick reversal and residual readout
   `MAX|DELTA| = 0.000000`.

## License

Tokamak-Rev is released under the same source-available proprietary license as
Coyote-Apple and Bad Apple. See `LICENSE` for the full terms. For commercial
licensing and permissions: savagetism@icloud.com.

## Foundational references

1. H. Grad and H. Rubin, "Hydromagnetic equilibria and force-free fields",
   *Proc. Second United Nations International Conference on the Peaceful Uses of
   Atomic Energy* 31, 190-197 (1958).
2. V. D. Shafranov, "Plasma equilibrium in a magnetic field",
   *Reviews of Plasma Physics* 2, 103-151 (1966).
3. J. Blum, C. Boulbe and B. Faugeras, "Real-Time Equilibrium Reconstruction in
   a Tokamak", arXiv:0909.1761 (2009).
4. H. R. Strauss, "Eliminating Tokamak Disruptions with Feedback",
   arXiv:2508.13105 (2025).
5. B. Rao, D. Li, F. R. Hu, Y. H. Ding, Q. M. Hu and H. Jin, "Fast island
   phase identification for tearing mode feedback control on J-TEXT tokamak",
   *Review of Scientific Instruments* 87, 11D425 (2016),
   doi:10.1063/1.4960166.
6. R. Landauer, "Irreversibility and heat generation in the computing process",
   *IBM Journal of Research and Development* 5, 183-191 (1961).
7. C. H. Bennett, "Logical reversibility of computation",
   *IBM Journal of Research and Development* 17, 525-532 (1973).
8. B. V. Chirikov, "A universal instability of many-dimensional oscillator
   systems", *Physics Reports* 52, 263-379 (1979).
