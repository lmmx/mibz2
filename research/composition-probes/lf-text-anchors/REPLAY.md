# Replaying the LF anchor study

## Audit the published observations

From the root of this repository use Python 3.12, with assertions
enabled. These checks need neither Rust nor the benchmark corpora.
All the data files and the [frozen decisions](LOG.md) are local.

```sh
cd research/composition-probes/lf-text-anchors
python3 verify.py
python3 panels.py
python3 budget.py
python3 envelope.py
for s in price summary lower choose bound overlap pruned collapse schedule final weights fast16 forced
do
    python3 "$s.py" train held distinct
done
python3 ../../../bench/general_dispatch.py data/ci-159367726446.jsonl
python3 ../../../bench/general_dispatch.py data/ci-159367726965.jsonl
```

[verify.py](verify.py) checks the 431-block cost-map IDs, split membership,
power tables, independent constructions, choices frozen from training,
reserved predictions, reference lengths, direct route witnesses, mode
selection, completed pairs, checksums in the hosted route results and
the damaged-input records. Rechecking bytes requires the originals below.
[plot.py](plot.py) regenerates the optional plot with Matplotlib.
The proof is independent of the builds and data. With the repository's
Lean 4.37.1 on PATH run

```bash
set -o pipefail
lean -DwarningAsError=true Anchors.lean | diff -u data/lean.txt -
```

## Isolated replay from compressed inputs

The replay writes new results. Use a disposable worktree so the original
data including all timings stay intact. These commands start at the
repository root on a revision containing this study. Use Bash on Linux
x86-64 with Git, Python, coreutils, bzip2, lbzip2, Rust 1.90.0, GNU
binutils and taskset. The original measurements used the default x86-64
compiler target, LLVM 20.1.8, no RUSTFLAGS, explicit POPCNT only for the
two indicated component experiments. A four-worker shared Xeon Platinum
8573C VM had a four-CPU quota and 16 GiB cgroup memory limit. The paired
timers ran on the affinity set 0–3. The operating system controlled
frequency, page reuse and scheduling. No cache flushes or PMU claims.

```bash
set -euo pipefail
export RUSTUP_TOOLCHAIN=1.90.0
unset RUSTFLAGS CARGO_TARGET_DIR
base=b48edda38aa1e0ad51d221862831153ac2708dcf
corpus=21f17ee6f953542e4b5af5fb3642739f47c90245
D=research/composition-probes/lf-text-anchors
W=$(mktemp -d)
git fetch --no-tags origin bench-data
git worktree add --detach "$W/replay" "$base"
git archive HEAD "$D" | tar -xf - -C "$W/replay"
git archive "$corpus" windows/wikidata-20261019 prefix/wikidata-20261214 |
    tar -xf - -C "$W"
cd "$W/replay"
ROOT=$PWD
cargo build --locked --release --features trace --example windows --example cut
python3 bench/wikidata.py build bench/wikidata.json "$W/windows/wikidata-20261019" \
    target/release/examples/windows "$W/wiki.bz2"
bzip2 -dc "$W/wiki.bz2" > "$W/wiki.raw"
cat "$W"/prefix/wikidata-20261214/c*.bin > "$W/prefix.bin"
echo "d4a80a1fab6c977a56454344a5557fb49c57c21df4e9661da6bcc393dc7734c5  $W/prefix.bin" | sha256sum -c -
target/release/examples/cut "$W/prefix.bin" "$W/distinct.bz2" 3532
lbzip2 -n 2 -dc "$W/distinct.bz2" > "$W/distinct.raw"
cd "$D"
bash build.sh powers
bash tail.sh "$W/distinct.bz2" "$W/distinct.raw" "$W/tail"
python3 panels.py "$W/wiki.raw" "$W/tail.raw" | diff -u data/blocks.tsv -
```

[tail.sh](tail.sh) checks the complete compressed and decoded hashes in
[the distinct specification](../../../bench/wikidata-distinct.json)
and retains whole original blocks 3276 through 3531, changing only the
stream wrapper. The results match the last 223,200,000 reference bytes.
The following SHA-256 pairs are compressed then decoded.

| File | SHA-256 |
|---|---|
| wiki.bz2 | `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` |
| wiki.raw | `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf` |
| tail.bz2 | `83d03054a9cdf16dc31a4aaa9758db8892f5ab8d74c943d4ddf831694098ed69` |
| tail.raw | `a9a8837f9cf04e1e07ee0dbc23c545ae067c665f01b544862c951c2ded762ad8` |

## Exact examples and whole calls

The overlays export the base revision's own Cargo files, library and
harness into three private directories under `target`. They apply
checked source substitutions there only. Each binary contains its own
control. The experiments on already known inputs use an untimed
supply pass and require the identical whole stream repeated an integral
number of times. Never use supplied modes for a general decompressor
or on arbitrary inputs. Warm-up, repetitions and mode order are encoded
in the scripts. No other workload was launched alongside the matched
comparisons by this study.

