#!/usr/bin/env bash
# bench-distillate-i9 (claim cache-distillate): the recorded-distillate projectors' one i9 run,
# three measurements, each in a default build and a 32-byte branch-aligned build
# (-x86-branches-within-32B-boundaries, "jcc32"). Research only: it decides nothing in production.
#  1. LLC misses (and memory-controller reads, if perf may count them) per output byte of
#     Open's whole worker decode, warm, at v0.5.9 and v0.5.10, 1, 6 and 7 workers pinned one a
#     core, each worker on its own block: what step5.py projected (frozen at ef1670ce).
#  2. L3 load-to-use latency on one core while 0, 1, 3, 5, 7 or 9 other cores run an
#     L3-hitting load (k = 1, 2, 4, 6, 8, 10 busy cores): the curve the next projector needs.
#  3. Open's settled walk (try_walk_settle) timed per block in a patched throwaway worktree of
#     this commit, at 1 and 10 workers: what i9/predictions/ froze before this recipe ran.
# The frozen predictions and the scoring rule are in research/distillate/i9/README.md.
# One new directory per attempt under target/distillate-i9/, one tarball back (bench/bundle.sh).
set -euo pipefail

DUR=${DUR:-3}             # seconds each 6- and 7-worker cell decodes
DUR1=${DUR1:-1}           # seconds each 1-worker cell decodes
REPS=${REPS:-3}           # repetitions of measurement 1, tag order alternating
LOADSEC=${LOADSEC:-60}    # cap on each busy core's run in measurement 2 (stopped when the probe ends)
WALK_REPS=${WALK_REPS:-25} # whole decodes timed in measurement 3, as on the VM
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/distillate
V059=22afc64de04500fc230ef01de1c13d5a03e138cd   # v0.5.9
V0510=15c01420862bc89e6b61a874056141521045cce5  # v0.5.10
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
OUT_SHA=3f075e30   # the decoded corpus's SHA-256 begins so (research/distillate/README.md)
BLOCKS=(81 83 85 87 89 91 93)  # step5.py's first seven blocks: worker i decodes BLOCKS[i]
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"
BUILDS=(default jcc32)
# per-process core events, Skylake-family encodings (Intel SDM vol. 3B; the i9-10900K's):
# instructions on a fixed counter, three programmable and cycles, which fit the four general
# counters even when the NMI watchdog holds the fixed cycle counter, so nothing is multiplexed
# (the scorer reports any event counted less than all the time)
EV="cycles,instructions,task-clock"
EV+=",cpu/event=0x2e,umask=0x41,name=llc_miss/"        # LONGEST_LAT_CACHE.MISS
EV+=",cpu/event=0x2e,umask=0x4f,name=llc_ref/"         # LONGEST_LAT_CACHE.REFERENCE
EV+=",cpu/event=0xd1,umask=0x20,name=load_l3_miss/"    # MEM_LOAD_RETIRED.L3_MISS
IMC="uncore_imc/data_reads/,uncore_imc/data_writes/"

W="$ROOT/target/distillate-i9"
mkdir -p "$W"
O="$W/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$O"
B="$W/build-$(basename "$O")"   # worktrees and builds of this attempt (not bundled; removed)
mkdir "$B"

exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
logger=$!

finish() {
  rc=$?
  if [[ ! -s "$O/outcome.txt" ]]; then
    echo "INCOMPLETE (exit $rc)" > "$O/outcome.txt"
  fi
  # stop any busy cores or workers still running (an early void), so none holds the logger
  touch "$B"/stop-* 2>/dev/null || true
  for p in $(jobs -p); do [ "$p" = "$logger" ] || kill "$p" 2>/dev/null || true; done
  sleep 0.2
  for wt in "$B"/wt-*; do
    [ -d "$wt" ] && git -C "$ROOT" worktree remove --force "$wt" >/dev/null 2>&1 || true
  done
  git -C "$ROOT" worktree prune || true
  rm -rf "$B"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$O" || rc=1
  exit "$rc"
}
trap finish EXIT

void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

echo "bench-distillate-i9 at $(git rev-parse HEAD): DUR=$DUR DUR1=$DUR1 REPS=$REPS LOADSEC=$LOADSEC WALK_REPS=$WALK_REPS"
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
for c in "$V059" "$V0510"; do
  git cat-file -e "$c^{commit}" 2>/dev/null || git fetch -q origin tag v0.5.9 tag v0.5.10 || true
  git cat-file -e "$c^{commit}" || void "commit $c (v0.5.9 / v0.5.10) is not in this clone"
