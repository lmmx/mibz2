# Reproducing the checkpoint

## Check without building or benchmarking

Run from this branch's root. Python 3.12.14 and NumPy 2.3.5 were
used. Leave assertions on. These checks do not need a GitHub session,
workstation or decoder build.

```sh
set -euo pipefail
P="$PWD/research/composition-probes/stream-decode-footprint"
python3 "$P/audit.py"
```

The audit joins the original evacuation ledger, checks all object
aggregates, page and link bounds, coverage, recovery witnesses, cache
and instruction totals, then reconstructs the exact order of both
experiments, every hash, every paired interval and both missed gates.
[Expected stdout](results/audit.txt). Read the raw TSV with a TSV
parser, including the quotes around some structured error strings.
`inputs.tsv` is headerless with name, input SHA-256, output length and
output SHA-256. The other TSVs have headers.

## Inputs and receipt pins

The remaining sections are **replication instructions**. The recorded
investigation has stopped. Use a separate checkout at the checkpoint,
with the named Git objects present. The scripts that generate tables
write into that checkout's `results/`. Never overwrite the record on
the evidence branch. Use the Linux x86-64 default features, AVX2, BMI2,
LZCNT, POPCNT, Rust 1.99.1 (58cf8f9c3, LLVM 23.1.1), Cargo 1.99.1,
GNU binutils 2.44, lbzip2 2.5 and the locked Cargo cache. The timing
host used Linux 6.18.64, KVM, Xeon Platinum 8573C, five visible CPUs
and a 400000/100000 quota. Binary hashes can depend on absolute paths
and debug metadata. Compare flags, sources and normalized bodies too.

| Git object | Use |
|---|---|
| `139e39d32f452fc86df4fcc0b93f2b9b2301da32` | published v0.5.42, every paid export |
| `72bb0fabd26781f12c0c9c7cc8598c03509d038f` | journal base, projectors, prior ledger and harness data |
| `21f17ee6f953542e4b5af5fb3642739f47c90245` | bench-data, exact ×1 windows and separate h06 prefix |
| `cb773e76297ebe296165fe60d101d5a516e84433` | evidence, final batch bundle, both scaling archives and calibration |

`receipts.py` checks each outer SHA-256 and the four inner #4199 JSON
digests, finality, machine affinity, uniqueness, row count, termination,
hash agreement and release calibration pin. `plan_review.py` additionally
needs the research pins in [QUALIFICATION.md](QUALIFICATION.md) and the
first attempt `7cd5ba61c667f8ca0e67d969c1356f7a295a3368`. It assembles
the **other** project's stock and patched sources in a temporary
directory, checks identities, then exercises the pinned Python scorer
on synthetic data. It never invokes the launcher or requests a slot.

```sh
W=$(mktemp -d)
mkdir -p "$W/bin" "$W/profiles" "$W/census/wikidata" "$W/census/text"
python3 "$P/receipts.py"
if ! test -f corpora/wikidata.bz2; then
    mkdir -p corpora
    git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 |
        tar -x -C "$W"
    cargo build --offline --locked --release --example windows
    python3 bench/wikidata.py build bench/wikidata.json "$W/windows/wikidata-20261019" \
        target/release/examples/windows corpora/wikidata.bz2
fi
python3 "$P/corpora.py" "$W/corpus" > "$W/inputs.tsv"
cmp "$W/inputs.tsv" "$P/results/inputs.tsv"
python3 "$P/plan_review.py"
```

## Separate diagnostic builds

`stage.py` writes only to a new directory. The dump captures the
queue stream, sealed permutation, bands, dictionary and LF table. Its
probe inserts logging in hot functions. The timings build has no dump.
Neither is a paid arm. Round zero of each timer series is warmup.
The call totals are sums of worker elapsed intervals, including stalls
and nested events. Do not add them or treat them as sampled CPU.

