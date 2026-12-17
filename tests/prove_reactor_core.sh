#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_reactor_core =="
check_kernel src/reactor_core.cy "$ART/logs/rc_check.log"
revcheck_kernel src/reactor_core.cy "$ART/logs/rc_revcheck.log"
rev_emit_kernel src/reactor_core.cy reactor_core
run_kernel src/reactor_core.cy "$ART/logs/rc_run.log"
log="$ART/logs/rc_run.log"
assert_line "$log" "reactor_fields 235"
assert_line "$log" "reactor_ticks 8"
assert_line "$log" "layer_order gs->tokamap->vde->mhd_rmp+re"
assert_line "$log" "vde_vertical_hold true"
assert_line "$log" "mhd_helicity_balanced 1"
assert_line "$log" "mhd_div_b_max 0"
assert_line "$log" "re_wall_heat 0"
assert_line "$log" "rewind_max_delta 0"
assert_line "$log" "recovered 1"
assert_line "$log" "uncall_rewind 1"
echo "PASS reactor core: 235 lanes, GS->Tokamap->VDE->MHD_RMP+RE, rewind max|Δ|=0"
ane_parity reactor examples/reactor_core_data.txt examples/reactor_core_reactor_tick_vm.cy 0
verilog_kernel src/reactor_core.cy reactor_tick examples/reactor_core_reactor_tick.vec examples/reactor_core_reactor_tick_vm.cy reactor_core
# UDP hook fail-closed selftest
mkdir -p "$ROOT/build"
if [ ! -x "$ROOT/build/tokamak_udp" ]; then
  rustc -O "$ROOT/tools/tokamak_udp.rs" -o "$ROOT/build/tokamak_udp"
fi
"$ROOT/build/tokamak_udp" selftest > "$ART/logs/udp.log" 2>&1 || fail "UDP selftest failed"
ulog="$ART/logs/udp.log"
assert_line "$ulog" "frame_len 148"
assert_line "$ulog" "ring_cap 64"
assert_line "$ulog" "token 0x544B4D48"
assert_line "$ulog" "crc_rejected 1"
assert_line "$ulog" "token_rejected 1"
assert_line "$ulog" "replay_rejected 1"
assert_line "$ulog" "short_rejected 1"
assert_line "$ulog" "bounds_rejected 1"
assert_line "$ulog" "header_rejected 1"
assert_line "$ulog" "rollback_bit_exact 1"
assert_line "$ulog" "result ok"
echo "PASS UDP hook: fixed ring cap=64, spoof/crc/replay/bounds rejected, rollback_bit_exact=1"
need_file demo/tokamak_reactor_showcase.mp4
echo "PASS demo artifact demo/tokamak_reactor_showcase.mp4 bytes=$(wc -c < demo/tokamak_reactor_showcase.mp4 | tr -d ' ')"
echo "== prove_reactor_core PASS =="
