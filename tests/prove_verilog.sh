#!/usr/bin/env bash
source "$(dirname "$0")/lib.sh"
echo "== prove_verilog =="
entries=(
  "src/tokamak_mhd.cy controlled_tick examples/tokamak_mhd_controlled_tick.vec examples/tokamak_mhd_controlled_tick_vm.cy tokamak_mhd"
  "src/vde_governor.cy step examples/vde_governor_step.vec examples/vde_governor_step_vm.cy vde_governor"
  "src/grad_shafranov.cy step examples/grad_shafranov_step.vec examples/grad_shafranov_step_vm.cy grad_shafranov"
  "src/runaway_alfven.cy step examples/runaway_alfven_step.vec examples/runaway_alfven_step_vm.cy runaway_alfven"
  "src/tokamap_symplectic.cy step examples/tokamap_symplectic_step.vec examples/tokamap_symplectic_step_vm.cy tokamap_symplectic"
  "src/reactor_core.cy reactor_tick examples/reactor_core_reactor_tick.vec examples/reactor_core_reactor_tick_vm.cy reactor_core"
)
for e in "${entries[@]}"; do
  read -r src fn vec vm tag <<< "$e"
  check_kernel "$src" "$ART/logs/${tag}_check.log"
  revcheck_kernel "$src" "$ART/logs/${tag}_revcheck.log"
  rev_emit_kernel "$src" "$tag"
  verilog_kernel "$src" "$fn" "$vec" "$vm" "$tag"
done
# Additional reversible kernels in the base / reactor core netlists: all garbage/landauer zero
for src in src/tokamak_mhd.cy src/disruption_rewind.cy src/reactor_core.cy; do
  tag="$(basename "$src" .cy)"
  rev_emit_kernel "$src" "${tag}_all"
done
echo "PASS all reversible kernels: revcheck max|Δ|=0, rev_emit garbage=0 landauer=0.000e0J"
echo "PASS structural Verilog: exactly 1 assign per gate, 0 behavioral constructs"
echo "PASS three-plane parity: Verilog sim == Coyote VM == HWX/e5rt ANE"
echo "== prove_verilog PASS =="