done
rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"
command -v taskset >/dev/null || void "taskset is not installed"

# provenance
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"
lscpu > "$O/lscpu.txt"; lscpu -e > "$O/lscpu-e.txt" || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || true
uptime > "$O/uptime-start.txt"
# counters.spread returns a comma-separated string ("0,1,...,9"), or None past the cores
python3 -c 'import sys; sys.path.insert(0, "bench"); import counters; print(counters.spread(10) or "")' \
  > "$O/cpus.txt"
IFS=, read -r -a CPUS < "$O/cpus.txt"
[ "${#CPUS[@]}" -eq 10 ] || void "fewer than 10 physical cores are allowed here"
for c in "${CPUS[@]}"; do [[ $c =~ ^[0-9]+$ ]] || void "bad CPU list: $(cat "$O/cpus.txt")"; done
echo "one CPU a core: ${CPUS[*]}"

# counters: measurement 1 needs perf's per-process core events; the memory controller's are
# whole-machine (perf stat -a) and are recorded only if this user may count them
# measurement 1 is the pre-registered one: without its counters the run is void, not partial
paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
command -v perf >/dev/null || void "perf is not installed"
[ "$paranoid" != unknown ] && [ "$paranoid" -le 1 ] \
  || void "perf cannot count here (kernel.perf_event_paranoid $paranoid; try: sudo sysctl kernel.perf_event_paranoid=1)"
perf stat -x, -e "$EV" -o "$O/perf-check.csv" -- true || void "perf stat failed on the core events"
! grep -q '<not' "$O/perf-check.csv" || void "a core event is not supported or not counted: $(grep '<not' "$O/perf-check.csv" | tr '\n' ' ')"
perf --version > "$O/perf_version.txt"
PERF=yes
cat /sys/kernel/mm/transparent_hugepage/enabled > "$O/thp.txt" 2>/dev/null || echo unknown > "$O/thp.txt"
IMC_OK=no
if perf stat -a -x, -e "$IMC" -o "$O/imc-check.csv" -- sleep 0.2 2>/dev/null; then IMC_OK=yes; fi
echo "memory-controller counts: $IMC_OK" | tee "$O/imc.txt"

# builds: each tree in a default and a jcc32 build, separate target directories
build() { # DIR BUILD TARGET_DIR CARGO-ARGS...
  local dir=$1 b=$2 td=$3; shift 3
  if [ "$b" = jcc32 ]; then
    (cd "$dir" && CARGO_TARGET_DIR=$td RUSTFLAGS="$ALIGN" cargo build -q --release "$@")
  else
    (cd "$dir" && env -u RUSTFLAGS CARGO_TARGET_DIR=$td cargo build -q --release "$@")
  fi
}
declare -A DIST DD LOAD
for b in "${BUILDS[@]}"; do
  build "$HERE" "$b" "$B/cargo-distillate-$b"
  DIST[$b]=$B/cargo-distillate-$b/release/distillate
done
git worktree add -q --detach "$B/wt-head" HEAD
python3 "$HERE/recorder/patch.py" "$B/wt-head"
for b in "${BUILDS[@]}"; do
  build "$B/wt-head" "$b" "$B/cargo-head-$b" --features distill --example distill_dump
  DD[$b]=$B/cargo-head-$b/release/examples/distill_dump
done
for t in 059 0510; do
  c=$V059; [ $t = 0510 ] && c=$V0510
  git worktree add -q --detach "$B/wt-$t" "$c"
  sed "s/KERNEL/OpenCells/" "$HERE/recorder/open_load.rs" > "$B/wt-$t/examples/open_load.rs"
  for b in "${BUILDS[@]}"; do
    build "$B/wt-$t" "$b" "$B/cargo-$t-$b" --example open_load
    LOAD[$t-$b]=$B/cargo-$t-$b/release/examples/open_load
  done
done
sha256sum "${DIST[@]}" "${DD[@]}" "${LOAD[@]}" | sed "s#$B/##" | tee "$O/binaries.sha256"

