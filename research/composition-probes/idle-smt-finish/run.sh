#!/usr/bin/env bash
# The two registered i9 runs of PREDICTIONS.md, frozen before either ran. Research only: nothing in src/ changes.
#
#   run.sh lifecycle            bench-direct-lifecycle-i9: ten workers, a 2 x 2 (about 55 minutes)
#   run.sh smt                  bench-idle-smt-finish-i9: twenty threads on ten cores (about 25 minutes)
#   run.sh GRID validate        builds, scorer and protocol tests; no timing is read
#   run.sh GRID inputs          makes the five generated files as a run does and checks their digests; not part of
#                               `validate`, because CI's tracer cannot tell what `ab gen` reads from git
#   run.sh sources              prints the digest of every arm's src/, as registered in sources.sha256
set -euo pipefail

grid=${1:?lifecycle or smt}
mode=${2:-run}
here=$(cd "$(dirname "$0")" && pwd)
export RUSTUP_TOOLCHAIN=1.99.1
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
PIN=d7c4a0733fdb5ce0b351142e24c10587190ae6ee    # master on 27 December 2026, with #4111
TEXT=88178376434fea67bcdb08db1eecc4f73f2ed1f6   # v0.5.22, whose sources are the text that `ab gen` packs
JCC32="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
patches_of() { # ARM
  case $1 in
    base) ;;
    life) echo life ;;
    t16) echo tile16 ;;
    life_t16) echo life tile16 ;;
    smt) echo smt ;;
    *) echo "no arm $1" >&2; return 1 ;;
  esac
}
case $grid in
  lifecycle) arms="base life t16 life_t16" ;;
  smt) arms="smt" ;;
  sources) arms="base life t16 life_t16 smt" ;;
  *) echo "usage: run.sh lifecycle|smt [validate|inputs], or run.sh sources"; exit 2 ;;
esac

probe_of() { [ "$1" = smt ] && echo smt_finish || echo direct_lifecycle; } # ARM

W=$PWD/target/idle-smt-finish
mkdir -p "$W"
for t in python3 cargo tar git objdump; do
  command -v "$t" > /dev/null || { echo "$t is not installed"; exit 1; }
done
# A commit counts as here only if its files can be read. Only a clone that is shallow already gets a shallow fetch.
have() { git -C "${2:-.}" archive "$1" src tests examples README.md > /dev/null 2>&1; } # COMMIT [TREE]
need() {
  local depth=()
  have "$1" && return 0
  [ "$(git rev-parse --is-shallow-repository)" = false ] || depth=(--depth=1)
  git fetch -q --no-tags "${depth[@]}" origin "$1" && have "$1" ||
    { echo "commit $1 cannot be read from this clone"; exit 1; }
}
need "$PIN"
[ "$grid" = sources ] || need "$TEXT"

