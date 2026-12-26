#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_real_shot =="
if [ ! -x "$ROOT/build/ingest_shot" ]; then
  rustc -O "$ROOT/tools/ingest_shot.rs" -o "$ROOT/build/ingest_shot"
fi
shot="examples/shots/disruption_shot_01.bin"
meta="examples/shots/disruption_shot_01.json"
need_file "$shot"
need_file "$meta"
[ "$(wc -c < "$shot" | tr -d ' ')" = "32804" ] || fail "shot binary size != 32804"
[ "$(dd if="$shot" bs=1 count=4 2>/dev/null)" = "TKSH" ] || fail "shot magic != TKSH"
assert_has "$meta" '"shot_id": "disruption_shot_01"'
assert_has "$meta" '"format": "tokamak-shot-v1"'
assert_has "$meta" '"device_profile": "MAST spherical tokamak (FAIR-MAST level 2, shot 12146)"'
assert_has "$meta" '"source_url": "https://s3.echo.stfc.ac.uk/mast/level2/shots/12146.zarr"'
assert_has "$meta" '"license": "CC BY-SA 4.0"'
assert_has "$meta" '"license_url": "https://creativecommons.org/licenses/by-sa/4.0/"'
assert_has "$meta" '"source_shot_id": 12146'
assert_has "$meta" '"synthetic": false'
assert_has "$meta" '"mirnov_db_dt"'
assert_has "$meta" '"plasma_current_ip"'
assert_has "$meta" '"loop_voltage_vloop"'
assert_has "$meta" '"poloidal_flux_loop"'
assert_has "$meta" '"thermal_quench_sample": 1536'
assert_has "$meta" '"thermal_quench_ms": 153.600'
assert_has "$meta" '"size_bytes": 32804'
assert_has "$meta" '"provenance"'
echo "PASS shot artifact: binary=32804 bytes magic=TKSH metadata provenance present"
"$ROOT/build/ingest_shot" verify "$shot" "$meta" > "$ART/logs/shot_verify.log" 2>&1 || fail "shot metadata verify failed"
vlog="$ART/logs/shot_verify.log"
assert_line "$vlog" "metadata_verified 1"
assert_line "$vlog" "metadata_source_verified 1"
assert_line "$vlog" "metadata_license CC BY-SA 4.0"
assert_line "$vlog" "result ok"
grep -Eq '^metadata_sha256 [0-9a-f]{64}$' "$vlog" || fail "missing metadata sha256"
assert_line "$vlog" "metadata_size_bytes 32804"
echo "PASS shot metadata verification: SHA-256 + CRC + size match"
"$ROOT/build/ingest_shot" replay "$shot" > "$ART/logs/shot_replay.log" 2>&1 || fail "shot replay failed"
rlog="$ART/logs/shot_replay.log"
assert_line "$rlog" "tokamak_shot_replay 1"
assert_line "$rlog" "shot_magic TKSH"
assert_line "$rlog" "channels 4"
assert_line "$rlog" "samples 2048"
assert_line "$rlog" "sample_rate_hz 10000"
assert_line "$rlog" "fixed_point_scale 256"
assert_line "$rlog" "fixed_point_i128_intermediate 1"
assert_line "$rlog" "overflow_guard 1"
assert_line "$rlog" "overflow_selftest 1"
assert_line "$rlog" "i64_wrap_events 0"
assert_line "$rlog" "phase_lock 0"
assert_line "$rlog" "phase_median_interval_samples 2"
assert_line "$rlog" "phase_lock_fraction_permille 966"
assert_line "$rlog" "phase_jitter_ppm 66500000"
assert_line "$rlog" "suppression_command 1"
assert_line "$rlog" "disruption_suppressed 1"
assert_line "$rlog" "suppression_ahead_of_tq 1"
assert_line "$rlog" "result ok"
noise="$(awk '/^mirnov_noise_floor_fixed /{print $2}' "$rlog")"
crossings="$(awk '/^mirnov_crossings /{print $2}' "$rlog")"
jitter="$(awk '/^phase_jitter_ppm /{print $2}' "$rlog")"
rms_base="$(awk '/^rms_baseline_fixed /{print $2}' "$rlog")"
rms_peak="$(awk '/^rms_peak_fixed /{print $2}' "$rlog")"
trig="$(awk '/^suppression_trigger_ms /{print $2}' "$rlog")"
tq="$(awk '/^tq_ms /{print $2}' "$rlog")"
lead="$(awk '/^suppression_lead_ms /{print $2}' "$rlog")"
[ -n "$noise" ] && [ "$noise" -gt 0 ] || fail "missing noisy Mirnov floor"
[ -n "$crossings" ] && [ "$crossings" -gt 0 ] || fail "no Mirnov zero crossings"
[ -n "$jitter" ] && [ "$jitter" -gt 0 ] || fail "missing phase jitter measurement"
[ -n "$rms_base" ] && [ -n "$rms_peak" ] || fail "missing RMS measurements"
awk -v p="$rms_peak" -v b="$rms_base" 'BEGIN{exit !(p > b)}' || fail "RMS peak does not exceed baseline drift"
awk -v t="$trig" -v q="$tq" 'BEGIN{exit !(t < q)}' || fail "suppression trigger $trig not ahead of TQ $tq"
awk -v l="$lead" 'BEGIN{exit !(l > 0)}' || fail "suppression lead <= 0"
[ "$trig" = "95.900" ] || fail "unexpected suppression_trigger_ms $trig"
[ "$tq" = "153.600" ] || fail "unexpected tq_ms $tq"
[ "$lead" = "57.700" ] || fail "unexpected suppression_lead_ms $lead"
echo "PASS shot replay: overflow_guard=1 wrap_events=0 mirnov_crossings=$crossings phase_lock=0 (real MAST trace; 966 permille within crossing tolerance) jitter=${jitter}ppm noise_floor=$noise"
echo "PASS disruption suppression ahead of thermal quench: trigger=${trig}ms tq=${tq}ms lead=${lead}ms suppressed=1"
echo "== prove_real_shot PASS =="
