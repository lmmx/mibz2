#!/usr/bin/env bash
# bench-one-construction-i9: v0.5.35 against the two commits of "one construction a block"
# (PREDICTIONS.md here, frozen before this ran). run.sh [validate]
set -euo pipefail
mode=${1:-run}
here=$(cd "$(dirname "$0")" && pwd)
BASE=de62367f42d7912b58bc93cbffe32e556aa2a11a # v0.5.35
ONE=c797168f3ebf026cb4a5b6009ec399f76a66fcf2 # one construction a block, and long runs declined early: no block changes route
BOTH=925fb4e7c58c0be7daf5e517ff04663d41f7ea08 # and Cap::dense at 0.30 n
W=$PWD/target/one-construction-i9
mkdir -p "$W/corpora"
python3 -B "$here/score.py" --selftest

for p in "$BASE" "$ONE" "$BOTH"; do
  git cat-file -e "$p^{commit}" 2> /dev/null || git fetch -q --no-tags --depth=1 origin "$p"
done
builds=(default jcc32)
[ "$mode" = validate ] && builds=(default)
for arm in base one both; do
  case $arm in base) p=$BASE ;; one) p=$ONE ;; both) p=$BOTH ;; esac
  src=$W/src-${p:0:12}
  if [ ! -e "$src/.staged" ]; then
    rm -rf "$src"
    mkdir -p "$src"
    git archive "$p" src examples/bzcat.rs Cargo.toml Cargo.lock README.md benches tests examples rust-toolchain.toml | tar -x -C "$src"
    cp "$here/fresh.rs" "$src/examples/fresh.rs"
    touch "$src/.staged"
  fi
  for b in "${builds[@]}"; do
    flags=
    [ "$b" = jcc32 ] && flags="-C llvm-args=-x86-branches-within-32B-boundaries"
    d=$W/bin/$arm-$b
    if [ ! -x "$d/fresh" ]; then
      mkdir -p "$d"
      RUSTFLAGS=$flags cargo build -q --locked --release --manifest-path "$src/Cargo.toml" \
        --target-dir "$W/target-$b" --example fresh
      cp "$W/target-$b/release/examples/fresh" "$d/fresh"
    fi
  done
done

# source and JSON text from v0.5.35's own tree: the same bytes wherever this runs
code() { git ls-tree -r --name-only "$BASE" -- "$@" | LC_ALL=C sort; }
if [ ! -s "$W/corpora/rust.bz2" ]; then
  git archive "$BASE" $(code src examples tests benches | grep '\.rs$') | tar -xO | bzip2 -9 > "$W/corpora/rust.one"
  cat "$W/corpora/rust.one"{,,,,,,,} > "$W/corpora/rust.bz2"
fi
if [ ! -s "$W/corpora/json.bz2" ]; then
  git archive "$BASE" $(code research bench | grep '\.json$') | tar -xO | head -c 40000000 | bzip2 -9 > "$W/corpora/json.one"
  cat "$W/corpora/json.one"{,,,} > "$W/corpora/json.bz2"
fi
guards=(research/composition-probes/whole-pool-parallel-copy/text-x8.bz2
  research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
  research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2
  research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2
  research/pooled-division/corpora/records.bz2
  research/pooled-division/corpora/random.bz2)
if [ "$mode" = validate ]; then
  mkdir -p "$W/bin"
  for a in base one both; do [ -e "$W/bin/$a-jcc32" ] || ln -s "$a-default" "$W/bin/$a-jcc32"; done
  python3 -B "$here/run.py" "$W/validate.jsonl" 4 1 "$W/bin" "$W/corpora/rust.bz2" "$W/corpora/json.bz2" "${guards[@]}"
  rm -f "$W"/bin/*-jcc32
  echo "validate-bench-one-construction-i9: builds, exact outputs in every arm, scorer"
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
C=$W/corpora
if ! (cd "$C" && sha256sum --check --quiet "$here/inputs.sha256") 2> /dev/null; then
  cargo build -q --locked --release --example windows --example cut
  dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  ddir=$(python3 -c 'import json; print(json.load(open("bench/wikidata-distinct.json"))["chunks_dir"])')
  git fetch -q --depth=1 origin bench-data:refs/remotes/origin/bench-data
  python3 bench/wikidata.py fetch bench/wikidata.json "$dir" > /dev/null
  python3 bench/wikidata.py build bench/wikidata.json "$dir" target/release/examples/windows "$C/x1.bz2"
  cat "$C"/x1.bz2{,,,} > "$C/wikidata-x4.bz2"
  python3 bench/wikidata_distinct.py fetch bench/wikidata-distinct.json "$ddir" > /dev/null
  cat "$ddir"/c0{0,1,2,3}.bin > "$C/head.bin"
  target/release/examples/cut "$C/head.bin" "$C/wikidata-distinct-1200.bz2" 1200
  rm "$C/head.bin"
  (cd "$C" && sha256sum --check --quiet "$here/inputs.sha256")
fi
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
trap 'bash bench/bundle.sh "$O"' EXIT
git rev-parse HEAD > "$O/commit.txt"
sha256sum "$W"/bin/*/fresh "$C"/*.bz2 "${guards[@]}" > "$O/inputs.txt"
# machine-code parity: the same target features, and the walk both arms run, in every binary
for f in "$W"/bin/*/fresh; do
  n=$(basename "$(dirname "$f")")
  objdump -d --no-show-raw-insn "$f" | grep -oE '\b(vpshufb|pclmulqdq|vpclmulqdq|pdep|pext|vmovdqu|zmm[0-9]+)\b' | sort | uniq -c > "$O/insns-$n.txt"
done
sleep 5
python3 -B "$here/run.py" "$O/runs.jsonl" 10 20 "$W/bin" "$C/wikidata-x4.bz2" "$C/wikidata-distinct-1200.bz2" "$C/rust.bz2" "$C/json.bz2" "${guards[@]}"
python3 -B "$here/score.py" "$O/runs.jsonl" | tee "$O/score.txt"
