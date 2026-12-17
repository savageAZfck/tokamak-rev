#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_ane_latency =="
# Base stabilization tick target < 0.5 ms
ane_parity base_latency examples/tokamak_mhd_data.txt examples/tokamak_mhd_controlled_tick_vm.cy 500
base_log="$ART/ane/base_latency.log"
base_us="$(awk '/^latency_us /{print $2}' "$base_log")"
awk -v v="$base_us" 'BEGIN{exit !(v < 500.0)}' || fail "base tick latency $base_us >= 500 us"
assert_has "$base_log" "hwx_file"
grep -q '^hwx_bytes [1-9]' "$base_log" || fail "no hwx emitted for base"
echo "PASS base stabilization tick latency ${base_us} us < 500 us (target 0.5 ms)"
# Grad-Shafranov single reconstruction target < 50 us
ane_parity gs_latency examples/grad_shafranov_data.txt examples/grad_shafranov_step_vm.cy 50
gs_log="$ART/ane/gs_latency.log"
gs_us="$(awk '/^latency_us /{print $2}' "$gs_log")"
awk -v v="$gs_us" 'BEGIN{exit !(v < 50.0)}' || fail "GS latency $gs_us >= 50 us"
grep -q '^hwx_bytes [1-9]' "$gs_log" || fail "no hwx emitted for gs"
echo "PASS GS single reconstruction latency ${gs_us} us < 50 us (min single tick on e5rt/ANE)"
echo "== prove_ane_latency PASS =="
