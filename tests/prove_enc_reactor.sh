#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_enc_reactor =="
check_kernel src/enc_reactor.cy "$ART/logs/enc_reactor_check.log"
revcheck_kernel src/enc_reactor.cy "$ART/logs/enc_reactor_revcheck.log"
rev_emit_kernel src/enc_reactor.cy enc_reactor
run_kernel src/enc_reactor.cy "$ART/logs/enc_reactor_run.log"
log="$ART/logs/enc_reactor_run.log"
assert_line "$log" "enc_reactor_fields 16"
assert_line "$log" "enc_rev_functions 2"
assert_line "$log" "enc_tearing_mode m2n1"
assert_line "$log" "enc_geometry_axis 1316"
assert_line "$log" "enc_q95 4"
assert_line "$log" "enc_phase_m2n1 16"
assert_line "$log" "enc_rmp_coil 53"
assert_line "$log" "enc_island_amp 25"
assert_line "$log" "enc_stability_margin 245"
assert_line "$log" "blind_operator_stability 1"
assert_line "$log" "dp_release_epsilon 0.5"
assert_line "$log" "dp_budget_epsilon 2.0"
assert_line "$log" "dp_releases 3"
assert_line "$log" "dp_audit 2"
assert_line "$log" "rewind_max_delta 0"
assert_line "$log" "recovered 1"
assert_line "$log" "uncall_rewind 1"
echo "PASS blind reactor: 16 encrypted fields, blind_operator_stability=1, DP releases=3 budget ε=2 rewind max|Δ|=0"

# Yao garbled circuit evaluation of phase_detect and rmp_feedback
"$COYOTE" enc_rev src/enc_reactor.cy > "$ART/logs/enc_reactor_enc_rev.log" 2>&1 || fail "enc_rev failed"
elog="$ART/logs/enc_reactor_enc_rev.log"
assert_has "$elog" "✓ phase_detect"
assert_has "$elog" "✓ rmp_feedback"
assert_line "$elog" "✓ pass — encrypted forward and backward evaluation hold"
[ "$(grep -c 'faithful=true inverse_labels=true' "$elog")" = "2" ] || fail "enc_rev faithful/inverse_labels count != 2"
[ "$(grep -c 'wrong-key probes=[0-9]* collisions=0' "$elog")" = "2" ] || fail "enc_rev zero-collision wrong-key probe count != 2"
if grep -Eq 'collisions=[1-9]' "$elog"; then fail "enc_rev label collision detected"; fi
gates_line="$(grep -oE '[0-9]+ gates' "$elog" | tr '\n' ' ' | sed 's/ $//')"
echo "PASS enc_rev garbled circuits: phase_detect + rmp_feedback faithful=true inverse_labels=true wrong-key collisions=0 gates=[$gates_line]"

# Differential privacy budget enforcement: in-budget pass + fail-closed over-budget
"$COYOTE" dp src/enc_reactor.cy > "$ART/logs/enc_reactor_dp.log" 2>&1 || fail "dp failed for enc_reactor.cy"
dlog="$ART/logs/enc_reactor_dp.log"
assert_has "$dlog" "stability_release randomized_response ε=0.5"
assert_has "$dlog" "composed ε=1.500000 δ=0.000e0 via sequential · budget ε=2"
assert_line "$dlog" "✓ pass — the serving schedule is within the declared privacy budget"
if grep -Fq "privacy budget violated" "$dlog"; then fail "in-budget dp reported violation"; fi
sed 's/budget epsilon=2.0/budget epsilon=1.0/' src/enc_reactor.cy > "$ART/logs/enc_over_budget.cy"
set +e
"$COYOTE" dp "$ART/logs/enc_over_budget.cy" > "$ART/logs/enc_over_budget_dp.log" 2>&1
over_rc=$?
set -e
[ "$over_rc" -ne 0 ] || fail "over-budget dp did not fail closed"
assert_has "$ART/logs/enc_over_budget_dp.log" "privacy budget violated"
echo "PASS differential privacy: composed ε=1.5 δ=0 ≤ budget ε=2/δ=1e-9; over-budget ε=1 fails closed (rc=$over_rc)"

ane_parity enc_reactor examples/enc_reactor_data.txt examples/enc_reactor_phase_detect_vm.cy 0
verilog_kernel src/enc_reactor.cy phase_detect examples/enc_reactor_phase_detect.vec examples/enc_reactor_phase_detect_vm.cy enc_reactor
echo "== prove_enc_reactor PASS =="
