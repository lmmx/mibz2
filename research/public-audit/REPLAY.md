# Reproducing this checkpoint

Work from the root of a disposable clone containing the audit branch and its history. The checks below do not require the shared checkout, a PR or a workflow. Keep the candidate and the release separate. Some analysis scripts write back generated TSV files in this audit directory.

## Patch integrity and reading the decisions

```bash
A="$PWD/research/public-audit"
python "$A/verify_series.py"
python "$A/review.py" --find 'selector|BitReader|Kraft'
python "$A/review.py" --gaps
```

The first command uses a temporary index, checks each patch for whitespace errors on application and compares the last tree with the candidate. The next two rebuild the decision sheets from their human-written `.claims` files. Source coordinates always refer to the original snapshot. For a browsable candidate in the disposable clone, use a new detached worktree.

```bash
T=$(mktemp -d)
git worktree add --detach "$T/candidate" cb1d3f1beb1ce35c269798c526f4488a40e6f488
for patch in "$A"/patches/*.patch
do
  git -C "$T/candidate" apply --index --whitespace=error-all "$patch" || exit 1
done
(
  cd "$T/candidate" || exit 1
  python docs/scripts/render_stages.py --check
  python -m unittest discover -s docs/scripts -p test_render_stages.py
)
```

The clean HTML check used the existing history generated from the pinned store, then `bench_release_scaling.py`, `release_notes.py`, `render_stages.py --check` and `bibliography.py` in `docs/scripts/`. Build versions were Python 3.13, Zensical 0.0.71, mkdocstrings-python 2.0.9 and Ruff 0.17.1. Use `zensical build --clean --strict` followed by `python docs/scripts/check_site.py` and `python docs/scripts/check_render.py`. The optional argument `python "$A/verify_series.py" "$T/candidate"` also checks the staged tree, rendered landmarks, the figures and binary fixture delivery. The benchmark and release generators require the data branches and tags, which can advance independently. See [ledger 04](LEDGER.md).

## The bit example

Use an isolated Python environment with the [0.5.39 wheel](evidence/packages.sha256) and rustc 1.99.1. The logged probes linked the library built from the unpacked crate. The commands here use the corresponding release source. The three private modules included by the compact probe must still match it exactly.

```bash
git worktree add --detach "$T/release" 5678c94bf682455c91e78ab06d4fd605a5ea2119
git diff --exit-code v0.5.39 -- src/bits.rs src/huff.rs src/block.rs
CARGO_TARGET_DIR="$T/build" cargo build --locked --lib --manifest-path "$T/release/Cargo.toml"
LIB="$T/build/debug/libmibz2.rlib"
python "$A/symbols.py" "$T/cases"
for probe in symbols compact
do
  rustc --edition=2021 "$A/$probe.rs" --extern mibz2="$LIB" -o "$T/cases/$probe"
  (cd "$T/cases" && "./$probe")
done
cmp "$T/cases/abc1024.bz2" "$A/evidence/abc.bz2"
cmp "$T/cases/full.bz2" "$A/evidence/many-escapes.bz2"
python "$A/bit_window.py" "$T/cases/abc1024.bz2" "$T/lookahead.svg"
cmp "$T/lookahead.svg" "$A/figures/lookahead.svg"
```

The counterexample with all 256 letters has no zero ranks. A 255 byte used as a placeholder cannot change the test for a run digit. A subsequent block can have an empty correction list with nonzero capacity. [Expected values](evidence/symbols.txt).

## The corpus and the probe

`WIKI` is the absolute path to the 11,854,933-byte sample, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. The C++ readers below assume the well-formed research inputs and active assertions. They are not general-purpose decoders. The first makes a column file from the compressed stream. The second takes just those columns and marks, executes the independent construction at thirteen cutoffs and compares every destination and spelling with an ordinary walk. The historical and diagnostic records used for comparison are stored alongside the evidence.

```bash
python "$A/roots.py" "$WIKI" "$LIB"
g++ -std=c++20 -O2 "$A/oracle.cpp" -o "$T/oracle"
"$T/oracle" "$WIKI" "$T/counts.tsv" "$T/columns.bin" > "$T/raw"
sha256sum "$T/raw"
cmp "$T/counts.tsv" "$A/inventory/reconstructed.tsv"
g++ -std=c++20 -O3 "$A/independent.cpp" -o "$T/independent"
"$T/independent" < "$T/columns.bin" > "$T/sweep.tsv"
python "$A/reconstruct.py" "$T/sweep.tsv"
```

For the original 0.5.33 probe use the cost-map patcher only on a fresh archive. It changes source. The verification script strengthens the audit loop's trace comparison in a temporary file. Only the stored medians contribute to the reported historical times.

```bash
mkdir "$T/probe"
git archive v0.5.33 Cargo.toml Cargo.lock src examples README.md | tar -x -C "$T/probe"
python research/cost-map/patch_wt.py "$T/probe"
(
  cd "$T/probe" || exit 1
  rustc --edition=2021 --crate-name mibz2 --crate-type rlib -C opt-level=2 \
    --cfg 'feature="out-scratch-flat"' --cfg 'feature="cost-count"' src/lib.rs -o libmibz2.rlib
  rustc --edition=2021 -C opt-level=2 --cfg 'feature="cost-count"' \
    examples/cost_driver.rs --extern mibz2=libmibz2.rlib -o driver
  COSTMAP_DUMP=elim.dump ./driver count "$WIKI" counts.tsv
)
python "$A/lineage.py" "$T/probe"
```

Use `cargo test --release --locked --features kernel-hits --test kernel_routes -- --nocapture --test-threads 1` inside the release checkout with `MIBZ2_WIKIDATA` set to the sample, on x86-64 Linux with AVX2 and CLMUL. The diagnostic census is a **separate build**. See [both logs](evidence/routes.txt).

[Handover](handover.py) reads the four final bundles at e9c79a00e281. [Historical screens](huffman_records.py) read the saved results at the commits in [this register](inventory/huffman-records.tsv) and the Intel observations at e5c41593db4e. These checks require those git objects. The screens establish what was recorded, not independent repetitions on the same machines.
