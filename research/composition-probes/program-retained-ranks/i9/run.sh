#!/usr/bin/env bash
# bench-front-ranks-i9: README.md beside this file. `run.sh ROUNDS [validate]`
set -euo pipefail
rounds=$1 mode=${2:-}
here=research/composition-probes/program-retained-ranks/i9
export RUSTUP_TOOLCHAIN=1.99.1
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
W=$PWD/target/front-ranks
mkdir -p "$W"
align="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
ab() { echo "$W/$1/release/examples/ab"; }
builds() {
  cargo build -q --locked --release --target-dir "$W/default-base" --example ab
  cargo build -q --locked --release --target-dir "$W/default-ranks" --features front-ranks --example ab
  RUSTFLAGS=$align cargo build -q --locked --release --target-dir "$W/jcc32-base" --example ab
  RUSTFLAGS=$align cargo build -q --locked --release --target-dir "$W/jcc32-ranks" --features front-ranks --example ab
}
arms() { echo "mibz2-whole@$(ab "$1-base"),mibz2-whole@$(ab "$1-ranks")"; }
if [ "$mode" = validate ]; then
  python3 $here/score.py self-test
  builds
  for b in default jcc32; do "$(ab "$b-base")" validate --arms "$(arms "$b")" | tail -1; done
  exit 0
fi
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec > >(tee -a "$O/console.log") 2>&1
date -u +%FT%TZ > "$O/started.txt"
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
rustc -V | grep -q '^rustc 1\.99\.1 ' || { echo "rustc 1.99.1 is not installed"; exit 1; }
git rev-parse HEAD | tee "$O/commit.txt"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"
builds
cargo build -q --locked --release --target-dir "$PWD/target" --example windows --example cut
# the new front is in the flagged builds and in no other, and is the AVX2 one
for b in default jcc32; do
  for s in base ranks; do
    objdump -d -C --no-show-raw-insn "$(ab "$b-$s")" > "$W/dis.txt"
    python3 $here/score.py machine-code "$s" "$W/dis.txt" | tee -a "$O/machine-code.txt"
    sha256sum "$(ab "$b-$s")" >> "$O/binaries.sha256"
  done
done
rm "$W/dis.txt"
dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
  git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
    && git archive origin/bench-data "$dir" | tar -x || true
fi
python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
ddir=$(python3 -c 'import json; print(json.load(open("bench/wikidata-distinct.json"))["chunks_dir"])')
python3 bench/wikidata_distinct.py fetch bench/wikidata-distinct.json "$ddir" | tee "$O/distinct-source.txt"
C=$W/corpora-${O##*/}
mkdir "$C"
python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$C/wikidata.bz2" > "$O/windows.txt"
cat "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" > "$C/wikidata-x4.bz2"
python3 bench/wikidata_distinct.py build bench/wikidata-distinct.json "$ddir" "$PWD/target/release/examples/cut" "$C/wikidata-distinct.bz2"
"$(ab default-base)" gen "$C" 16 > "$O/gen.txt"
files=()
for c in wikidata-x4 wikidata-distinct wikidata text runs pattern records random; do files+=("$C/$c.bz2"); done
sha256sum "${files[@]}" > "$O/inputs.sha256"
"$(ab default-base)" env > "$O/env.json"
lscpu > "$O/lscpu.txt"
for b in default jcc32; do
  "$(ab "$b-base")" run "$O/runs-$b.jsonl" --arms "$(arms "$b")" --threads 10 --rounds "$rounds" \
    --settle 2 --unpinned --prespin-ms 100 --sysfs-state "${files[@]}"
done
python3 $here/score.py judge "$O" --rounds "$rounds" | tee "$O/verdict.txt" || echo "VOID: verdict.txt says why; the bundle is kept"
date -u +%FT%TZ > "$O/finished.txt"
bash bench/bundle.sh "$O"
