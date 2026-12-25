#!/usr/bin/env bash
# bench-stream-pool-predict-i9 (investigation decoder-composition--stream-source-pool): the
# whole-block pool or today's stream decoder, as the first block's header says, against BzReader::parallel
# over the same file. README.md here holds the cells, rule and predictions. Research only.
set -euo pipefail
export RUSTUP_TOOLCHAIN=1.99.1
ROOT=$PWD
HERE=$ROOT/research/composition-probes/stream-source-pool
W=$ROOT/target/stream-pool-predict-i9
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
B=$W/build
I=$W/inputs
mkdir -p "$O" "$B"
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
rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
rustc -vV > "$O/toolchain.txt"
{ lscpu; lscpu -e; uptime; grep Cpus_allowed_list /proc/self/status; } > "$O/machine.txt" 2>&1 || true

# The inputs: the pinned Wikidata corpus and distinct chunks from the bench-data branch
build() { env ${2:+RUSTFLAGS="$2"} CARGO_TARGET_DIR="$B/$1" cargo build -q --release --features stream-pool "${@:3}"; }
build default "" --example stream_pool --example windows --example cut
build jcc32 "-C llvm-args=-x86-branches-within-32B-boundaries" --example stream_pool
for b in default jcc32; do cp "$B/$b/release/examples/stream_pool" "$B/stream_pool-$b"; done
sha256sum "$B"/stream_pool-* | tee "$O/binaries.sha256"
field() { python3 -c 'import json,sys; print(json.load(open("bench/wikidata.json"))[sys.argv[1]])' "$1"; }
P=prefix/wikidata-20261214
if ! ls "$P"/c0[012].bin > /dev/null 2>&1 || ! ls "$(field windows_dir)"/*.bin > /dev/null 2>&1; then
  git fetch -q origin bench-data:refs/remotes/origin/bench-data
  git archive origin/bench-data "$(field windows_dir)" "$P/c00.bin" "$P/c01.bin" "$P/c02.bin" | tar -x
fi
if [ "$(sha256sum < corpora/wikidata.bz2 2> /dev/null | cut -d' ' -f1)" != "$(field corpus_sha256)" ]; then
  mkdir -p corpora
  python3 bench/wikidata.py build bench/wikidata.json "$(field windows_dir)" "$B/default/release/examples/windows" corpora/wikidata.bz2
fi
python3 "$HERE/i9.py" inputs "$I" "$B/default/release/examples/cut" "$P/c00.bin" "$P/c01.bin" "$P/c02.bin" > "$O/inputs.sha256" \
  || void "an input is not the pinned one"
# (two more, reported and not judged: the release-scaling input, and Wikidata followed by text)
cp corpora/wikidata.bz2 "$I/wikidata-x1.bz2"
cat corpora/wikidata.bz2 "$I/text-x8.bz2" > "$I/mixed.bz2"
sha256sum "$I/wikidata-x1.bz2" "$I/mixed.bz2" >> "$O/inputs.sha256"

python3 "$HERE/predict/i9.py" run "$O" "$I" "$B/stream_pool-default" "$B/stream_pool-jcc32"
uptime | tee -a "$O/machine.txt"
python3 "$HERE/predict/i9.py" score "$O"
