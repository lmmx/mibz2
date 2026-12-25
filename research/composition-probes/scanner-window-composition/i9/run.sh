#!/usr/bin/env bash
# bench-scanner-window-composition-i9 (claim scanner-adaptive-seam-composed): the scanner's in-place
# input window, with and without #3923's whole-block pool chosen from the first block's header.
# README.md beside this file holds the cells, the reading and the predictions. Research only.
#   run.sh            build both arms, make the inputs, time and score
#   run.sh build DIR  build both arms' programs into DIR only (the dry run)
set -euo pipefail
BASE=$(sed -n 's/^BASE=//p' research/composition-probes/scanner-input-window/child.sh)
ROOT=$PWD
HERE=$ROOT/research/composition-probes/scanner-window-composition/i9
W=$ROOT/target/scanner-window-composition-i9
B=$W/build

# base = BASE, window = this checkout, each with the pool's source (pool.patch) on top
build() {
  local out=$1 name commit tree
  mkdir -p "$out"
  git cat-file -e "$BASE^{commit}" 2> /dev/null || git fetch -q --no-tags --depth=1 origin "$BASE"
  for name in base window; do
    [ "$name" = base ] && commit=$BASE || commit=$(git rev-parse HEAD)
    tree=$W/tree-$name
    rm -rf "$tree"
    mkdir -p "$tree"
    git archive "$commit" -- src examples benches tests Cargo.toml Cargo.lock rust-toolchain.toml README.md | tar -x -C "$tree"
    patch -s -p1 -d "$tree" < "$HERE/pool.patch"
    (cd "$tree" && CARGO_TARGET_DIR="$B/$name" cargo build -q --release --locked --features stream-pool --example stream_pool)
    cp "$B/$name/release/examples/stream_pool" "$out/stream_pool-$name"
    rm -rf "$tree"
  done
}
if [ "${1:-}" = build ]; then
  build "$2"
  exit
fi

O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
I=$W/inputs
mkdir -p "$O" "$I"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
logger=$!
finish() {
  rc=$?
  [ -s "$O/outcome.txt" ] || echo "INCOMPLETE (exit $rc)" > "$O/outcome.txt"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$O" || rc=1
  exit "$rc"
}
trap finish EXIT
void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

git rev-parse HEAD | tee "$O/commit.txt"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
(cd "$HERE" && sha256sum --check --quiet registered.sha256) || void "a registered file changed"
rustc -vV > "$O/toolchain.txt"
{ lscpu; lscpu -e; uptime; grep Cpus_allowed_list /proc/self/status; } > "$O/machine.txt" 2>&1 || true
build "$O"
sha256sum "$O"/stream_pool-* | tee "$O/binaries.sha256"
mv "$O"/stream_pool-* "$B/"

# The inputs: the pinned Wikidata corpus and distinct blocks from the bench-data branch
field() { python3 -c 'import json,sys; print(json.load(open("bench/wikidata.json"))[sys.argv[1]])' "$1"; }
P=prefix/wikidata-20261214
if ! ls "$P"/c00.bin "$P"/c01.bin "$P"/c02.bin > /dev/null 2>&1 || ! ls "$(field windows_dir)"/*.bin > /dev/null 2>&1; then
  git fetch -q origin bench-data:refs/remotes/origin/bench-data
  git archive origin/bench-data "$(field windows_dir)" "$P/c00.bin" "$P/c01.bin" "$P/c02.bin" | tar -x
fi
CARGO_TARGET_DIR="$B/tools" cargo build -q --release --locked --example windows --example cut
if [ "$(sha256sum < corpora/wikidata.bz2 2> /dev/null | cut -d' ' -f1)" != "$(field corpus_sha256)" ]; then
  mkdir -p corpora
  python3 bench/wikidata.py build bench/wikidata.json "$(field windows_dir)" "$B/tools/release/examples/windows" corpora/wikidata.bz2
fi
python3 "$HERE/i9.py" inputs "$I" "$B/tools/release/examples/cut" "$P/c00.bin" "$P/c01.bin" "$P/c02.bin" > "$O/inputs.sha256" \
  || void "an input is not the pinned one"

python3 "$HERE/i9.py" run "$O" "$I" "$B/stream_pool-base" "$B/stream_pool-window"
uptime | tee -a "$O/machine.txt"
python3 "$HERE/i9.py" score "$O"
