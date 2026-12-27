#!/usr/bin/env bash
# bench-stream-shared-i9 (investigation decoder-composition--stream-source-pool): the
# release-scaling contract on BzReader::parallel's whole-block pool against its merge base, then
# the files, placement and thread counts that contract does not have. README.md here holds the rule.
set -euo pipefail
# (rust-toolchain.toml pins the compiler; release_preflight.py refuses any RUSTUP_, CARGO_ or RUST override)
ROOT=$PWD
HERE=$ROOT/research/composition-probes/stream-source-pool
W=$ROOT/target/stream-shared-i9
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
EV=$(python3 -c 'import sys; sys.path.insert(0, sys.argv[1]); import i9; print(i9.placement.EVENTS)' "$HERE/shared")
perf stat -x , -e "$EV" true 2>&1 | grep -q "^[0-9]" || void "perf counts nothing here"
rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
{ lscpu; lscpu -e; uptime; grep Cpus_allowed_list /proc/self/status; } > "$O/machine.txt" 2>&1 || true
BASE=$(cat "$HERE/shared/base.txt")
git cat-file -e "$BASE^{commit}" 2> /dev/null || git fetch -q --depth=1 origin "$BASE"

# 1. The builds and inputs of the other cells, every input checked before anything is timed
CARGO_TARGET_DIR="$B/default" cargo build -q --release --example stream_pool --example windows --example cut --example ab
RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries" CARGO_TARGET_DIR="$B/jcc32" cargo build -q --release --example stream_pool
E=$B/default/release/examples
sha256sum "$B"/{default,jcc32}/release/examples/stream_pool | tee "$O/binaries.sha256"
field() { python3 -c 'import json,sys; print(json.load(open("bench/wikidata.json"))[sys.argv[1]])' "$1"; }
P=prefix/wikidata-20261214
if ! ls "$P"/c0[012].bin > /dev/null 2>&1 || ! ls "$(field windows_dir)"/*.bin > /dev/null 2>&1; then
  git fetch -q origin bench-data:refs/remotes/origin/bench-data
  git archive origin/bench-data "$(field windows_dir)" "$P/c00.bin" "$P/c01.bin" "$P/c02.bin" | tar -x
fi
if [ "$(sha256sum < corpora/wikidata.bz2 2> /dev/null | cut -d' ' -f1)" != "$(field corpus_sha256)" ]; then
  mkdir -p corpora
  python3 bench/wikidata.py build bench/wikidata.json "$(field windows_dir)" "$E/windows" corpora/wikidata.bz2
fi
python3 "$HERE/i9.py" inputs "$I" "$E/cut" "$P/c00.bin" "$P/c01.bin" "$P/c02.bin" > "$O/inputs.sha256" \
  || void "an input is not the pinned one"
cp corpora/wikidata.bz2 "$I/wikidata-x1.bz2"
# (the contract's own text file: the pinned v0.5.22 text, which the generator replaces with this checkout's
# where git lacks that commit, so it is fetched, and the hash decides)
git cat-file -e "v0.5.22^{commit}" 2> /dev/null || git fetch -q --depth=1 origin refs/tags/v0.5.22:refs/tags/v0.5.22
rm -rf "$I/gen" && mkdir "$I/gen"
"$E/ab" gen "$I/gen" 4
mv "$I/gen/text.bz2" "$I/text-x1.bz2"
rm -rf "$I/gen"
TEXT=dfdb0c7c4c1fc17ec6f317c4be87aba1cfbc9aa3fc25a6ef81779f56e13b034c
echo "$TEXT  $I/text-x1.bz2" | sha256sum -c - || void "text-x1 is not the pinned text"
cat corpora/wikidata.bz2 "$I/text-x8.bz2" > "$I/mixed.bz2"
sha256sum "$I/wikidata-x1.bz2" "$I/mixed.bz2" "$I/text-x1.bz2" >> "$O/inputs.sha256"

# 2. The release-scaling contract, by the release gate's own code and judge
mkdir "$O/contract"
python3 bench/release_preflight.py run --out "$O/contract" --rounds 12 --candidate "$(git rev-parse HEAD)" --base "$BASE" \
  || echo "the contract's judge did not pass"
[ -s "$O/contract/preflight.json" ] || void "the contract's run did not finish"
grep -qx "corpus_text_sha256=$TEXT" "$O/contract/inputs.txt" || void "the contract timed another text"

# 3. The other cells
python3 "$HERE/shared/i9.py" run "$O" "$I" "$E/stream_pool" "$B/jcc32/release/examples/stream_pool"
uptime | tee -a "$O/machine.txt"
python3 "$HERE/shared/i9.py" score "$O"
python3 - "$O" <<'PY'
import json, sys
from pathlib import Path
o = Path(sys.argv[1])
p = json.loads((o / "contract/preflight.json").read_text())
c = "PASS" if p["valid"] and p["pass"] else "FAIL" if p["valid"] else "INVALID"
line = f"CONTRACT {c}; CELLS " + (o / "verdict.txt").read_text().strip().removeprefix("VERDICT ")
(o / "outcome.txt").write_text(line + "\n")
print(line)
PY
