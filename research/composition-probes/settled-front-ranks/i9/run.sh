#!/usr/bin/env bash
# bench-settled-front-ranks-i9 (investigation decoder-composition--settled-front-ranks): research
# only, exploratory lane. Builds #3940's pinned source plus ../settled-ranks.patch in a worktree of
# its own; this checkout's decoder is neither changed nor measured. Rule: README.md beside this.
#   run.sh validate   the patch applies to the pin, its library type-checks, the scorer is sound
set -euo pipefail
export RUSTUP_TOOLCHAIN=1.99.1
ROOT=$PWD
HERE=$ROOT/research/composition-probes/settled-front-ranks
PIN=c92ce3b1
FULL=$(cat "$HERE/i9/source-pin.txt")
W=$ROOT/target/settled-front-ranks-i9
B=$W/build
cleanup() {
  git -C "$ROOT" worktree remove --force "$B/wt" > /dev/null 2>&1 || true
  git -C "$ROOT" worktree prune || true
}
source_tree() {
  [ "${FULL:0:8}" = "$PIN" ] || { echo "source pin mismatch"; exit 1; }
  mkdir -p "$B"
  cleanup
  git cat-file -e "$FULL^{commit}" 2> /dev/null || git fetch -q origin "$FULL"
  git worktree add -q --detach "$B/wt" "$FULL"
  git -C "$B/wt" apply "$HERE/settled-ranks.patch"
}

if [ "${1:-}" = validate ]; then
  trap cleanup EXIT
  python3 "$HERE/i9/score.py" --self-test
  source_tree
  (cd "$B/wt" && CARGO_TARGET_DIR="$B/check" cargo check -q --release --features settled-ranks --example settled_ab)
  echo "validated: patch applies to $FULL and type-checks"
  exit 0
fi

O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir -p "$O"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
logger=$!
finish() {
  rc=$?
  cleanup
  [ -s "$O/outcome.txt" ] || echo "INCOMPLETE (exit $rc)" > "$O/outcome.txt"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$O" || rc=1
  exit "$rc"
}
trap finish EXIT
void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

git rev-parse HEAD > "$O/commit.txt"
echo "$FULL" > "$O/source-pin.txt"
sha256sum "$HERE/settled-ranks.patch" | cut -d' ' -f1 > "$O/patch.sha256"
{ lscpu; lscpu -e; uptime; grep Cpus_allowed_list /proc/self/status; } > "$O/machine.txt" 2>&1 || true
source_tree
build() { (cd "$B/wt" && env ${2:+RUSTFLAGS="$2"} CARGO_TARGET_DIR="$B/$1" cargo build -q --release --features settled-ranks "${@:3}"); }
build default "" --example settled_ab --example windows --example cut
build jcc32 "-C llvm-args=-x86-branches-within-32B-boundaries" --example settled_ab
for b in default jcc32; do cp "$B/$b/release/examples/settled_ab" "$B/ab-$b"; done
(cd "$B" && sha256sum ab-default ab-jcc32) | tee "$O/binaries.sha256"

field() { python3 -c 'import json,sys; print(json.load(open("bench/wikidata.json"))[sys.argv[1]])' "$1"; }
P=prefix/wikidata-20261214
if ! ls "$P"/c0[012].bin > /dev/null 2>&1 || ! ls "$(field windows_dir)"/*.bin > /dev/null 2>&1; then
  git fetch -q origin bench-data:refs/remotes/origin/bench-data
  git archive origin/bench-data "$(field windows_dir)" "$P/c00.bin" "$P/c01.bin" "$P/c02.bin" | tar -x
fi
X=$B/default/release/examples
mkdir -p "$B/in"
python3 bench/wikidata.py build bench/wikidata.json "$(field windows_dir)" "$X/windows" "$B/in/x1.bz2"
cat "$B"/in/x1.bz2{,} "$B"/in/x1.bz2{,} > "$B/in/x4.bz2"
cat "$P/c00.bin" "$P/c01.bin" "$P/c02.bin" > "$B/in/prefix"
"$X/cut" "$B/in/prefix" "$B/in/distinct.bz2" 1200
cp research/composition-probes/whole-pool-parallel-copy/text-x8.bz2 "$B/in/text.bz2"
(cd "$B/in" && sha256sum ./*.bz2) | tee "$O/inputs.sha256"

# corpus route threads rounds
CELLS=("x4 pool 10 16" "distinct pool 10 16" "x4 stream-default 10 16" "x4 stream-default 4 16"
  "x1 decode 1 12" "text pool 10 16" "text decode 1 12")
for b in default jcc32; do
  for cell in "${CELLS[@]}"; do
    read -r c route t _ <<< "$cell"
    "$B/ab-$b" "$B/in/$c.bz2" "$route" "$t" 1 0 verify | sed "s/^/$b $c /" | tee -a "$O/exact.txt" \
      || void "the arms differ on $b $cell"
  done
done
for b in default jcc32; do
  for cell in "${CELLS[@]}"; do
    read -r c route t rounds <<< "$cell"
    ROWS=1 SETTLE_MS=2000 "$B/ab-$b" "$B/in/$c.bz2" "$route" "$t" "$rounds" 0 | sed "s/^/$b $c /" >> "$O/rows.txt" \
      || void "a decode failed on $b $cell"
  done
done
uptime | tee -a "$O/machine.txt"
python3 "$HERE/i9/score.py" "$O/rows.txt" | tee "$O/summary.txt"
tail -1 "$O/summary.txt" > "$O/outcome.txt"
