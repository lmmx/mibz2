#!/usr/bin/env bash
# bench-worker-resident-decode-i9 (claim worker-resident-decode, research only; decides nothing
# in production): the feature-gated prototype on prototype/worker-resident-decode (feature
# worker-resident): resident decode feeding a per-block consumer (none, hash, newline index,
# JSON tokeniser) against decode_parallel then the same consumer, and the lent control, on
# Wikidata x4 at 1, 4, 7 and 10 workers, unpinned, default and 32-byte branch-aligned builds.
# Per cell: wall, CPU, minor faults and the drain's counts per repeat call (the harness's JSON),
# and per repeat call core counters and memory-controller bytes (6-call minus 1-call process).
# Every binary call is under a 900 s timeout. The frozen rule is in
# research/explorations/worker-resident-decode/i9/README.md.
# One new directory per attempt under target/worker-resident-decode-i9/, one tarball back.
set -euo pipefail

REPS=${REPS:-3}
CALLS=${CALLS:-6}
THREADS=(1 4 7 10)
ARMS=(base lent res:2 res:4 res:0 resof:2)
CONSUMERS=(none hash nl tok)
BUILDS=(default jcc32)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/explorations/worker-resident-decode
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"
EV="cycles,instructions,task-clock,page-faults"
EV+=",cpu/event=0x2e,umask=0x41,name=llc_miss/"        # LONGEST_LAT_CACHE.MISS
EV+=",cpu/event=0x2e,umask=0x4f,name=llc_ref/"         # LONGEST_LAT_CACHE.REFERENCE
EV+=",cpu/event=0xd1,umask=0x20,name=load_l3_miss/"    # MEM_LOAD_RETIRED.L3_MISS
IMC="uncore_imc/data_reads/,uncore_imc/data_writes/"

W="$ROOT/target/worker-resident-decode-i9"
mkdir -p "$W"
O="$W/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$O"
B="$W/build-$(basename "$O")"
mkdir "$B"

exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
logger=$!

finish() {
  rc=$?
  if [[ ! -s "$O/outcome.txt" ]]; then
    echo "INCOMPLETE (exit $rc)" > "$O/outcome.txt"
  fi
  rm -rf "$B"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$O" || rc=1
  exit "$rc"
}
trap finish EXIT

void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

