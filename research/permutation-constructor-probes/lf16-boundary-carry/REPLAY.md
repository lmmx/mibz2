# Reproduce the LF16 receipt

The saved decisions can be checked offline. Run from the root using Python 3.12 with assertions enabled. This joins each timed process back to the ordered per-block keys of the untimed build, checks every stage sum, regenerates each decision and checks the held panel and transcript digests.

```sh
set -eu
P=$PWD/research/permutation-constructor-probes/lf16-boundary-carry
python3 "$P/audit.py"
for v in oracle carry cuts; do python3 "$P/prices.py" "$P/results" "$v"; done
python3 "$P/traffic.py"
```

## Building fresh readers

Use Linux x86-64, rustc 1.99.1, no RUSTFLAGS, binutils, bzip2, lbzip2 2.5, GNU patch, curl, taskset with CPU 0 available and CLK_TCK = 100. Each build uses a new destination. Keep the repository version of tiled-lf16 at the pinned source. Some of the original commits are on PR heads because merges are squashed. The inputs generator needs its two neighboring range manifests and the pinned Rust source for the source guard. Create a separate tree with an exact copy of each. The journal generator reads git history, so leave its working directory in a worktree. Here the shell first fetches the PR heads if necessary and then uses a detached worktree for the corpus.

```sh
P=$PWD/research/permutation-constructor-probes/lf16-boundary-carry
B=$(mktemp -d)
B=$(realpath "$B")
BASE=371555799c7d587f57388020af37941104d6e313
DRIVER=f59ba1cd8f469e4831de0a7a4b8edf6bff66d4d1
git fetch origin refs/pull/3509/head refs/pull/3923/head refs/pull/4031/head
git fetch origin bench-data:refs/remotes/origin/bench-data
git worktree add --detach "$B/corpus" "$BASE"
git archive "$DRIVER" research/composition-probes/fallback-page-links | tar -xf - -C "$B/corpus"
git archive origin/bench-data windows/wikidata-20261019 | tar -xf - -C "$B"
mkdir -p "$B/data" "$B/results"
(
    cd "$B/corpus"
    D=$PWD/research/composition-probes/fallback-page-links
    cargo build --locked --release --example windows
    python3 "$D/inputs.py" "$B/data" train
    python3 "$D/inputs.py" "$B/data" held
    python3 bench/wikidata.py build bench/wikidata.json "$B/windows/wikidata-20261019" \
        target/release/examples/windows "$B/data/wikidata.bz2"
    for x in text wiki pattern phase source held random wikidata; do
        lbzip2 -dc -n2 "$B/data/$x.bz2" > "$B/data/$x.out"
    done
    (cd "$B/data" && sha256sum -c "$D/results/corpora.sha256")
)
python3 "$P/controls.py" "$B/data" "$B/corpus/target/release/examples/windows"
(cd "$B/data" && sha256sum -c "$P/results/fresh.sha256")
```

For offline replay of a rotated English Wikipedia dump, first supply the pinned raw e00–11, h00–11 and u00–11 ranges in the data directory. See [the new manifest](results/controls.txt) and the enwiki-fallback-route and front-written-rank-table manifests under research/composition-probes. Verify every digest before continuing. The random bytes use Python's deterministic seed and the source and docs inputs are fixed to the release tree.

```sh
for v in base-clock dynamic-clock dynamic-check carry-check carry-clock cuts-check cuts-clock; do
    python3 "$P/build.py" "$B" "$v"
done
python3 "$P/kernels.py" "$B/base-clock" "$B/dynamic-clock" "$B/carry-clock" "$B/cuts-clock"
for v in dynamic carry cuts; do
    python3 "$P/edges.py" "$B" "$v"
    python3 "$P/compare.py" "$B" train "$v"
    python3 "$P/compare.py" "$B" corrupt "$v"
done
python3 "$P/cancel.py" "$B"
python3 "$P/compare.py" "$B" held dynamic carry cuts
```

Check cancellation by observed results. Canceled internal work can vary. The old attribution diagnostic before adding a post-result join is preserved at 1d7b404a5bb8000c1fe4ac0229956dee6c5e8f75 in this PR's history. The joined experiment does not alter any timed build.

## Original timing commands

These commands document the three **separate** stages. The original price came before either new builder and the second design came after scoring the first. Execute only to reproduce a comparison, with no concurrent local load. Reproduction cannot overturn a frozen stop. All quoted comparisons score the saved rows above. Use a fresh results directory for new measurements.

```sh
for v in oracle carry cuts; do
    python3 "$P/stages.py" "$B" "$B/results" "$v"
    python3 "$P/prices.py" "$B/results" "$v"
done
```

The whole-reader TSV includes elapsed ns, worker argument, full output length, 10 ms process ticks, minor faults, peak RSS in KiB and C, E, C-wall, E-wall in ns. The block TSV gives the ordered key, the same four clocks for each eligible call and capacities in bytes. The held comparisons deliberately retain no timings.
