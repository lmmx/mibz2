#!/usr/bin/env bash
# bench-elimination-chain-i9 (claim elimination-chain-production; the confirmation test of
# docs/journal/2026-12-19-elimination-chain.md section 5, frozen in README.md beside this file):
# the production port of the register-chain Narrow elimination (cand = the commit this runs at)
# against its merge base on master (base), whole decoder, examples/ab.rs paired rounds, in a
# default and a 32-byte branch-aligned (jcc32) build. Wikidata 1T pinned (the decision cell),
# 6T pinned, 10T unpinned; text 1T pinned and 10T unpinned (guards); perf stat at 1T.
# One new directory per attempt under target/elimination-chain-i9/, one tarball back.
#   just submit bench-elimination-chain-i9
# `run.sh --smoke` (2 rounds, no toolchain pin, no perf requirement) checks the plumbing on any
# machine and is never evidence.
set -euo pipefail

SMOKE=
if [ "${1:-}" = --smoke ]; then SMOKE=1; fi
if [ -z "$SMOKE" ]; then export RUSTUP_TOOLCHAIN=1.99.1; fi
WIKI_ROUNDS=16 TEXT_ROUNDS=12 PERF_REPS=5
if [ -n "$SMOKE" ]; then WIKI_ROUNDS=2 TEXT_ROUNDS=2 PERF_REPS=1; fi
FLAVOURS=(default jcc32)
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"
EVENTS=(cycles instructions ld_blocks.store_forward branch-misses L1-dcache-load-misses)
# the one file of the decoder the candidate may change
PORTED=src/open/endpoint/out_scratch_flat.rs

ROOT=$PWD
HERE=$ROOT/research/explorations/elimination-chain-production/i9
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915

W="$ROOT/target/elimination-chain-i9"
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
  for wt in "$B"/wt-*; do
    [ -d "$wt" ] && git -C "$ROOT" worktree remove --force "$wt" >/dev/null 2>&1 || true
  done
  git -C "$ROOT" worktree prune || true
  rm -rf "$B"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash "$ROOT/bench/bundle.sh" "$O" || rc=1
  exit "$rc"
}
trap finish EXIT

void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

CAND=$(git rev-parse HEAD)
echo "bench-elimination-chain-i9 at $CAND${SMOKE:+ (SMOKE: not evidence)}"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
git fetch -q origin master || true
BASE=$(git merge-base "$CAND" origin/master) || void "no merge base with origin/master"
[ "$BASE" != "$CAND" ] || void "the candidate is on master already: nothing to compare"
printf 'base %s\ncand %s\n' "$BASE" "$CAND" | tee "$O/pins.txt"
# The two builds differ in the ported file alone: every other path the decoder or the harness
# is built from is the base's (records, recipes and documents may differ)
git diff --name-only "$BASE" "$CAND" > "$O/changed-files.txt"
built=$(grep -vE '^(research/|docs/|frontier/|bench/|\.just/|Justfile$|\.github/)' "$O/changed-files.txt" || true)
[ "$built" = "$PORTED" ] || void "base and cand differ in built files other than $PORTED: $(echo $built)"

if [ -z "$SMOKE" ]; then
  rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
fi
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"
lscpu > "$O/lscpu.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
cat /proc/sys/kernel/perf_event_paranoid > "$O/perf_event_paranoid.txt" 2>/dev/null || echo unknown > "$O/perf_event_paranoid.txt"
uptime > "$O/uptime-start.txt"

# Builds: base and cand, each default and jcc32, in throwaway worktrees and target dirs
git worktree add -q --detach "$B/wt-base" "$BASE"
git worktree add -q --detach "$B/wt-cand" "$CAND"
declare -A AB
for f in "${FLAVOURS[@]}"; do
  for arm in base cand; do
    td="$B/cargo-$arm-$f"
    if [ "$f" = jcc32 ]; then
      (cd "$B/wt-$arm" && CARGO_TARGET_DIR="$td" RUSTFLAGS="$ALIGN" cargo build -q --release --example ab --example windows)
    else
      (cd "$B/wt-$arm" && env -u RUSTFLAGS CARGO_TARGET_DIR="$td" cargo build -q --release --example ab --example windows)
    fi
    AB[$arm-$f]="$td/release/examples/ab"
  done
done
for k in "${!AB[@]}"; do printf '%s  %s\n' "$(sha256sum < "${AB[$k]}" | cut -d' ' -f1)" "$k"; done | sort -k2 | tee "$O/binaries.sha256"
# the two arms must be different programs in each flavour
for f in "${FLAVOURS[@]}"; do
  cmp -s "${AB[base-$f]}" "${AB[cand-$f]}" && void "base and cand $f binaries are identical"
done

