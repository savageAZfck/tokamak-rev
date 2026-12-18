#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_coil_revtrain =="
check_kernel src/coil_revtrain.cy "$ART/logs/coil_check.log"
revcheck_kernel src/coil_revtrain.cy "$ART/logs/coil_revcheck.log"
rev_emit_kernel src/coil_revtrain.cy coil_revtrain
run_kernel src/coil_revtrain.cy "$ART/logs/coil_run.log"
log="$ART/logs/coil_run.log"
assert_line "$log" "coil_fields 20"
assert_line "$log" "rmp_coils 8"
assert_line "$log" "vde_coils 8"
assert_line "$log" "response_entries 16"
assert_line "$log" "constant_state_bytes 4194304"
assert_line "$log" "wall_resistivity_initial 0"
assert_line "$log" "wall_resistivity_final 64"
assert_line "$log" "birth_gain_rmp0 1200"
assert_line "$log" "adapted_gain_rmp0 -880"
assert_line "$log" "adapted_gain_vde7 -547"
assert_line "$log" "margin_birth 200"
assert_line "$log" "margin_adapted -120"
assert_line "$log" "test_disturbance 5"
assert_line "$log" "stability_margin_degraded true"
assert_line "$log" "unlearn_steps 64"
assert_line "$log" "unlearn_max_delta 0"
assert_line "$log" "birth_gains_restored 1"
assert_line "$log" "margin_restored 200"
assert_line "$log" "unlearned_gain_rmp0 1200"
assert_line "$log" "recovered 1"
[ -s examples/coil_revtrain_constant_state.bin ] || fail "missing constant wall state binary"
[ "$(wc -c < examples/coil_revtrain_constant_state.bin | tr -d ' ')" = "4194304" ] || fail "constant wall state != 4 MiB"
echo "PASS coil_revtrain wall adaptation: wall_r 0->64 gain 1200->-880 margin 200->-120 degraded=true; unlearn 64 steps max|Δ|=0 restored=true"
echo "PASS constant wall state artifact: 4194304 bytes (2097152 fp16 entries)"

"$COYOTE" revtrain src/coil_revtrain.cy --steps 64 --fn wall_adapt --json > "$ART/logs/coil_revtrain.log" 2>&1 || fail "revtrain unlearning failed"
rlog="$ART/logs/coil_revtrain.log"
assert_has "$rlog" '"verdict":"pass"'
assert_has "$rlog" '"max_diff":0.0'
assert_has "$rlog" '"garbage_bits":0'
assert_has "$rlog" '"landauer_floor_joules":0.0'
assert_has "$rlog" '"steps":64'
assert_has "$rlog" '"mode":"revtrain"'
assert_has "$rlog" '"file":"src/coil_revtrain.cy"'
assert_has "$rlog" '"gates":38302'
if grep -Eq '"max_diff": *[1-9]' "$rlog"; then fail "revtrain max_diff nonzero"; fi
if grep -Eq '"garbage_bits": *[1-9]' "$rlog"; then fail "revtrain garbage_bits nonzero"; fi
echo "PASS revtrain exact unlearning: 64 steps max_diff=0.0 garbage_bits=0 landauer_floor_joules=0.0 gates=38302 verdict=pass"

# Bare ANE HWX/e5rt graph with 4 MiB constant wall-impedance state
if [ ! -x "$AT" ]; then fail "missing ANE runner $AT"; fi
rm -rf "$ART/ane/coil_wallcheck_dir"
"$AT" wallcheck examples/coil_revtrain_constant_state.bin "$ART/ane/coil_wallcheck_dir" > "$ART/logs/coil_wallcheck.log" 2>&1 || fail "wallcheck failed"
wlog="$ART/logs/coil_wallcheck.log"
assert_line "$wlog" "wall_state_bytes 4194304"
assert_line "$wlog" "wall_state_entries_fp16 2097152"
assert_line "$wlog" "wall_state_const_loaded 1"
assert_line "$wlog" "ane_execution e5rt"
assert_line "$wlog" "external_model_runtime 0"
assert_line "$wlog" "wired_buffers 1"
assert_line "$wlog" "wall_graph_identity_ok 1"
assert_line "$wlog" "result ok"
grep -q '^hwx_bytes [1-9]' "$wlog" || fail "no hwx emitted for coil wall graph"
[ -s "$ART/ane/coil_wallcheck_dir/coil_wall_state.hwx" ] || fail "missing coil wall hwx"
[ "$(wc -c < "$ART/ane/coil_wallcheck_dir/wall_state.bin" | tr -d ' ')" = "4194304" ] || fail "materialized ANE constant state != 4 MiB"
echo "PASS ANE coil wall graph: hwx/e5rt wired buffers, 4 MiB constant state loaded, identity_ok=1"

ane_parity coil_revtrain examples/coil_revtrain_data.txt examples/coil_revtrain_wall_adapt_vm.cy 0
verilog_kernel src/coil_revtrain.cy wall_adapt examples/coil_revtrain_wall_adapt.vec examples/coil_revtrain_wall_adapt_vm.cy coil_revtrain
echo "== prove_coil_revtrain PASS =="
