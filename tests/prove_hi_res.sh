#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_hi_res =="
# 32x32 Grad-Shafranov (1024 cells): check, exact rewind, zero garbage/landauer
check_kernel src/gs_32x32.cy "$ART/logs/gs32_check.log"
revcheck_kernel src/gs_32x32.cy "$ART/logs/gs32_revcheck.log"
rev_emit_kernel src/gs_32x32.cy gs_32x32
run_kernel src/gs_32x32.cy "$ART/logs/gs32_run.log"
log="$ART/logs/gs32_run.log"
assert_line "$log" "gs_grid 32x32"
assert_line "$log" "gs_cells 1024"
assert_line "$log" "gs_fixed_point_iters 12"
assert_line "$log" "magnetic_axis_index 433"
assert_line "$log" "magnetic_axis_r 13"
assert_line "$log" "magnetic_axis_c 17"
assert_line "$log" "xpoint_separatrix_index 912"
assert_line "$log" "xpoint_r 28"
assert_line "$log" "xpoint_c 16"
assert_line "$log" "separatrix_flux -12"
assert_line "$log" "separatrix_cells 3"
assert_line "$log" "separatrix_rmin 27"
assert_line "$log" "separatrix_rmax 30"
assert_line "$log" "separatrix_cmin 14"
assert_line "$log" "separatrix_cmax 17"
assert_line "$log" "q95 83"
assert_line "$log" "flux_map_mean 105"
assert_line "$log" "rewind_max_delta 0"
assert_line "$log" "recovered 1"
q95="$(awk '/^q95 /{print $2}' "$log")"
sep="$(awk '/^separatrix_cells /{print $2}' "$log")"
echo "PASS Grad-Shafranov 32x32 cells=1024 axis=433 xpoint=912 separatrix_cells=$sep q95=$q95 rewind max|Δ|=0"
ane_parity gs32 examples/gs_32x32_data.txt examples/gs_32x32_step_vm.cy 250
gs32_log="$ART/ane/gs32.log"
gs32_us="$(awk '/^latency_us /{print $2}' "$gs32_log")"
grep -q '^hwx_bytes [1-9]' "$gs32_log" || fail "no hwx emitted for gs32"
awk -v v="$gs32_us" 'BEGIN{exit !(v < 250.0)}' || fail "GS32 ANE latency $gs32_us >= 250 us"
echo "PASS GS32 ANE single reconstruction latency ${gs32_us} us < 250 us (1024 cells via mil_infer)"
verilog_kernel src/gs_32x32.cy step examples/gs_32x32_step.vec examples/gs_32x32_step_vm.cy gs_32x32

# 8x16x32 distributed 3D MHD (4096 cells) over two meshnode shards
check_kernel src/mhd_mesh_4096.cy "$ART/logs/mhd4096_check.log"
revcheck_kernel src/mhd_mesh_4096.cy "$ART/logs/mhd4096_revcheck.log"
rev_emit_kernel src/mhd_mesh_4096.cy mhd_mesh_4096
run_kernel src/mhd_mesh_4096.cy "$ART/logs/mhd4096_run.log"
mlog="$ART/logs/mhd4096_run.log"
assert_line "$mlog" "mesh_cells 4096"
assert_line "$mlog" "mesh_lattice 8x16x32"
assert_line "$mlog" "meshnode_shards 2"
assert_line "$mlog" "shard_a_cells 2048"
assert_line "$mlog" "shard_b_cells 2048"
assert_line "$mlog" "boundary_plane_cells 512"
assert_line "$mlog" "seam_flux_max_delta 0"
assert_line "$mlog" "boundary_flux_continuity true"
assert_line "$mlog" "div_b_max 0"
assert_line "$mlog" "witness_protocol mutual_sha256"
assert_line "$mlog" "rewind_max_delta 0"
assert_line "$mlog" "recovered 1"
assert_line "$mlog" "uncall_rewind 1"
[ "$(grep -c '^state_a ' "$mlog")" = "2048" ] || fail "shard_a state count != 2048"
[ "$(grep -c '^state_b ' "$mlog")" = "2048" ] || fail "shard_b state count != 2048"
echo "PASS MHD 8x16x32 cells=4096 shards=2 seam_cells=512 seam_delta=0 div_b=0 rewind max|Δ|=0"
if [ ! -x "$ROOT/build/mesh_witness" ]; then
  rustc -O "$ROOT/tools/mesh_witness.rs" -o "$ROOT/build/mesh_witness"
fi
"$ROOT/build/mesh_witness" "$mlog" > "$ART/logs/mhd4096_witness.log" 2>&1 || fail "mesh_witness failed"
wlog="$ART/logs/mhd4096_witness.log"
assert_line "$wlog" "witness_cells 4096"
assert_line "$wlog" "seam_pairs 512"
assert_line "$wlog" "seam_continuity_max_delta 0"
assert_line "$wlog" "mutual_witness 1"
assert_line "$wlog" "mutual_witness_verified 1"
assert_line "$wlog" "single_bit_tamper_detected 1"
assert_line "$wlog" "result ok"
for key in witness_a_sha256 witness_b_sha256 mutual_transcript_sha256 mutual_attest_a_sha256 mutual_attest_b_sha256; do
  grep -Eq "^${key} [0-9a-f]{64}$" "$wlog" || fail "missing/bad $key in mesh witness log"
done
echo "PASS MHD mutual cryptographic witnessing: SHA-256 shard witnesses, seam pairs=512, single-bit tamper detected"
ane_parity mhd_a examples/mhd_mesh_4096_shard_a_data.txt examples/mhd_mesh_4096_shard_a_step_vm.cy 0
ane_parity mhd_b examples/mhd_mesh_4096_shard_b_data.txt examples/mhd_mesh_4096_shard_b_step_vm.cy 0
verilog_kernel src/mhd_mesh_4096.cy shard_a_step examples/mhd_mesh_4096_shard_a_step.vec examples/mhd_mesh_4096_shard_a_step_vm.cy mhd_mesh_4096_a
verilog_kernel src/mhd_mesh_4096.cy shard_b_step examples/mhd_mesh_4096_shard_b_step.vec examples/mhd_mesh_4096_shard_b_step_vm.cy mhd_mesh_4096_b
echo "== prove_hi_res PASS =="
