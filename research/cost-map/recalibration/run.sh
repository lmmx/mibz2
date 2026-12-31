#!/usr/bin/env bash
# The physical recalibration of the performance model on the i9 (README.md): run.sh TARGET REFERENCE MODES
# One attempt, one new directory, one bundle. It changes no setting of the machine's.
set -euo pipefail
cd "$(dirname "$0")/../../.."
target=$1 reference=$2 modes=$3
git fetch -q --no-tags origin "+refs/tags/$target:refs/tags/$target" "+refs/tags/$reference:refs/tags/$reference"
O=$PWD/target/recalibrate-model/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir -p "$(dirname "$O")"
mkdir "$O"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
tee_pid=$!
echo "bench-recalibrate-model-i9: $target, reference $reference, modes $modes"
git rev-parse HEAD > "$O/commit.txt"
lscpu > "$O/lscpu.txt"
status=0
python3 research/cost-map/recalibration/measure.py "$target" "$reference" "$modes" --out "$O" || status=$?
[ -f "$O/outcome.txt" ] || echo "VOID: the run stopped before its verdict (console.log)" > "$O/outcome.txt"
rm -f "$O/perf.data"
cat "$O/outcome.txt"
exec 1>&3 2>&4
wait "$tee_pid" || true
bash bench/bundle.sh "$O"
exit "$status"
