# Reproduce the price

For the recorded result, run the following from the repository root. The report checks all component sums against the per-block logs and the ordered (length, record count, primary) sequences against the separate census, including repeated input streams.

```sh
P=$PWD/research/composition-probes/forward-psi-lines
python3 "$P/price.py"
```

## Fresh reconstruction

Use Python 3.12 with assertions, x86-64 Linux with taskset CPU 0, 100 ticks/s, Rust 1.99.1, no RUSTFLAGS, tar, curl, binutils, bzip2 and lbzip2. The scripts use pinned commit objects for three previous PRs, including #195 which was closed, and #3923 only for the journal inputs. Fetch their heads if necessary. Stock and historical will be built from the same archived 10ffe9de1 tree. Keep a full-history clone and the release version of the English Wikipedia manifests. These commands only need training inputs.

```sh
set -eu
P=$PWD/research/composition-probes/forward-psi-lines
V=$(mktemp -d)
V=$(realpath "$V")
mkdir "$V/results"
git fetch origin refs/pull/195/head refs/pull/3923/head refs/pull/4031/head refs/pull/4033/head
git worktree add --detach "$V/corpus" 10ffe9de12b672823eb9a4553def8b89d1656371
git archive f59ba1cd8f469e4831de0a7a4b8edf6bff66d4d1 research/composition-probes/fallback-page-links | tar -xf - -C "$V/corpus"
(
    cd "$V/corpus"
    D=$PWD/research/composition-probes/fallback-page-links
    cargo build --locked --release --example windows
    python3 "$D/inputs.py" "$V/data" train
    for x in text wiki pattern; do
        lbzip2 -dc -n2 "$V/data/$x.bz2" > "$V/data/$x.out"
    done
    (cd "$V/data" && grep -E '  (text|pattern|wiki)\.' "$D/results/corpora.sha256" | sha256sum -c -)
)
for arm in historical base census; do
    python3 "$P/oracle.py" "$V" "$arm"
done
python3 "$P/identity.py" "$V/base-clock" "$V/historical-clock"
python3 "$P/study.py" "$V" "$V/results" counts
python3 "$P/study.py" "$V" "$V/results" historical
python3 "$P/price.py" "$V/results"
```

For offline replay before the inputs step, put the e00 through e11 raw 2 MB ranges in the data directory. If Wikimedia has rotated the 20261201 dump, check the [original manifest](../enwiki-fallback-route/results/windows.tsv) against stored copies. The measured readers also verify the full output of every invocation. The archived readings stay fixed across later reproduction attempts.

The [identity log](results/identity.txt) records the two actual binaries. Addresses and executable digests can depend on directory and toolchain. The stock AVX2 fill and 32-lane room walk remain present for ordinary paths in the historical build. The in-reader dispatch plus the ordered keys and the separate historical constructor and room-walk symbols identify the exercised path.
