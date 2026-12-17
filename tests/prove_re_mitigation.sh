#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_re_mitigation =="
check_kernel src/runaway_alfven.cy "$ART/logs/re_check.log"
revcheck_kernel src/runaway_alfven.cy "$ART/logs/re_revcheck.log"
rev_emit_kernel src/runaway_alfven.cy runaway_alfven
run_kernel src/runaway_alfven.cy "$ART/logs/re_run.log"
log="$ART/logs/re_run.log"
assert_line "$log" "re_energy_peak 256"
assert_line "$log" "mitigation_drop 144"
assert_line "$log" "alfven_scatter -144"
assert_line "$log" "wall_heat 0"
assert_line "$log" "mitigated true"
assert_line "$log" "wall_damage_prevented true"
assert_line "$log" "rewind_max_delta 0"
assert_line "$log" "recovered 1"
echo "PASS runaway-electron Alfven mitigation: drop=144 wall_heat=0 wall_damage_prevented=true"
ane_parity re examples/runaway_alfven_data.txt examples/runaway_alfven_step_vm.cy 0
verilog_kernel src/runaway_alfven.cy step examples/runaway_alfven_step.vec examples/runaway_alfven_step_vm.cy runaway_alfven
echo "== prove_re_mitigation PASS =="
