#!/usr/bin/env bash
# Exploratory, once per registered pin. See ../PRESSURE.md.
set -euo pipefail
export RUSTUP_TOOLCHAIN=1.99.1
here=$(dirname "$(realpath "$0")")
work=$PWD/target/fallback-laps-i9
mkdir -p "$work"
stamp=$(date -u +%Y%m%dT%H%M%SZ)
out=$work/run-$stamp
mkdir "$out"
exec 3>&1 4>&2
exec > >(tee -a "$out/console.log") 2>&1
logger=$!
finish() {
  rc=$?
  [ -s "$out/outcome.txt" ] || echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$out" || rc=1
  exit "$rc"
}
trap finish EXIT
git rev-parse HEAD | tee "$out/commit.txt"
test -z "$(git status --porcelain --untracked-files=no)"
{ lscpu; lscpu -e; grep Cpus_allowed_list /proc/self/status; uptime; getconf CLK_TCK; } > "$out/machine.txt"
grep -iq 'i9-10900K' "$out/machine.txt"
{ rustc -vV; cargo -V; } > "$out/toolchain.txt"
python3 -u "$here/pressure.py" run "$work/scratch-$stamp" "$out"
python3 "$here/../report.py" "$out/workers.tsv" | tee "$out/outcome.txt"