# this script is in it, so that no tree staged or built another way is reused
stamp=$(cat "$here"/run.sh "$here"/probe/*.rs "$here"/probe/bracket/mod.rs "$here"/patches/*.patch | sha256sum | cut -c1-12)
digest() { (cd "$1" && find src -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-64); }
dir() { echo "$W/src-$1-$stamp"; } # ARM
stage() {                         # ARM
  local d p
  d=$(dir "$1")
  [ ! -e "$d/.staged" ] || return 0
  rm -rf "$d"
  mkdir "$d"
  git archive "$PIN" | tar -x -C "$d"
  # its own repository, so that `git apply` takes these paths and no others
  git -C "$d" init -q
  # `ab gen` reads v0.5.22 through the tree it was built in, so that repository borrows this one's objects
  realpath "$(git rev-parse --git-common-dir)/objects" > "$d/.git/objects/info/alternates"
  for p in $(patches_of "$1"); do
    git -C "$d" apply "$here/patches/$p.patch"
  done
  cp -r "$here/probe/bracket" "$d/examples/"
  cp "$here/probe/$(probe_of "$1").rs" "$d/examples/"
  touch "$d/.staged"
}
if [ "$grid" = sources ]; then
  for a in $arms; do
    stage "$a"
    echo "$(digest "$(dir "$a")")  $a"
  done
  exit 0
fi
for a in $arms; do
  stage "$a"
  grep -qxF "$(digest "$(dir "$a")")  $a" "$here/sources.sha256" ||
    { echo "src/ of $a is not the registered tree"; exit 1; }
  have "$TEXT" "$(dir "$a")" || { echo "the staged tree of $a cannot read v0.5.22, so \`ab gen\` could not"; exit 1; }
done

tools() { # the base's own generators, into $B
  B=$W/tools-$stamp
  cargo build -q --locked --release --manifest-path "$(dir "${arms%% *}")/Cargo.toml" --target-dir "$B" \
    --example ab --example windows --example cut
}
generated() { # DIR: the five made files, refused unless they are the registered ones
  "$B/release/examples/ab" gen "$1" 16
  (cd "$1" && grep -E ' (text|random|records|runs|pattern)[.]bz2$' "$here/corpora.sha256" | sha256sum -c)
}
if [ "$mode" = inputs ]; then
  tools
  rm -rf "$W/made"
  mkdir "$W/made"
  generated "$W/made"
  rm -rf "$W/made"
  exit 0
fi

exe() { echo "$W/build-$1-$2-$stamp/release/examples/$(probe_of "$1")"; } # ARM LAYOUT
build() {
  local flags=""
  [ "$2" = default ] || flags=$JCC32
  RUSTFLAGS=$flags cargo build -q --locked --release --manifest-path "$(dir "$1")/Cargo.toml" \
    --target-dir "$W/build-$1-$2-$stamp" --example "$(probe_of "$1")" > "$W/build-$1-$2.log" 2>&1 ||
    { tail -20 "$W/build-$1-$2.log"; exit 1; }
}
pairs=()
for l in default jcc32; do
  for a in $arms; do
    build "$a" $l
    pairs+=("$l/$a" "$(exe "$a" $l)")
  done
done
python3 -I - "$W/bins-$grid.json" "${pairs[@]}" << 'PY'
import json, sys
a = sys.argv[2:]
json.dump(dict(zip(a[::2], a[1::2], strict=True)), open(sys.argv[1], "w"), indent=1)
PY
machine_code() { # the lifecycle arms change no kernel; the smt arms are one binary
  [ "$grid" = lifecycle ] || return 0
  for l in default jcc32; do
    for a in life t16 life_t16; do
      echo "== $l $a"
      python3 -B -I "$here/machine_code.py" "$(exe base $l)" "$(exe $a $l)"
    done
  done
}

if [ "$mode" = validate ]; then
  python3 -B -I "$here/score.py" --selftest
  machine_code
  python3 -B -I "$here/test_run.py" "$grid" "$W/bins-$grid.json" research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
  echo "validate $grid: sources, builds, machine code, runner and scorer valid"
  exit 0
fi
[ "$mode" = run ] || { echo "usage: run.sh lifecycle|smt [validate|inputs]"; exit 2; }

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
avail=$(awk '/MemAvailable/ {print $2}' /proc/meminfo)
[ "$avail" -ge 8000000 ] || { echo "MemAvailable $avail kB: the 2.67 GB output needs 8 GB free"; exit 1; }
O=$W/$grid-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
finish() {
  rc=$?
  exec 1>&3 2>&4
  wait 2> /dev/null || true
  cp "$W"/build-*.log "$W/bins-$grid.json" "$O/" 2> /dev/null || true
  bash bench/bundle.sh "$O" || true
  exit "$rc"
}
trap finish EXIT

git rev-parse HEAD | tee "$O/commit.txt"
{ echo "$PIN"; sha256sum "$here"/patches/*.patch "$here"/probe/*.rs "$here"/probe/bracket/mod.rs "$here"/*.py; } | tee "$O/pins.txt"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"
{
  uname -r
  echo "governor: $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor 2> /dev/null)"
  echo "no_turbo: $(cat /sys/devices/system/cpu/intel_pstate/no_turbo 2> /dev/null)"
  echo "thp: $(cat /sys/kernel/mm/transparent_hugepage/enabled)"
  grep -E 'MemTotal|MemAvailable|AnonHugePages' /proc/meminfo
  echo "loadavg: $(cat /proc/loadavg)"
  lscpu
} | tee "$O/machine.txt"
for l in default jcc32; do for a in $arms; do sha256sum "$(exe "$a" $l)"; done; done | tee "$O/binaries.sha256"
machine_code | tee "$O/machine-code.txt"
# Refused here, nothing has been measured.
python3 -B -I - "$here" << 'PY'
import sys
sys.path.insert(0, sys.argv[1])
import plan, runner
m = runner.machine()
print(m)
if m["cpus"] != 2 * plan.CORES or len(m["cores"]) != plan.CORES: sys.exit("not twenty CPUs on ten cores")
if m["anon_huge_kb"] != 0: sys.exit(f"machine AnonHugePages is {m['anon_huge_kb']} kB, not 0")
if "[always]" in m["thp"]: sys.exit("transparent huge pages are always on")
PY

C=$W/corpora
mkdir -p "$C"
if ! (cd "$C" && sha256sum --quiet -c "$here/corpora.sha256") 2> /dev/null; then
  tools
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
  generated "$C" > "$O/gen.txt" || { cat "$O/gen.txt"; exit 1; }
fi
(cd "$C" && sha256sum -c "$here/corpora.sha256") | tee "$O/inputs.txt"

date -u +%FT%TZ | tee "$O/started.txt"
python3 -B -I "$here/runner.py" "$grid" --out "$O/counts.jsonl" --bins "$W/bins-$grid.json" --corpora "$C"
date -u +%FT%TZ | tee "$O/finished.txt"
python3 -B -I "$here/score.py" "$grid" "$O/counts.jsonl" | tee "$O/score.txt"
