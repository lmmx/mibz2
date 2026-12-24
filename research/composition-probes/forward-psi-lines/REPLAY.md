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

## Complete the structural and paid comparisons

The fixed observations require only Python with assertions to rescore. Use a temporary directory for output. The last command uses the archived uninstrumented comparisons.

```sh
set -eu
P=$PWD/research/composition-probes/forward-psi-lines
R=$P/results
T=$(mktemp -d)
python3 "$P/price.py" > "$T/price.txt"
python3 "$P/relay_price.py" > "$T/relay.txt"
python3 "$P/repair_price.py" > "$T/repair-price.txt"
for b in relay strip; do
    python3 "$P/score.py" "$R" "$b" > "$T/$b-paid.txt"
done
python3 "$P/stream.py" report train "$R/train.tsv" > "$T/train.txt"
for file in "$T"/*.txt; do cmp "$file" "$R/${file##*/}"; done
```

For new measurements continue in the original disposable V from above. Build the diagnostic and paid versions separately. GNU patch, gcc-compatible binutils and rustfmt were available here. The first decision stopped the direct exits and used only their counts. The next decision used the original observations plus the per-tile count log. The scorer for the final intervention, repair_price.py, deliberately reads the original observations in its own results directory.

```sh
python3 "$P/relay_count.py" "$V" "$V/results"
python3 "$P/relay_price.py" "$V/results"
for b in relay strip; do
    m=$V/tests-$b
    mkdir "$m"
    cp "$P/exercise.rs" "$m/"
    if [ "$b" = strip ]; then
        patch --fuzz=0 -s -o "$m/forward.rs" "$P/forward.rs" "$P/strip.patch"
    else
        cp "$P/forward.rs" "$m/"
    fi
    rustc --edition 2021 -O --test -Coverflow-checks=yes -Cdebug-assertions=yes "$m/exercise.rs" -o "$m/verify"
    "$m/verify" --test-threads=1 --nocapture
    for kind in check clock; do
        python3 "$P/paid.py" "$V" "$b-$kind"
        cmp "$m/forward.rs" "$V/copy-$b-$kind/src/bwt/forward.rs"
    done
    python3 "$P/checks.py" "$V" train "$b" > "$V/results/$b-checks.txt"
    python3 "$P/checks.py" "$V" corrupt "$b" >> "$V/results/$b-checks.txt"
    python3 "$P/identity.py" "$V/$b-clock"
    objdump -Cd --no-show-raw-insn "$V/$b-clock" > "$V/$b.asm"
    python3 "$P/study.py" "$V" "$V/results" "$b"
    python3 "$P/score.py" "$V/results" "$b"
done
for b in base strip; do python3 "$P/paid.py" "$V" "$b"; done
cmp "$V/copy-base/examples/links.rs" "$V/copy-strip/examples/links.rs"
python3 "$P/identity.py" "$V/base" "$V/strip"
getconf CLK_TCK
python3 "$P/stream.py" run train "$V/results/train.tsv" "$V"
```

The streaming log reuses the pinned panel.py on the same release tree. It does not call the kernel microbenchmark. The independent output must be present for every invocation. In the archive, relay-loop.txt is the full batch backedge in Forward::walk. Strip has its own steps symbol. Both scatter excerpts are the corresponding complete functions, as emitted by objdump.

## Held controls

The first streaming decision uses commit 15b6e2424f6a7ed401617882d0c21e93ba2fdb5e. The v04 overlap and v12 supplement were fixed there, before training calls or any v download. The ranges and decoded files are listed in [reserved.txt](results/reserved.txt). With an offline mirror, put v00 through v12 in V/data first. The e, h, u and v manifests refer to **compressed** byte offsets. Avoid assuming independence of the two highly overlapping v aggregates. The vclean control uses only ranges disjoint from the three earlier sets.