```bash
python3 overlay.py
python3 final_overlay.py
python3 final_overlay.py --query
bash validate-direct.sh "$W"
for mode in 1 2
do
    "$ROOT/target/jump-direct/target/release/mibz2" "$W/tiny".{bz2,raw} \
        "$mode" damage 2> "data/damage-$mode.txt"
done
bash validate-marked.sh
bash run-direct.sh "$W/wiki.bz2" "$W/wiki.raw"
bash run-final.sh "$W/wiki.bz2" "$W/wiki.raw"
bash run-query.sh "$W/wiki.bz2" "$W/wiki.raw"
python3 paired.py
# This file contains the run-specific medians by order and peak RSS.
python3 budget.py > data/budget.txt
```

`direct-N.tsv` contains per-call elapsed nanoseconds and a use witness.
The text sidecar has peak RSS in Linux kB (KiB) for the pair process,
including verification data. Keep round zero in the archive and
exclude it from the estimator. Mode 12, the seam and tail runs contain
round zero only. The mutation fixture is window 00. The five positive
and four negative constructed streams use [marked.py](marked.py),
which emits the MTF/RLE2 and canonical Huffman coding of an explicitly
chosen last column and recomputes both CRCs. [check_marked.rs](check_marked.rs)
links the same release libraries and compares the public entry point,
the existing forced direct attempt and the tested one.

## Standalone constructors, oracles and bounds

The standalone scripts use a `moonshot` build for access to run records.
The examples below regenerate the estimates in logical order. The
original batches sometimes overlapped other diagnostic passes. Their
elapsed columns are diagnostic and are not cross-batch speed tests.
The primary file is split by ordinal among the Open blocks in the
[stored census](../../cost-map/results/block-costs.tsv). `tail` addresses
the separately cut suffix, `distinct` the same suffix of the full stream.
The latter scans the earlier records for framing. Only experimental code
under this directory sees the reference text.

```bash
bash test.sh powers frontier cover weights forced
bash build.sh sparse adaptive seed
for tool in overlap pruned collapse schedule landing fast16
do
    bash "build-$tool.sh"
done
B=$ROOT/target
"$B/powers" train "$W/wiki".{bz2,raw} > data/train.tsv
"$B/frontier" train "$W/wiki".{bz2,raw} > data/b-train.tsv
"$B/sparse" train "$W/wiki".{bz2,raw} > data/c-train.tsv
"$B/adaptive" train "$W/wiki".{bz2,raw} > data/e-train.tsv
python3 choose.py --freeze | diff -u data/choices.tsv -
"$B/cover" train "$W/wiki".{bz2,raw} > data/f-train.tsv
for variant in normal pop
do
    "$B/overlap-$variant" train "$W/wiki".{bz2,raw} 10 > "data/g-$variant-train.tsv"
done
"$B/pruned" train "$W/wiki".{bz2,raw} > data/h-train.tsv
"$B/collapse" train "$W/wiki".{bz2,raw} > data/i-train.tsv
"$B/seed" train "$W/wiki".{bz2,raw} > data/j-seed-train.tsv
"$B/schedule" train "$W/wiki".{bz2,raw} > data/j-train.tsv
"$B/landing" train "$W/wiki".{bz2,raw} > data/k-train.tsv
"$B/weights" train "$W/wiki".{bz2,raw} > data/l-train.tsv
python3 weights.py --freeze | diff -u data/l-choices.tsv -
taskset -c 3 "$B/fast16" train "$W/wiki".{bz2,raw} > data/l16-train.tsv
"$B/forced" train "$W/wiki".{bz2,raw} > data/forced-train.tsv

for group in A C E F
do
    bash validate-splits.sh "$W" "$group"
done
bash validate-images.sh "$W"
for pair in 'held held wiki' 'distinct tail tail'
do
    read -r name selection path <<< "$pair"
    "$B/landing" "$selection" "$W/$path".{bz2,raw} > "data/k-$name.tsv"
    "$B/weights" "$selection" "$W/$path".{bz2,raw} data/l-choices.tsv > "data/l-$name.tsv"
    "$B/fast16" "$selection" "$W/$path".{bz2,raw} > "data/l16-$name.tsv"
    "$B/forced" "$selection" "$W/$path".{bz2,raw} > "data/forced-$name.tsv"
done
taskset -c 3 "$B/powers" tail "$W/tail".{bz2,raw} > data/a-tail-check.tsv
python3 verify.py
python3 inspect_binary.py
python3 check_overlap.py
python3 inspect_late.py
```

The last separate A pass isolates an interrupted diagnostic timer in
the original `distinct.tsv`. All count and output fields must agree
exactly. Paths and compile revisions can change build IDs and text
hashes. Compare the actual called functions and targets. For the exact
historical binaries, keep the early receipts at `0bfdf1003`, `067838670`,
`d3cb7dcf5` and `059363cac`, the later construction snapshots at
`2cf01c66e`, `77884d406`, `67e1eff29` and `cda316618`, and the proof
oracle at `a593a46fe`. The [log](LOG.md) records registrations and the
repairs to measurements. No workstation recipe or signal is involved.
