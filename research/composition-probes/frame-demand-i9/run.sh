#!/usr/bin/env bash
# bench-frame-demand-i9 (REGISTRATION.md, frozen before this recipe ran): master, the shared 2 KiB frame
# pool (frames.patch) and the smaller lazy-page change of #3987 (lazy-pages.patch) on one fresh public
# decode_parallel. The memory controller and the page faults are read first, and unless the pool reads
# at least 90 MB less nothing is timed. Research only: it changes nothing in src/.
#
#   run.sh            the full run on the i9 (about 20 minutes, or 5 if the gate stops it)
#   run.sh validate   builds, inputs, scorer and protocol tests; no timing is read. Where there is no
#                     corpora/wikidata.bz2 it says so and tests the protocol without x4 and x1
set -euo pipefail

mode=${1:-run}
here=$(cd "$(dirname "$0")" && pwd)
export RUSTUP_TOOLCHAIN=1.99.1
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
BASE=b1ae85b5fc506e857441ca9871f6a59bf9b482ae
JCC32="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
ARMS="base lazy-pages frames"
declare -A PATCH=(
  [lazy-pages]=c062acffd75f97924a4c6441750603c4ad7ae34dee183780c7d1cfbcb95acf76
  [frames]=4ae19c92404f8d9482bccdd4dfe3ec8951e728dab002517f3fca83657ec06fbe
)
declare -A SRC=( # of every file of src/ in the arm (`src_digest`)
  [base]=fbc167b08b1ccb0923713045da2cb220d53f5eaab6dac09837f378f955aaab2f
  [lazy-pages]=fcbfb1cc5f5f67cf495432dd5fd63e555b1ea708496ad69c92307bea8c014b45
  [frames]=ede5835386240eae2fac2e760a6f406c48bc29f83829e8804be06252717fc19b
)
W=$PWD/target/frame-demand-i9
mkdir -p "$W"

for t in python3 cargo rustc tar git objdump; do
  command -v "$t" > /dev/null || { echo "$t is not installed"; exit 1; }
done
[ "$(rustc -V)" = "rustc 1.99.1 (58cf8f9c3 2026-10-13)" ] || { echo "not the registered compiler: $(rustc -V)"; exit 1; }
grep -q "^BASE_PIN = \"$BASE\"" "$here/plan.py" || { echo "plan.py names another base"; exit 1; }
for a in lazy-pages frames; do
  [ "$(sha256sum "$here/$a.patch" | cut -c1-64)" = "${PATCH[$a]}" ] || { echo "$a.patch is not the registered one"; exit 1; }
done
git cat-file -e "$BASE^{commit}" 2> /dev/null || git fetch -q --no-tags --depth=1 origin "$BASE"

src_digest() { (cd "$1" && find src -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-64); }
stamp=$(cat "$here/fp_probe.rs" "$here/lazy-pages.patch" "$here/frames.patch" | sha256sum | cut -c1-12)
stage() { # ARM
  local d=$W/src-$1-$stamp
  if [ ! -e "$d/.staged" ]; then
    rm -rf "$d"
    mkdir "$d"
    git archive "$BASE" | tar -x -C "$d"
    if [ "$1" != base ]; then
      # its own repository, so that `git apply` takes these paths and no others
      git -C "$d" init -q
      git -C "$d" apply "$here/$1.patch"
    fi
    cp "$here/fp_probe.rs" "$d/examples/"
    touch "$d/.staged"
  fi
  [ "$(src_digest "$d")" = "${SRC[$1]}" ] || { echo "src/ of $1 is not the registered tree"; exit 1; }
}
build() { # ARM LAYOUT
  local flags=""
  [ "$2" = default ] || flags=$JCC32
  RUSTFLAGS=$flags cargo build -q --locked --release --manifest-path "$W/src-$1-$stamp/Cargo.toml" \
    --target-dir "$W/build-$1-$2-$stamp" --example fp_probe > "$W/build-$1-$2.log" 2>&1 ||
    { tail -20 "$W/build-$1-$2.log"; exit 1; }
}
exe() { echo "$W/build-$1-$2-$stamp/release/examples/fp_probe"; }

for a in $ARMS; do
  stage "$a"
  for l in default jcc32; do build "$a" "$l"; done
done
for l in default jcc32; do
  for a in $ARMS; do printf '%s/%s\t%s\n' "$l" "$a" "$(exe "$a" "$l")"; done
