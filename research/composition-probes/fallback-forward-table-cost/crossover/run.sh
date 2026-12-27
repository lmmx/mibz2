#!/usr/bin/env bash
# bench-fallback-crossover-i9: README.md beside this file. `run.sh ROUNDS [validate]`
set -euo pipefail
rounds=$1 mode=${2:-}
here=research/composition-probes/fallback-forward-table-cost/crossover
adopt=${here%/*}/adopt
export RUSTUP_TOOLCHAIN=1.99.1
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
W=$PWD/target/fallback-crossover
mkdir -p "$W"
align="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
ab() { echo "$W/$1/release/examples/ab"; }
build() { cargo build -q --locked --release --target-dir "$W/$1" "${@:2}" --example ab; }
builds() {
  build default-base
  build default-cand --features forward-fallback
  RUSTFLAGS=$align build jcc32-base
  RUSTFLAGS=$align build jcc32-cand --features forward-fallback
  # the base again under another path, for the base-against-itself cells
  mkdir -p "$W/default-twin/release/examples"
  cp "$(ab default-base)" "$(ab default-twin)"
}
# arms BUILD DECODER SIDE...: the base, its copy, or the candidate at a crossover
arms() {
  local b=$1 d=$2 a='' s
  shift 2
  for s in "$@"; do
    case $s in
      base | twin) a+=,$d@$(ab "$b-$s") ;;
      *) a+=,$d+crossover-$s@$(ab "$b-cand") ;;
    esac
  done
  echo "${a#,}"
}
if [ "$mode" = validate ]; then
  python3 $here/score.py self-test
  builds
  for b in default jcc32; do
    for d in mibz2 mibz2-whole; do
      "$(ab "$b-cand")" validate --arms "$(arms "$b" "$d" base 2250000 3150000 0)" | tail -1
    done
  done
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
for b in default jcc32; do
  for s in base cand; do
    objdump -d -C --no-show-raw-insn "$(ab "$b-$s")" > "$W/dis.txt"
    python3 $adopt/score.py machine-code "$s" "$W/dis.txt" | tee -a "$O/machine-code.txt"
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
"$(ab default-base)" gen "$C" > "$O/gen.txt"
cp research/composition-probes/whole-pool-parallel-copy/text-x8.bz2 "$C/"
python3 $adopt/inputs.py mixed "$C/mixed.bz2"
# a secondary target, from a public server: without it the run goes on and says so
python3 $adopt/inputs.py enwiki "$W/enwiki" "$PWD/target/release/examples/windows" "$C/enwiki.bz2" \
  || { rm -f "$C/enwiki.bz2"; echo "enwiki could not be had: its cells are left out"; }
sha256sum "$C"/*.bz2 > "$O/inputs.sha256"
# (refused here, nothing has been timed)
sums=$PWD/$adopt/corpora.sha256
(cd "$C" && sha256sum --quiet -c "$sums") || { echo "an input is not the registered one"; exit 1; }
"$(ab default-base)" env > "$O/env.json"
lscpu > "$O/lscpu.txt"
n=0
while read -r b place decoder threads times sides corpora; do
  how=(--spread --hold-cpu auto --hold-max-threads 10)
  [ "$place" = spread ] || how=(--unpinned --prespin-ms 100)
  files=()
  for c in $corpora; do [ ! -e "$C/$c.bz2" ] || files+=("$C/$c.bz2"); done
  n=$((n + 1))
  [ ${#files[@]} -gt 0 ] || continue
  # shellcheck disable=SC2086
  "$(ab "$b-cand")" run "$O/runs-$b-$place-$n.jsonl" --arms "$(arms "$b" "$decoder" ${sides//,/ })" --threads "$threads" \
    --rounds "$times" --settle 1 "${how[@]}" "${files[@]}" < /dev/null
done < <(python3 $here/score.py grid --rounds "$rounds")
python3 $here/score.py judge "$O" --rounds "$rounds" | tee "$O/verdict.txt" || echo "VOID: verdict.txt says why; the bundle is kept"
date -u +%FT%TZ > "$O/finished.txt"
bash bench/bundle.sh "$O"