echo "bench-worker-resident-decode-i9 at $(git rev-parse HEAD): REPS=$REPS CALLS=$CALLS"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
git rev-parse HEAD > "$O/commit.txt"
if [ ! -f "$CORPUS" ] || [ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" != "$CORPUS_SHA" ]; then
  # built from its windows (bench/wikidata.json; the bench-data branch keeps them), as share-nothing does
  wdir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  if ! ls "$wdir"/*.bin >/dev/null 2>&1; then
    git fetch -q origin bench-data:refs/remotes/origin/bench-data && git archive origin/bench-data "$wdir" | tar -x || true
  fi
  cargo build -q --release --example windows && mkdir -p corpora \
    && python3 bench/wikidata.py build bench/wikidata.json "$wdir" target/release/examples/windows "$CORPUS" > "$O/corpus-build.txt" 2>&1 || true
fi
[ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" = "$CORPUS_SHA" ] || void "corpora/wikidata.bz2 is missing or not the pinned corpus"
X4=$B/wikidata_x4.bz2
cat "$CORPUS" "$CORPUS" "$CORPUS" "$CORPUS" > "$X4"
[ "$(sha256sum < "$X4" | cut -d' ' -f1)" = "$X4_SHA" ] || void "wikidata x4 is not the expected concatenation"
rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"
command -v bzip2 >/dev/null || void "bzip2 is not installed"

{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"
lscpu > "$O/lscpu.txt"; lscpu -e > "$O/lscpu-e.txt" || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || true
cat /sys/kernel/mm/transparent_hugepage/enabled > "$O/thp.txt" 2>/dev/null || echo unknown > "$O/thp.txt"
uptime > "$O/uptime-start.txt"

paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
command -v perf >/dev/null || void "perf is not installed"
[ "$paranoid" != unknown ] && [ "$paranoid" -le 1 ] \
  || void "perf cannot count here (kernel.perf_event_paranoid $paranoid; try: sudo sysctl kernel.perf_event_paranoid=1)"
perf stat -x, -e "$EV" -o "$O/perf-check.csv" -- true || void "perf stat failed on the core events"
! grep -q '<not' "$O/perf-check.csv" || void "a core event is not supported or not counted: $(grep '<not' "$O/perf-check.csv" | tr '\n' ' ')"
perf --version > "$O/perf_version.txt"
IMC_OK=no
if perf stat -a -x, -e "$IMC" -o "$O/imc-check.csv" -- sleep 0.2 2>/dev/null; then IMC_OK=yes; fi
echo "memory-controller counts: $IMC_OK" | tee "$O/imc.txt"

# the crate is built from a copy, its path dependency pointed at this checkout, so that cargo
# rewriting its lock (a version bump since it was committed) never touches the checkout
C=$B/crate
mkdir "$C"
cp -r "$HERE/harness/Cargo.toml" "$HERE/harness/src" "$C/"
[ -f "$HERE/harness/Cargo.lock" ] && cp "$HERE/harness/Cargo.lock" "$C/"
sed -i "s#^mibz2 = { path = \"../../../..\", features = \[\"worker-resident\"\] }#mibz2 = { path = \"$ROOT\", features = [\"worker-resident\"] }#" "$C/Cargo.toml"
grep -q "path = \"$ROOT\"" "$C/Cargo.toml" || void "could not point the crate copy at the checkout"
declare -A BIN
for b in "${BUILDS[@]}"; do
  td=$B/cargo-$b
  if [ "$b" = jcc32 ]; then
    (cd "$C" && CARGO_TARGET_DIR=$td RUSTFLAGS="$ALIGN" cargo build -q --release)
  else
    (cd "$C" && env -u RUSTFLAGS CARGO_TARGET_DIR=$td cargo build -q --release)
  fi
  BIN[$b]=$td/release/wrd
done

# exactness on this machine: every arm, consumer and arena count against sequential references
# over decode's bytes at 10 workers, and the ordered output against libbzip2's
timeout 900 "${BIN[default]}" check "$X4" 10 > "$O/exactness.txt" || void "the exactness check failed or timed out"
grep -q "^check: 25 of 25 exact" "$O/exactness.txt" || void "an arm is not exact at 10 workers: $(grep DIFFERENT "$O/exactness.txt" | tr '\n' ' ')"
want=$(bzip2 -dc "$X4" | sha256sum | cut -d' ' -f1)
timeout 900 "${BIN[default]}" dump "$X4" 10 "$B/out.bin" || void "the ordered-output dump failed or timed out"
got=$(sha256sum < "$B/out.bin" | cut -d' ' -f1)
echo "libbzip2 $want resident-to-vec $got" >> "$O/exactness.txt"
[ "$got" = "$want" ] || void "the ordered output is not libbzip2's"
rm -f "$B/out.bin"

mkdir "$O/cells"
if [ $IMC_OK = yes ]; then perf stat -a -x, -e "$IMC" -o "$O/cells/idle.imc" -- sleep 5 || true; fi
cell() { # BUILD ARM CONSUMER T REP CALLS
  local f="$O/cells/$1-${2/:/w}-$3-t$4-r$5-c$6" name=${2%%:*} w=${2##*:} env=()
  [ "$name" = resof ] && { name=res; env=(MIBZ2_RESIDENT_OWNER_FIRST=1); }
  [ "$name" = "$2" ] && w=2
  if [ $IMC_OK = yes ]; then
    env "${env[@]}" perf stat -a -x, -e "$IMC" -o "$f.imc" -- \
      perf stat -x, -e "$EV" -o "$f.perf" -- timeout 900 "${BIN[$1]}" run "$name" "$3" "$X4" "$4" "$6" "$w" > "$f.jsonl" || void "cell $(basename "$f") failed or timed out"
  else
    env "${env[@]}" perf stat -x, -e "$EV" -o "$f.perf" -- timeout 900 "${BIN[$1]}" run "$name" "$3" "$X4" "$4" "$6" "$w" > "$f.jsonl" || void "cell $(basename "$f") failed or timed out"
  fi
}
n=${#ARMS[@]}
for r in $(seq 1 "$REPS"); do
  for b in "${BUILDS[@]}"; do
    for t in "${THREADS[@]}"; do
      for c in "${CONSUMERS[@]}"; do
        # arms rotated by rep; `base` and `res:2` (the rule's pair) swap order on even reps
        order=()
        for i in $(seq 0 $((n - 1))); do order+=("${ARMS[$(( (i + r) % n ))]}"); done
        if (( r % 2 == 0 )); then
          for i in "${!order[@]}"; do
            case "${order[$i]}" in base) order[$i]=res:2;; res:2) order[$i]=base;; esac
          done
        fi
        for a in "${order[@]}"; do
          cell "$b" "$a" "$c" "$t" "$r" 1
          cell "$b" "$a" "$c" "$t" "$r" "$CALLS"
        done
        echo "rep $r $b t=$t $c"
      done
    done
  done
done
uptime > "$O/uptime-end.txt"

python3 "$HERE/i9/score.py" "$O" "$REPS" | tee "$O/score.txt"
grep '^OUTCOME' "$O/score.txt" | head -1 | sed 's/^OUTCOME //' > "$O/outcome.txt"
