#!/usr/bin/env bash
# The cache-or-traffic run on the i9 (README.md). One attempt, one new directory, one bundle.
# It changes no setting of the machine's and decides nothing in production.
set -euo pipefail
cd "$(dirname "$0")/../../.."
git fetch -q --no-tags origin 139e39d32f452fc86df4fcc0b93f2b9b2301da32
O=$PWD/target/cache-or-traffic/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir -p "$(dirname "$O")"
mkdir "$O"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
tee_pid=$!
echo "bench-cache-or-traffic-i9"
git rev-parse HEAD > "$O/commit.txt"
lscpu > "$O/lscpu.txt"
cp research/explorations/cache-or-traffic/plan.json "$O/"
status=0
python3 -B research/explorations/cache-or-traffic/run.py --out "$O" || status=$?
[ -f "$O/outcome.txt" ] || echo "VOID: the run stopped before its verdict (console.log)" > "$O/outcome.txt"
cat "$O/outcome.txt"
exec 1>&3 2>&4
wait "$tee_pid" || true
bash bench/bundle.sh "$O"
exit "$status"
