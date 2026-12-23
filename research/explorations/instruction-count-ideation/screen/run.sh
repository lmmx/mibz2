#!/usr/bin/env bash
# Screen every idea with the compute projector (research/projectors) on block 85's stage counts.
# IPC 3.0 at the i9 machine's 4.9 GHz, as round 2 screened; every stage compute-bound by
# construction (one placeholder record each), so t_issue is the projector's whole answer.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
proj=${PROJECTORS:-$here/../../../projectors/target/release/projectors}
log=$here/block85-stages.dstl
base=$("$proj" compute --machine i9 --ipc 3.0 "$log" | awk '$1=="t_issue_us"{print $2}')
floor=$(python3 -c "print(0.085*$base)")
printf 'id\tt_issue_us\tdelta_us\tdelta_pct_of_decode\tshare_of_8.5pct_floor\n'
printf 'base\t%s\t0\t0\t0\n' "$base"
grep -v '^#' "$here/ideas.tsv" | while IFS=$'\t' read -r id scales; do
  args=()
  for s in $scales; do args+=(--scale-insns "$s"); done
  t=$("$proj" compute --machine i9 --ipc 3.0 "${args[@]}" "$log" | awk '$1=="t_issue_us"{print $2}')
  python3 -c "b=$base;t=$t;f=$floor;print(f'$id\t{t}\t{t-b:.1f}\t{100*(t-b)/b:.2f}\t{(b-t)/f:.2f}')"
done