```sh
build_probe() {
    (cd "$1" && CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
        CARGO_TARGET_DIR="$W/build-dump" cargo build --offline --locked --release --example reader)
    cp "$W/build-dump/release/examples/reader" "$W/bin/$2"
}
for mode in dump times; do
    python3 "$P/stage.py" "$W/$mode" --instrument "$mode"
    build_probe "$W/$mode" "$mode"
done
for k in wikidata text; do
    DUMP="$W/census/$k" "$W/bin/dump" "$W/corpus/$k.bz2" 10 65536 16777216 \
        > "$W/census/$k.out" 2> "$W/census/$k.log"
    cmp "$W/census/$k.out" "$W/corpus/$k"
done
for i in $(seq 0 8); do
    for k in wikidata text; do
        "$W/bin/times" "$W/corpus/$k.bz2" 2 65536 16777216 \
            > /dev/null 2> "$W/profiles/$k.$i.log"
    done
done
python3 "$P/census.py" "$W/census" "$W/profiles"
rustc --edition=2021 -O "$P/span.rs" -o "$W/span"
"$W/span" "$P/results/blocks.tsv" "$W/census" > "$P/results/span.tsv"
rustc --edition=2021 -O "$P/replay.rs" -o "$W/replay"
"$W/replay" "$P/results/blocks.tsv" "$W/census" "$W/dstl"
CARGO_TARGET_DIR="$W/proj" cargo build --manifest-path research/projectors/Cargo.toml \
    --offline --locked --release
python3 "$P/project.py" "$W"
python3 "$P/project.py" "$W" overlay
for arm in q overlay; do
    python3 "$P/witness.py" stage "$W/$arm-witness" "$arm"
    build_probe "$W/$arm-witness" "$arm-diag"
    python3 "$P/witness.py" test "$W" "$arm"
done
```

Each trace carries `dstl 1` records. The normal projector invocation
uses `cache --machine i9 --cores 10 --passes 2` with one log per
worker. The text group has eight logs. `text10` repeats two under
private mappings. `cold` is one pass, `equal` partitions L3,
`stagger` changes starting positions and `stream` adds stream prefetch.
In the latter the reported fills include additional prefetch activity.

## Independent paid builds, correctness and attribution

The two candidates never share a tree or final build cache. `build.sh`
builds the uninstrumented release example unchanged. It separately
links the raw-output checker against the same library. The control
export can omit `examples/reader.rs` since the check executable uses
the copy in this directory. The inventory excludes that optional file
after checking its identity. It hashes each sorted relative path,
a zero byte, then the binary SHA-256 of the file.

```sh
for arm in base q overlay; do
    python3 "$P/stage.py" "$W/$arm"
    if test "$arm" != base; then
        python3 "$P/apply_$arm.py" "$W/$arm"
    fi
    for layout in D J; do
        bash "$P/build.sh" "$W" "$arm" "$layout"
    done
done
python3 "$P/inventory.py" "$W"
for arm in q overlay; do
    python3 "$P/codegen.py" "$W" "$arm"
    python3 "$P/verify.py" "$W" "$arm"
    (cd "$W/$arm" && export CARGO_TARGET_DIR="$W/test-$arm" &&
        taskset -c 0-3 cargo test --release --offline --locked --lib -- --test-threads 3 &&
        taskset -c 0-3 cargo test --release --offline --locked \
            --test read_api --test reader_panic -- --test-threads 2)
done
cmp "$P/results/q-exact.tsv" "$P/results/overlay-exact.tsv"
python3 "$P/drift.py" "$W"
bash "$P/profile.sh" "$W" base-D q-D base-J q-J overlay-D overlay-J
python3 "$P/counts.py" "$W"
```

The affinity restriction above is only for the topology-sensitive Rust
test suite. [Original failure and full rerun](results/rust-tests.txt).
The Q counter witness is available via `--lib settled_ranks_recover_after_expansion -- --nocapture`.
Callgrind 3.24.0 uses a 32 KiB, 8-way I1 and D1 plus a 2 MiB, 16-way LL,
64-byte lines, branch simulation and fair scheduling. `counts.py` checks
each recorded executable's output and accounts for all cost entries.
`entry_*` rows are inclusive and can overlap. Other named groups
partition the self costs, including unknown functions under `remaining`.
No simulator wall time is used.

## Matched sampling protocol

The saved **raw** pairs are sufficient to rescore with `audit.py`.
For a separately authorized replication, use the following in a fresh
scratch directory containing the already verified builds and corpora.
The sampler fails closed if its output exists. Keep the host free of
concurrent profiling, compilation and tests. It launches a fresh
`ab child mibz2 THREADS FILE` per arm, with no affinity change.

```sh
for arm in q overlay; do
    python3 "$P/bench.py" "$W" "$arm"
    cp "$W/$arm-runs.tsv" "$P/results/"
    python3 "$P/score.py" "$arm"
done
python3 "$P/audit.py"
```

Use the frozen [order and evaluation rule](Q-PLAN.md). Wall, EOF and
CPU medians in the summary are in ms and `rss_kb` medians in MiB.
Raw timing rows are in seconds and KiB. AB and BA denote geometric
ratios conditional on the position of stock. The score reports extra
run-queue and sampler metrics only when all values are positive.