# the seven blocks as one-block streams
mkdir "$B/one"
for blk in "${BLOCKS[@]}"; do "${DD[default]}" "$CORPUS" "$B/one/block$blk.bz2" extract "$blk"; done
sha256sum "$B"/one/*.bz2 | sed "s#$B/##" > "$O/blocks.sha256"

# ---- measurement 2: L3 latency against busy cores (run first, on a quiet machine) ----
mkdir "$O/m2"
for b in "${BUILDS[@]}"; do
  for k in 1 2 4 6 8 10; do
    pids=()
    stop="$B/stop-$b-$k"
    for ((i = 1; i < k; i++)); do
      taskset -c "${CPUS[$i]}" "${DIST[$b]}" load 1536 "$LOADSEC" "$((i + 7))" "$stop" > "$O/m2/$b-k$k-load$i.txt" &
      pids+=($!)
    done
    sleep 0.5
    taskset -c "${CPUS[0]}" "${DIST[$b]}" probe 128,1024,2048,4096,65536 5 > "$O/m2/$b-k$k-probe.tsv"
    alive=yes
    for p in "${pids[@]}"; do kill -0 "$p" 2>/dev/null || alive=no; done
    touch "$stop"
    for p in "${pids[@]}"; do wait "$p" || void "a busy core failed (measurement 2, $b, k=$k)"; done
    echo "loaders_alive_through_probe $alive" >> "$O/m2/$b-k$k-probe.tsv"
    echo "m2 $b k=$k: $(grep -E '^(# clock|2097152)' "$O/m2/$b-k$k-probe.tsv" | tr '\n' ' ') loaders through probe: $alive"
  done
done

# ---- measurement 1: Open's whole worker decode, n workers on n cores, each its own block ----
cell() { # BUILD TAG REP DUR LABEL BLOCK...   (worker i on CPUS[i], decoding block i)
  local b=$1 t=$2 r=$3 d=$4 label=$5; shift 5
  local start=$(( $(date +%s%3N) + 500 )) i=0 pids=() imc=
  for blk in "$@"; do
    local f="$O/m1/$b-$t-$label-r$r-d$d-w$i-b$blk"
    perf stat -x, -o "$f.perf" -e "$EV" -- taskset -c "${CPUS[$i]}" "${LOAD[$t-$b]}" "$B/one/block$blk.bz2" "$d" "$start" > "$f.out" &
    pids+=($!)
    i=$((i + 1))
  done
  if [ $IMC_OK = yes ] && [ "$d" != 0 ]; then
    (sleep 0.5; perf stat -a -x, -e "$IMC" -o "$O/m1/$b-$t-$label-r$r-d$d.imc" -- sleep "$d") &
    imc=$!
  fi
  for p in "${pids[@]}"; do wait "$p" || void "a worker failed (measurement 1, $b $t $label rep $r)"; done
  [ -z "$imc" ] || wait "$imc" || true
}
if [ $PERF = yes ]; then
  mkdir "$O/m1"
  if [ $IMC_OK = yes ]; then perf stat -a -x, -e "$IMC" -o "$O/m1/idle.imc" -- sleep 5 || true; fi
  for ((r = 1; r <= REPS; r++)); do
    tags=(059 0510); ((r % 2 == 0)) && tags=(0510 059)
    for b in "${BUILDS[@]}"; do
      for t in "${tags[@]}"; do
        for blk in "${BLOCKS[@]}"; do
          cell "$b" "$t" "$r" "$DUR1" "n1" "$blk"
          cell "$b" "$t" "$r" 0 "n1" "$blk"
        done
        for n in 6 7; do
          cell "$b" "$t" "$r" "$DUR" "n$n" "${BLOCKS[@]:0:$n}"
          cell "$b" "$t" "$r" 0 "n$n" "${BLOCKS[@]:0:$n}"
        done
        echo "m1 rep $r $b $t done"
      done
    done
  done
fi

# ---- measurement 3: the settled walk timed per Open block, 1 and 10 workers, unpinned ----
mkdir "$O/m3"
for b in "${BUILDS[@]}"; do
  for n in 1 10; do
    "${DD[$b]}" "$CORPUS" "$O/m3/$b-w$n.tsv" time "$WALK_REPS" "$n" 2> "$O/m3/$b-w$n.err"
    bad=$(grep -c "^rep " "$O/m3/$b-w$n.err" || true)
    [ "$bad" = "$WALK_REPS" ] || void "measurement 3 $b w$n: $bad of $WALK_REPS decodes reported"
    if grep "^rep " "$O/m3/$b-w$n.err" | grep -v "sha256 $OUT_SHA" | grep -q .; then
      void "measurement 3 $b w$n: a decode's output is not the reference"
    fi
    echo "m3 $b w$n: $(tail -1 "$O/m3/$b-w$n.err")"
  done
done
uptime > "$O/uptime-end.txt"

python3 "$HERE/i9/score.py" "$O" | tee "$O/score.txt"
grep '^OUTCOME' "$O/score.txt" | head -1 | sed 's/^OUTCOME //' > "$O/outcome.txt"
