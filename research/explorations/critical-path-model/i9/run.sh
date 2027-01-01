#!/usr/bin/env bash
# The critical-path run on the i9 (../README.md). One attempt, one new directory, one bundle.
# It changes no setting of the machine's and decides nothing in production.
set -euo pipefail
cd "$(dirname "$0")/../../../.."
tag=v0.5.42
git fetch -q --no-tags origin "+refs/tags/$tag:refs/tags/$tag"
O=$PWD/target/critical-path/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir -p "$(dirname "$O")"
mkdir "$O"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
tee_pid=$!
echo "bench-critical-path-i9: $tag"
git rev-parse HEAD > "$O/commit.txt"
lscpu > "$O/lscpu.txt"
cp research/explorations/critical-path-model/frozen.json "$O/"
status=0
python3 -B research/explorations/critical-path-model/i9/critical_path.py --out "$O" || status=$?
[ -f "$O/outcome.txt" ] || echo "VOID: the run stopped before its verdict (console.log)" > "$O/outcome.txt"
rm -f "$O/perf.data"
cat "$O/outcome.txt"
exec 1>&3 2>&4
wait "$tee_pid" || true
bash bench/bundle.sh "$O"
exit "$status"