Generate the known controls as in [the original input construction](https://github.com/lmmx/mibz2/blob/dfc94dbf99bd9d6e934581fbe691a8509b0b6546/research/composition-probes/fallback-page-links/REPLAY.md), or reuse the already checked phase, random and Wikidata. The held script from that study also fetches the h windows. Supply those from the original manifest if using offline inputs. They do not enter this panel. Use the earlier pinned e corpus checkout, with no local changes in src, for the windows binary.

```sh
set -eo pipefail
D=$V/corpus/research/composition-probes/fallback-page-links
git fetch origin bench-data:refs/remotes/origin/bench-data
git archive origin/bench-data windows/wikidata-20261019 | tar -xf - -C "$V"
(
    cd "$V/corpus"
    python3 "$D/inputs.py" "$V/data" held
    python3 bench/wikidata.py build bench/wikidata.json "$V/windows/wikidata-20261019" \
        target/release/examples/windows "$V/data/wikidata.bz2"
    for x in phase random wikidata; do
        lbzip2 -dc -n2 "$V/data/$x.bz2" > "$V/data/$x.out"
    done
)
python3 "$P/reserved.py" "$V/data" "$V/corpus/target/release/examples/windows"
(
    cd "$V/data"
    grep -E '  (random|wikidata|phase)\.' "$D/results/corpora.sha256" | sha256sum -c -
    sed -nE 's/^([0-9a-f]{64}) ([^ ]+)$/\1  \2/p' "$P/results/reserved.txt" | sha256sum -c - > "$V/verified"
    test "$(wc -l < "$V/verified")" = 32
)
python3 "$P/unclocked.py" "$V"
python3 "$P/checks.py" "$V" held relay strip
```

The v manifest has one space between each final hash and its filename. An initial two-space grep found no checksums. The transformation above verifies all 32 of them without altering the captured manifest.

The synthetic checks also passed on rustc 1.80.0, the crate's minimum Rust version. [The log](results/msrv.txt) gives relay first, then strip. Repeat the two isolated test compiles with rustc +1.80.0 and the exact same flags. This checks the new module on that version. The decoder measurements all used 1.99.1.

```sh
python3 "$P/stream.py" run held "$V/results/held.tsv" "$V"
python3 "$P/resources.py" "$V/results"
python3 "$P/stream.py" report held "$R/held.tsv" > "$T/held.txt"
cmp "$T/held.txt" "$R/held.txt"
python3 "$P/resources.py" "$R" > "$T/all-resources.txt"
cmp "$T/all-resources.txt" "$R/all-resources.txt"
```

## Check the archived totals and physical context

The first command reproduces all decisions, block identities, deliveries, resource reports and the alternate A/A denominator from the committed files. The other commands need the later receipt's exact bundle and do not change a gate verdict.

```sh
P=$PWD/research/composition-probes/forward-psi-lines
T=$(mktemp -d)
python3 "$P/audit.py" > "$T/audit.txt"
cmp "$T/audit.txt" "$P/results/audit.txt"
python3 "$P/scaling.py" > "$T/scaling.txt"
cmp "$T/scaling.txt" "$P/results/scaling.txt"
git fetch --no-tags origin evidence:refs/remotes/origin/evidence
git show 2357e854053777250a4b8a0106eedd9f6586329c:stream-pool-gate-i9/run-20261224T143615Z.tar.gz > "$T/later.tar.gz"
python3 "$P/context.py" "$T/later.tar.gz" > "$T/context.txt"
cmp "$T/context.txt" "$P/results/context.txt"
```

## Additional correctness checks

These are independent of the timing decision. Use the freshly built base, strip and strip-check from **Complete the structural and paid comparisons**. Keep V outside the checkout.

```sh
python3 "$P/reuse.py" "$V" > "$V/reuse.txt"
cmp "$P/results/reuse.txt" "$V/reuse.txt"
(
    cd "$V/copy-strip"
    CARGO_PROFILE_TEST_DEBUG=0 taskset -c 0-3 cargo test --locked -j 1 --target-dir "$V/public-target" \
        --test decode --test read_api --test reader_panic --test in_place --test lazy_workers --no-fail-fast
    taskset -c 0-3 cargo build --locked -j 1 --profile fuzz --example fuzz --target-dir "$V/build"
    for mode in classic read-api pipeline; do
        taskset -c 0-3 "$V/build/fuzz/examples/fuzz" 90 3923513 "$V/fuzz-fail-$mode" "$mode"
    done
)
```

Each mutation campaign is time bounded. Expect the number of cases to depend on competing tests. The [log](results/fuzz.txt) includes the library's existing randomised-block refusal. The next command documents two specific accounting failures on the unmodified test expectations. Run it separately. A successful reference test for that expectation belongs to the original release.

```sh
(cd "$V/copy-strip" && taskset -c 0-3 cargo test --locked --lib --target-dir "$V/test-target")
```

Rebuild the accounting tests in fresh copies only. The full test uses the default features and crate test profile. The ignored Wikidata program witness is an existing route check that additionally requires the four-stream guard.

```sh
cat "$V/data/wikidata.bz2" "$V/data/wikidata.bz2" "$V/data/wikidata.bz2" "$V/data/wikidata.bz2" > "$V/data/wikidata-x4.bz2"
python3 "$P/tracing.py" "$V"
(
    cd "$V/test-strip-ledger"
    taskset -c 0-3 cargo test --locked --lib --target-dir "$V/test-target" trace::tests
    taskset -c 0-3 cargo test --locked --lib --target-dir "$V/test-target"
    MIBZ2_X4_CORPUS="$V/data/wikidata-x4.bz2" taskset -c 0-3 cargo test --locked --lib --target-dir "$V/test-target" \
        parallel::plan_tests::wikidata_x4_programs_accepted -- --exact --ignored
)
python3 "$P/reuse.py" "$V" retained
(
    cd "$V/test-refusal"
    CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_OPT_LEVEL=1 taskset -c 0-3 cargo test --target-dir "$V/refusal-target" \
        -j 1 --locked --lib trace::tests::forward_retained_after_refusal -- --exact --nocapture
)
```

## Validate the proposed physical check locally

Run from a checkout with the merged drivers and the exact input tree in [PRESSURE.md](PRESSURE.md). The validator rebuilds the measured source and checks a small generated corpus. The last step exercises the differential paths against the already verified V/data from above without adding measurements to the study. Only a subsequent authorised run on the workstation can supply physical observations.

```sh
python3 "$P/i9/check_panel.py"
python3 "$P/i9/cells.py" validate
PYTHONPATH="$P/i9" python3 - "$V" <<'PY'
from pathlib import Path
import sys, runpy, cells, source
p = Path(sys.argv[1])
source.bind()
cells.verify(p, tuple(cells.ROUTES), False)
sys.argv = ["unclocked.py", str(p)]
runpy.run_path(str(cells.P / "unclocked.py"))
PY
```

To test only the input builder, provide `corpora/wikidata.bz2` or the usual Wikidata windows and build the stock windows example first. The raw Wikipedia mirror, if present, is `corpora/enwiki-20261201/e00` through `e11`. This mirror is mandatory during offline execution. Every file must match the dated manifest.

```sh
T=$(mktemp -d)
cargo build --locked --release --example windows
PYTHONPATH="$P/i9" python3 -c 'from pathlib import Path; import cells, sys; cells.corpora(Path(sys.argv[1]))' "$T"
lbzip2 -dc -n2 "$T/data/wiki.bz2" > "$T/data/wiki.out"
for input in text wiki pattern phase wikidata; do
    cmp "$V/data/$input.out" "$T/data/$input.out"
    cmp "$V/data/$input.bz2" "$T/data/$input.bz2"
done
```
