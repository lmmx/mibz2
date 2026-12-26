#!/usr/bin/env bash
# bench-ten-worker-memory-traffic-i9 (PREDICTIONS.md, frozen before this recipe ran): the tape kept apart
# from the shared buffers (a2.patch) against the master it applies to, timed in both code layouts, and
# the memory-controller traffic of both and of the v0.5.38 tag. Research only: it changes nothing in src/.
#
#   run.sh            the full run on the i9 (about 65 minutes)
#   run.sh validate   builds, scorer and protocol tests; no timing is read
set -euo pipefail

mode=${1:-run}
here=$(cd "$(dirname "$0")" && pwd)
export RUSTUP_TOOLCHAIN=1.99.1
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
BASE=a60552acc7deef25c68515f50932acc87cb3634f    # master after the 0.5.38 release (it has #4027, 0.5.38 has not)
RELEASE=d89d109f5d5f2458df3f8b4fb45db764ed0a9d83 # the tag v0.5.38
PATCH_SHA=0cae03152ac05f14e5143f1449e204dcdedd66347b868d9f77c533fbf8395acb
A2_SRC=cee5b79c9cf2a47cbacf9728be7c3ff7b1f7d9cfcdc397b97e0e6f91a5ea8b28 # of src/ with a2.patch applied, the same as in the production change
JCC32="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
W=$PWD/target/ten-worker-memory-traffic
mkdir -p "$W"

for t in python3 cargo tar git objdump; do
  command -v "$t" > /dev/null || { echo "$t is not installed"; exit 1; }
done
[ "$(sha256sum "$here/a2.patch" | cut -c1-64)" = "$PATCH_SHA" ] || { echo "a2.patch is not the registered one"; exit 1; }
for p in $BASE $RELEASE; do
  git cat-file -e "$p^{commit}" 2> /dev/null || git fetch -q --no-tags --depth=1 origin "$p"
done

stamp=$(cat "$here/tm_probe.rs" "$here/a2.patch" | sha256sum | cut -c1-12)
stage() { # NAME PIN [PATCH]
  local d=$W/src-$1-$stamp
  [ ! -e "$d/.staged" ] || return 0
  rm -rf "$d"
  mkdir "$d"
  git archive "$2" | tar -x -C "$d"
  if [ -n "${3:-}" ]; then
    # its own repository, so that `git apply` takes these paths and no others
    git -C "$d" init -q
    git -C "$d" apply "$3"
    [ "$(cd "$d" && find src -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-64)" = "$A2_SRC" ] || { echo "src/ with a2.patch is not the registered tree"; exit 1; }
  fi
  cp "$here/tm_probe.rs" "$d/examples/"
  touch "$d/.staged"
}
build() { # NAME LAYOUT
  local flags=""
  [ "$2" = default ] || flags=$JCC32
  RUSTFLAGS=$flags cargo build -q --locked --release --manifest-path "$W/src-$1-$stamp/Cargo.toml" \
    --target-dir "$W/build-$1-$2-$stamp" --example tm_probe > "$W/build-$1-$2.log" 2>&1 ||
    { tail -20 "$W/build-$1-$2.log"; exit 1; }
}
exe() { echo "$W/build-$1-$2-$stamp/release/examples/tm_probe"; }

stage base $BASE
stage A2 $BASE "$here/a2.patch"
stage v0.5.38 $RELEASE
for l in default jcc32; do
  build base $l
  build A2 $l
done
build v0.5.38 default
python3 -I - "$W/bins.json" "$(exe base default)" "$(exe A2 default)" "$(exe v0.5.38 default)" "$(exe base jcc32)" "$(exe A2 jcc32)" << 'PY'
import json, sys
names = ["default/base", "default/A2", "default/v0.5.38", "jcc32/base", "jcc32/A2"]
json.dump(dict(zip(names, sys.argv[2:], strict=True)), open(sys.argv[1], "w"), indent=1)
PY
machine_code() {
  for l in default jcc32; do
    echo "== $l"
    python3 -B -I "$here/machine_code.py" "$(exe base $l)" "$(exe A2 $l)"
  done
}

if [ "$mode" = validate ]; then
  python3 -B -I "$here/score.py" --selftest
  machine_code
  python3 -B -I "$here/test_run.py" "$W/bins.json" research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
  echo "validate-bench-ten-worker-memory-traffic-i9: builds, machine code, runner and scorer valid"
  exit 0
