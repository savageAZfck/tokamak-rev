#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_vde =="
check_kernel src/vde_governor.cy "$ART/logs/vde_check.log"
revcheck_kernel src/vde_governor.cy "$ART/logs/vde_revcheck.log"
rev_emit_kernel src/vde_governor.cy vde_governor
run_kernel src/vde_governor.cy "$ART/logs/vde_run.log"
log="$ART/logs/vde_run.log"
assert_line "$log" "roof_floor_strike false"
assert_line "$log" "vertical_hold true"
assert_line "$log" "governor_clamped true"
assert_line "$log" "min_coil_current -36"
assert_line "$log" "counter_pulse_active true"
assert_line "$log" "rewind_max_delta 0"
assert_line "$log" "recovered 1"
echo "PASS VDE governor: vertical_hold=true counter_pulse_active=true roof_floor_strike=false"
ane_parity vde examples/vde_governor_data.txt examples/vde_governor_step_vm.cy 0
verilog_kernel src/vde_governor.cy step examples/vde_governor_step.vec examples/vde_governor_step_vm.cy vde_governor
echo "== prove_vde PASS =="
