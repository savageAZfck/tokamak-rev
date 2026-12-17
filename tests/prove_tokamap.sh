#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_tokamap =="
check_kernel src/tokamap_symplectic.cy "$ART/logs/tk_check.log"
revcheck_kernel src/tokamap_symplectic.cy "$ART/logs/tk_revcheck.log"
rev_emit_kernel src/tokamap_symplectic.cy tokamap_symplectic
run_kernel src/tokamap_symplectic.cy "$ART/logs/tk_run.log"
log="$ART/logs/tk_run.log"
assert_line "$log" "chaos_onset_tick 1"
assert_line "$log" "chaos_onset_detected true"
assert_line "$log" "barrier_broken true"
assert_line "$log" "rewind_max_delta 0"
assert_line "$log" "field_line_recovered 1"
echo "PASS Tokamap symplectic chaos tracker: chaos_onset_tick=1 barrier_broken=true rewind max|Δ|=0"
ane_parity tk examples/tokamap_symplectic_data.txt examples/tokamap_symplectic_step_vm.cy 0
verilog_kernel src/tokamap_symplectic.cy step examples/tokamap_symplectic_step.vec examples/tokamap_symplectic_step_vm.cy tokamap_symplectic
echo "== prove_tokamap PASS =="
