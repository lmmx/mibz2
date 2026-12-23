#!/usr/bin/env bash
# run.sh: the frozen VM stage (PREDICTION.md). From the repository root, with corpora/ made
# (bench/corpus.sh for wikidata.bz2, then x4 = four copies; gen-text.sh corpora/text).
# Builds the hooked base worktree, the harness in both builds, then: exactness, malformed, timing.
set -euo pipefail
D=research/explorations/consume-in-worker-cache
BASE=${BASE:-2e84279f5ec1}
WT=${WT:-target/ciwc-hooked}
ROUNDS=${ROUNDS:-15}
[ -d "$WT" ] || { git worktree add -q "$WT" "$BASE"; git -C "$WT" apply "$PWD/$D/hook.patch"; }
ln -sfn "$(cd "$WT" && pwd)" "$D/harness/mibz2-hooked"
(cd "$D/harness" && cargo build --release --target-dir target/default)
(cd "$D/harness" && RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release --target-dir target/jcc32)
mkdir -p "$D/results"
for build in default jcc32; do
  bin="$D/harness/target/$build/release/ciwc"
  for corpus in wikidata-x4 text/text-x4; do
    name=$(basename "$corpus")
    for w in 1 2 4; do
      for c in hash nl tok; do
        "$bin" time "corpora/$corpus.bz2" "$w" "$ROUNDS" "$c" \
          | sed "s/^/$build\t$name\t/" | tail -n +2 >> "$D/results/timing.tsv"
      done
    done
  done
done
