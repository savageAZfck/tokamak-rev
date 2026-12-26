# Tokamak-Rev 4K Capability Film

The **Tokamak-Rev 4K Capability Film** is a 48-second overview of the reversible fusion-control stack, real MAST shot replay, six frontier kernels, and three-plane parity results. It uses only data and receipts from this repository.

## Master format

| Property | Value |
| --- | --- |
| File | `Tokamak-Rev-4K-Capability-Film.mp4` |
| Picture | 3840x2160 UHD, 30 fps, 48.0 s, HEVC Main 10, BT.709 |
| Sound | AAC stereo 48 kHz, original score and sound effects |
| Scene design | 3840x2160 vector scene |
| Render pipeline | Video editor export at 1920x1080, Lanczos resample to 3840x2160, 10-bit HEVC encode |

The film is edited in the Freebuff video editor and exported at 1920x1080. The UHD master is produced from that export with a high-quality Lanczos resample to 3840x2160 and a 10-bit HEVC encode. No third-party footage is used.

## Chapters

| Time | Chapter | Content |
| --- | --- | --- |
| 0.0-5.5 s | Intro | Title, subtitle "Reversible disruption control at chip speed", three invariants (zero garbage, zero Landauer loss, exact un-call rewind), and data/proof footer. |
| 5.5-13.5 s | 01 / Real disruption replay | MAST 12146 FAIR-MAST level 2 trace, 4 channels, 2,048 samples at 10 kHz. Trigger 95.900 ms, thermal quench 153.600 ms, suppression lead 57.700 ms, `SUPPRESSED 1`, and the real Mirnov dB/dt window. |
| 13.5-21.5 s | 02 / Reversible compute | `Δ = 0` bit-exact un-call rewind, zero stored checkpoints, `garbage_bits_max 0`, `landauer_floor_joules 0.0`, and reversible pairs 1-6 with `max|Δ| 0.000000`. |
| 21.5-34.0 s | 03 / Frontier capabilities | Six kernel cards: detached divertor, SPI assimilation, helium ash, ECRH NTM lock, liquid-wall MHD, and interlock quorum. |
| 34.0-42.0 s | 04 / Three planes. One answer. | Structural Verilog = Coyote VM = Apple ANE. ANE single tick about 42 us (single-tick gates 40.7-44.5 us), 235-lane reactor core, 0.77 W peak / 0.50 W average / 0.03 W idle on the ANE rail, and the 2.1 million x per-step speed-class comparison with Summit XGC. |
| 42.0-48.0 s | Outro | 21 proof targets, 6 new frontier kernels, real shot data, and repository attribution. |

## On-screen receipts

### Real shot replay (MAST 12146)

- Source: FAIR-MAST level 2 shot 12146, CC BY-SA 4.0.
- Channels: 4, samples: 2,048 at 10 kHz, 204.8 ms window.
- Trigger: 95.900 ms.
- Thermal quench: 153.600 ms (absolute 267.000 ms).
- Suppression lead: 57.700 ms.
- Result: `SUPPRESSION_AHEAD_OF_TQ 1`, suppressed 1.
- Note in the film: real MAST Mirnov data has no synthetic 80 Hz coherence; the trace still triggers early.

### Six frontier kernels

| Card | Headline | Supporting values |
| --- | --- | --- |
| Detached divertor | 5,552 -> 1,544 | Tile peak below 1,800 melt limit, core radiation stays below collapse; energy exact; rotated sweep; puff trim ticks 1; tile wrap events 0. |
| SPI assimilation | 100 -> 52 | Four timed pellet pulses cut wall asymmetry below 60; 4 barrels; isotropy 0; 400 atoms conserved; wall load 52 < 60. |
| Helium ash | 10 / 32 | Thermal and ash recovery inside the fixed 32-tick budget; 1300 nucleons; pump control; burn-rate lookup reversible; rewind exact. |
| ECRH NTM lock | 130 -> 18 | Tearing-mode island below the lock threshold of 20; 16 O-point pulses; 48 X-point blanks; mirror `|angle|` max 5 <= stop limit 40. |
| Liquid-wall MHD | 86-114 | Eight-sector film coverage inside the 60-140 window; volume 800; 3-plane parity; Verilog = Coyote VM = HWX/e5rt ANE. |
| Interlock quorum | Tick 8 | Quorum loss trips fail-closed on the exact tick; 0 false quench; syndrome 255; 3 minority faults rejected; invertible forensics. |

### Three-plane parity and speed class

- Structural Verilog: 1 `assign` per gate, zero behavioral blocks, simulator output equals VM output.
- Coyote VM: `.cy` kernels, forward and uncall, bit-exact integer execution.
- HWX/e5rt ANE: Apple ANE, wired buffers, zero runtime, silicon execution.
- ANE single tick: about 42 us for the 235-lane reactor core; single-tick gates 40.7-44.5 us.
- ANE rail power: 0.77 W peak on repeated 10,000-tick runs; 0.50 W average; 0.03 W idle.
- Speed class: about 2.1 million times longer per step for Summit XGC; this is a fusion-control class comparison, not a like-for-like solver benchmark.
- Proof footer: 21 proof targets pass, zero garbage, zero Landauer loss.

## Soundtrack and cue sheet

All audio is original and generated for this film.

- **Score**: `score.mp3`, 48.04 s cinematic electronic score, mixed at -5 dB, with a 1.8 s fade-out.
- **Transitions**: `transition.mp3`, 0.89 s, at -13 dB, placed at 5.05 s, 13.05 s, 21.05 s, 33.55 s, and 41.55 s.
- **Impacts**: `impact.mp3`, 1.78 s, at 0 s (-11 dB) and 34 s (-14 dB).
- **Riser**: `riser.mp3`, 2.01 s, at -17 dB, placed at 32 s into the parity transition.

The music runs continuously under every chapter. Sound effects mark the chapter cuts and the 34 s parity reveal.

## Editing and export

The source is the edited video artifact titled "Tokamak-Rev 4K Capability Film" in Freebuff. It uses six timed groups, a 3840x2160 scene, 30 fps, vector typography (Space Grotesk, Inter, JetBrains Mono), a stacked waveform built from the real shot window, and four audio tracks.

To refresh the film after a new proof result:

1. Update the on-screen values and receipts in the video artifact.
2. Render preview frames for the changed chapter and check for clipping.
3. Export the MP4 and resample to 3840x2160 for the UHD master.
4. Keep the numbers in this file and `README.md` in sync with `make prove` output.