fi
[ "$mode" = run ] || { echo "usage: run.sh [validate]"; exit 2; }

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
avail=$(awk '/MemAvailable/ {print $2}' /proc/meminfo)
[ "$avail" -ge 8000000 ] || { echo "MemAvailable $avail kB: the 2.67 GB output needs 8 GB free"; exit 1; }
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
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
printf 'base %s\nA2 %s + a2.patch %s\nv0.5.38 %s\n' $BASE $BASE $PATCH_SHA $RELEASE | tee "$O/pins.txt"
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
sha256sum "$(exe base default)" "$(exe A2 default)" "$(exe v0.5.38 default)" "$(exe base jcc32)" "$(exe A2 jcc32)" | tee "$O/binaries.sha256"
machine_code | tee "$O/machine-code.txt"

# Refused here, nothing has been measured: the instruments, the CPUs and the huge-page state.
python3 -B -I "$here/tm_run.py" probe | tee "$O/probe.json"
python3 -B -I - "$here" "$O/probe.json" << 'PY'
import json, sys
sys.path.insert(0, sys.argv[1])
import plan, tm_run
p, m = json.load(open(sys.argv[2])), tm_run.machine()
print(m)
bad = [g for g in plan.COUNT_GROUPS if not p["groups"].get(g)] + ([] if p["imc"] else ["uncore_imc"])
if bad: sys.exit(f"perf cannot count {bad}")
if m["cpus"] < 20: sys.exit(f"{m['cpus']} CPUs allowed, not 20")
if m["anon_huge_kb"] != 0: sys.exit(f"machine AnonHugePages is {m['anon_huge_kb']} kB, not 0")
if "[always]" in m["thp"]: sys.exit("transparent huge pages are always on")
PY

C=$W/corpora
mkdir -p "$C"
if ! (cd "$C" && sha256sum --quiet -c "$here/corpora.sha256") 2> /dev/null; then
  B=$W/tools-$stamp
  cargo build -q --locked --release --manifest-path "$W/src-base-$stamp/Cargo.toml" --target-dir "$B" --example ab --example windows --example cut
  dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  if [ "$(ls "$dir"/*.bin 2> /dev/null | wc -l)" = 0 ]; then
    git fetch -q origin bench-data:refs/remotes/origin/bench-data && git archive origin/bench-data "$dir" | tar -x || true
  fi
  python3 bench/wikidata.py fetch bench/wikidata.json "$dir" > /dev/null
  python3 bench/wikidata.py build bench/wikidata.json "$dir" "$B/release/examples/windows" "$C/wikidata.bz2" > "$O/windows.txt"
  cat "$C"/wikidata.bz2 "$C"/wikidata.bz2 "$C"/wikidata.bz2 "$C"/wikidata.bz2 > "$C/wikidata-x4.bz2"
  ddir=$(python3 -c 'import json; print(json.load(open("bench/wikidata-distinct.json"))["chunks_dir"])')
  python3 bench/wikidata_distinct.py fetch bench/wikidata-distinct.json "$ddir" | tee "$O/distinct-source.txt"
  python3 bench/wikidata_distinct.py build bench/wikidata-distinct.json "$ddir" "$B/release/examples/cut" "$C/wikidata-distinct.bz2"
  "$B/release/examples/ab" gen "$C" 16 > "$O/gen.txt"
fi
(cd "$C" && sha256sum -c "$here/corpora.sha256") | tee "$O/inputs.txt"
python3 -I - "$C" "$O/corpora.json" << 'PY'
import json, sys
names = {"x4": "wikidata-x4", "x1": "wikidata", "distinct": "wikidata-distinct"} | {c: c for c in ("text", "random", "records", "runs", "pattern")}
json.dump({k: f"{sys.argv[1]}/{v}.bz2" for k, v in names.items()}, open(sys.argv[2], "w"), indent=1)
PY

date -u +%FT%TZ | tee "$O/started.txt"
python3 -B -I "$here/tm_run.py" run --out "$O/counts.jsonl" --bins "$W/bins.json" --corpora "$O/corpora.json"
date -u +%FT%TZ | tee "$O/finished.txt"
python3 -B -I "$here/score.py" "$O/counts.jsonl" | tee "$O/score.txt"