done | python3 -I -c '
import json, sys
json.dump(dict(x.rstrip("\n").split("\t") for x in sys.stdin), open(sys.argv[1], "w"), indent=1)' "$W/bins.json"
machine_code() {
  for l in default jcc32; do
    echo "== $l: $ARMS"
    python3 -B -I "$here/machine_code.py" $(for a in $ARMS; do exe "$a" "$l"; done)
  done
}
mkdir -p "$W/inputs"

if [ "$mode" = validate ]; then
  python3 -B -I "$here/score.py" --selftest
  machine_code
  python3 -B -I "$here/inputs.py" "$W/inputs" "$W/files.json" --without-corpus
  python3 -B -I "$here/test_run.py" "$W/bins.json" "$W/files.json"
  echo "validate-bench-frame-demand-i9: builds, machine code, inputs, outputs, runner and scorer valid"
  exit 0
fi
[ "$mode" = run ] || { echo "usage: run.sh [validate]"; exit 2; }

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
avail=$(awk '/MemAvailable/ {print $2}' /proc/meminfo)
[ "$avail" -ge 4000000 ] || { echo "MemAvailable $avail kB: a decode of x4 needs 4 GB free"; exit 1; }
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
echo "no verdict: the run did not reach its scorer" > "$O/outcome.txt"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
finish() {
  rc=$?
  exec 1>&3 2>&4
  wait 2> /dev/null || true
  cp "$W"/build-*.log "$W/bins.json" "$O/" 2> /dev/null || true
  bash bench/bundle.sh "$O" || true
  exit "$rc"
}
trap finish EXIT

git rev-parse HEAD | tee "$O/commit.txt"
for a in $ARMS; do echo "$a: $BASE + patch ${PATCH[$a]:-none}, src ${SRC[$a]}"; done | tee "$O/pins.txt"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"
{
  uname -r
  grep -m1 'model name' /proc/cpuinfo
  echo "perf_event_paranoid: $(cat /proc/sys/kernel/perf_event_paranoid)"
  echo "governor: $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor 2> /dev/null)"
  echo "no_turbo: $(cat /sys/devices/system/cpu/intel_pstate/no_turbo 2> /dev/null)"
  echo "thp: $(cat /sys/kernel/mm/transparent_hugepage/enabled)"
  grep -E 'MemTotal|MemAvailable|AnonHugePages' /proc/meminfo
  echo "loadavg: $(cat /proc/loadavg)"
  perf --version
  lscpu
} | tee "$O/machine.txt"
for l in default jcc32; do for a in $ARMS; do sha256sum "$(exe "$a" "$l")"; done; done | tee "$O/binaries.sha256"
machine_code | tee "$O/machine-code.txt"

# Refused here, nothing has been measured: the instruments, the CPUs and the huge-page state.
python3 -B -I "$here/fp_run.py" machine | tee "$O/machine.json"
python3 -I - "$O/machine.json" << 'PY'
import json, sys
m = json.load(open(sys.argv[1]))
if "i9-10900K" not in (m["cpu"] or ""): sys.exit(f"this is a {m['cpu']}, not the i9-10900K")
if m["imc"] is not True: sys.exit("perf cannot count the memory controller")
if m["cpus"] != 20: sys.exit(f"{m['cpus']} CPUs allowed, not 20")
if m["anon_huge_kb"] != 0: sys.exit(f"machine AnonHugePages is {m['anon_huge_kb']} kB, not 0")
if "[always]" in m["thp"]: sys.exit("transparent huge pages are always on")
PY
python3 -B -I "$here/inputs.py" "$W/inputs" "$O/files.json" | tee "$O/inputs.txt"

date -u +%FT%TZ | tee "$O/started.txt"
python3 -B -I "$here/fp_run.py" run --out "$O/runs.jsonl" --bins "$W/bins.json" --files "$O/files.json" | tee "$O/gate.json"
date -u +%FT%TZ | tee "$O/finished.txt"
python3 -B -I "$here/score.py" "$O/runs.jsonl" > "$O/score.json"
python3 -I -c '
import json, sys
s = json.load(open(sys.argv[1]))
print(s["verdict"] + (": " + "; ".join(s["reasons"][:3]) if s["verdict"] == "INVALID" else ""))' "$O/score.json" > "$O/outcome.txt"
cat "$O/score.json" "$O/outcome.txt"
