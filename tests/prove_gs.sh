#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_gs =="
check_kernel src/grad_shafranov.cy "$ART/logs/gs_check.log"
revcheck_kernel src/grad_shafranov.cy "$ART/logs/gs_revcheck.log"
rev_emit_kernel src/grad_shafranov.cy grad_shafranov
run_kernel src/grad_shafranov.cy "$ART/logs/gs_run.log"
log="$ART/logs/gs_run.log"
assert_line "$log" "gs_grid 4x4"
assert_line "$log" "gs_fixed_point_iters 12"
assert_line "$log" "magnetic_axis_index 5"
assert_line "$log" "xpoint_separatrix_index 15"
assert_line "$log" "q95 17"
assert_line "$log" "rewind_max_delta 0"
assert_line "$log" "recovered 1"
echo "PASS Grad-Shafranov integer solver: axis=5 xpoint=15 q95=17 flux mean=18"
ane_parity gs examples/grad_shafranov_data.txt examples/grad_shafranov_step_vm.cy 50
gs_log="$ART/ane/gs.log"
gs_us="$(awk '/^latency_us /{print $2}' "$gs_log")"
awk -v v="$gs_us" 'BEGIN{exit !(v < 50.0)}' || fail "GS latency $gs_us >= 50 us"
echo "PASS GS ANE single reconstruction latency ${gs_us} us < 50 us"
verilog_kernel src/grad_shafranov.cy step examples/grad_shafranov_step.vec examples/grad_shafranov_step_vm.cy grad_shafranov
echo "== prove_gs PASS =="