# Corpora: the pinned Wikidata corpus (built from the bench-data windows if absent) and text
if [ ! -f "$CORPUS" ] || [ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" != "$CORPUS_SHA" ]; then
  wdir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  if ! ls "$wdir"/*.bin >/dev/null 2>&1; then
    git fetch -q origin bench-data:refs/remotes/origin/bench-data && git archive origin/bench-data "$wdir" | tar -x || true
  fi
  mkdir -p "$ROOT/corpora"
  python3 bench/wikidata.py build bench/wikidata.json "$wdir" "$B/cargo-base-default/release/examples/windows" "$CORPUS" \
    > "$O/corpus-build.txt" 2>&1 || true
fi
[ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" = "$CORPUS_SHA" ] || void "corpora/wikidata.bz2 is missing or not the pinned corpus"
"${AB[base-default]}" gen "$B/gen" 16 > "$O/gen.txt"
TEXT="$B/gen/text.bz2"
[ -f "$TEXT" ] || void "ab gen made no text.bz2"
{
  printf '%s  wikidata.bz2\n' "$(sha256sum < "$CORPUS" | cut -d' ' -f1)"
  printf '%s  text.bz2\n' "$(sha256sum < "$TEXT" | cut -d' ' -f1)"
} | tee "$O/corpus.sha256"

# Exactness before any timing: every binary, both corpora, 1 and 10 threads, SHA-256 of the
# output against libbzip2's (Python's bz2)
: > "$O/exactness.jsonl"
for name in wikidata text; do
  file=$CORPUS; [ "$name" = text ] && file=$TEXT
  ref=$(python3 -c 'import bz2,hashlib,sys; print(hashlib.sha256(bz2.decompress(open(sys.argv[1],"rb").read())).hexdigest())' "$file")
  for f in "${FLAVOURS[@]}"; do
    for arm in base cand; do
      for t in 1 10; do
        rec=$(AB_SHA256=1 "${AB[$arm-$f]}" child mibz2 "$t" "$file")
        python3 - "$rec" "$ref" "$name" "$arm" "$f" "$t" >> "$O/exactness.jsonl" <<'PY' || void "exactness: $name $arm $f ${t}T"
import json, sys
rec, ref, name, arm, f, t = sys.argv[1:]
r = json.loads(rec)
ok = r.get("err") == "" and r.get("sha256") == ref
print(json.dumps({"corpus": name, "arm": arm, "build": f, "threads": int(t), "sha256": r.get("sha256"), "ref": ref, "ok": ok}))
sys.exit(0 if ok else 1)
PY
      done
    done
  done
done
echo "exactness: $(wc -l < "$O/exactness.jsonl") decodes byte-exact against libbzip2"

# Timing: cand's ab drives base's as ARM@EXE, the arms' order balanced over rounds
hold=(--hold-cpu auto --hold-max-threads 10)
for f in "${FLAVOURS[@]}"; do
  DRIVER=${AB[cand-$f]}
  "$DRIVER" env > "$O/env-$f.json"
  arms="mibz2@${AB[base-$f]},mibz2"
  cell() { # NAME FILE THREADS ROUNDS FAMILY
    local name=$1 file=$2 t=$3 rounds=$4 family=$5 placement settle
    mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$DRIVER" --family "$family" --threads "$t")
    python3 bench/settle_policy.py describe --driver "$DRIVER" --family "$family" --threads "$t"
    if [ "$family" = pinned ]; then
      placement=(--spread "${hold[@]}" "${settle[@]}")
    else
      placement=(--unpinned --prespin-ms 100 "${settle[@]}")
    fi
    echo "== $f $name ${t}T ($family, $rounds rounds)"
    "$DRIVER" run "$O/runs-$f-$name-${t}t.jsonl" --arms "$arms" --threads "$t" --rounds "$rounds" \
      "${placement[@]}" "$file"
  }
  cell wikidata "$CORPUS" 1 "$WIKI_ROUNDS" pinned
  cell wikidata "$CORPUS" 6 "$WIKI_ROUNDS" pinned
  cell wikidata "$CORPUS" 10 "$WIKI_ROUNDS" unpinned
  cell text "$TEXT" 1 "$TEXT_ROUNDS" pinned
  cell text "$TEXT" 10 "$TEXT_ROUNDS" unpinned
done

# Hardware counters at 1T, one CPU, the arms alternated (ABBA by repetition)
if command -v perf >/dev/null 2>&1; then
  spec=""
  for e in "${EVENTS[@]}"; do
    if perf stat -x, -e "$e" -o /dev/null -- true >/dev/null 2>&1; then
      spec="${spec:+$spec,}$e"
    else
      echo "perf: event $e not available" | tee -a "$O/perf-missing.txt"
    fi
  done
  mkdir "$O/perf"
  for f in "${FLAVOURS[@]}"; do
    for r in $(seq 1 "$PERF_REPS"); do
      order=(base cand); [ $((r % 2)) = 0 ] && order=(cand base)
      for arm in "${order[@]}"; do
        taskset -c 2 perf stat -x, -e "$spec" -o "$O/perf/$f-$arm-$r.csv" -- \
          "${AB[$arm-$f]}" child mibz2 1 "$CORPUS" > "$O/perf/$f-$arm-$r.json" \
          || echo "warn: perf stat nonzero ($f $arm r$r)"
      done
    done
  done
else
  echo "perf: not installed" | tee "$O/perf-missing.txt"
fi

uptime > "$O/uptime-end.txt"
python3 "$HERE/score.py" "$O" ${SMOKE:+--smoke} | tee "$O/verdict.txt"
tail -1 "$O/verdict.txt" > "$O/outcome.txt"
