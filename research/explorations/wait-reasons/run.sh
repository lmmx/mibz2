#!/usr/bin/env bash
# The wait-reasons run on the i9 (README.md). One attempt, one new directory, one bundle.
# It changes no setting of the machine's and decides nothing in production.
set -euo pipefail
cd "$(dirname "$0")/../../.."
for c in 139e39d32f452fc86df4fcc0b93f2b9b2301da32 c72a380fc1b729752381177ad07a28d549843c32; do git fetch -q --no-tags origin "$c"; done
O=$PWD/target/wait-reasons/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir -p "$(dirname "$O")"
mkdir "$O"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
tee_pid=$!
echo "bench-wait-reasons-i9"
git rev-parse HEAD > "$O/commit.txt"
lscpu > "$O/lscpu.txt"
cp research/explorations/wait-reasons/plan.json "$O/"
status=0
python3 -B research/explorations/wait-reasons/run.py --out "$O" || status=$?
[ -f "$O/outcome.txt" ] || echo "VOID: the run stopped before its verdict (console.log)" > "$O/outcome.txt"
cat "$O/outcome.txt"
exec 1>&3 2>&4
wait "$tee_pid" || true
bash bench/bundle.sh "$O"
exit "$status"
