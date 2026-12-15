# Read segment length and successor from an address

Local transfer screen on fa58a02f948b4ba323f9a0353b4d52ce56875512.
The target is the backward LF path of Segmented, used on the scale-16
text corpus and the dense columns. The Open construction is untouched.

Save each anchor's LF entry. Its caller emits that saved byte and starts at
the saved link. Replace the entry at anchor i with a link into a contiguous
extension of the table at n + iQ. Every extension entry links to the next
one. Execute exactly Q ordinary LF loads per lane and store the Q low bytes.
No marker test at a step. If the resulting row is below n the whole chunk
is real. Otherwise d = row − n is the address of an artificial row.

* The next segment is floor(d / Q).
* There were Q − 1 − (d mod Q) real bytes. Reading the redirected anchor
  spent one step, then each additional step advanced the artificial row.
* No artificial access can cross an anchor's Q addresses. The first visit
  to an artificial address ends the batch at most Q − 1 advances later.
  This works even when all 256 byte values occur, a segment has only its
  first byte, or the primary lies on a short cycle.

The anchors form a uniform grid shifted onto the primary. Because LF is a
permutation, walks between anchors partition the cycles that meet them.
Each segment starts once. The total real work is at most n steps and
the total artificial work at most SQ. Rejoin only the primary cycle,
backward, then apply production repeat_cycle. Restore the saved entries
and original length before returning.

The first implementation copied completed chunks to a Vec per segment.
That erased most of the inner-loop gain. In ribbon.rs each busy lane
stores directly into one 32 by 32 byte group. Its successive chunks
remain there, a fixed 1 KiB apart. Record each strided interval once
when it ends. At drain time only the still-live lanes need suffix
buffers. Writing a chunk in descending address order gives native-order
copies for the final join. The conventional table stays four bytes per
row. There are 16,384 extra words and at most n + 16,384 stripe bytes.

## Checked implementation

[stop.rs](stop.rs) uses safe Rust throughout. It replaces the separate
late-lane suffix buffers with a single continuation of the same byte
array. At the first empty slot compact the survivors in stable order.
At each later change of width save the byte offset, surviving mask
and bytes per lane since the last change. There can be at most 31
such intervals. The number of set bits below a lane is its column.
Read those Q-byte records with stride Q times the active count until
the saved length has been emitted. All partial records are right aligned.

The main table retains its original packing. The reserved LF extension is
16,384 u32 words. The byte store needs at most n + 16,384 bytes even
when one of the 512 segments owns almost the whole block. The saved
entry arrays and width changes are fixed size. Growth of the main byte
store uses exact reservation. Existing output storage is resized and
filled with checked copies. Failure to reserve the extension or byte
store takes the existing plain backward walk before any link has changed.
The public walk and cooperative kernel are unchanged. Only Segmented's
three successful LF sites use the alternative on blocks of 65,536 to
900,000 rows. The existing kernel handles other sizes.

## Locked reader result

The production sources at fa58a02f948b4ba323f9a0353b4d52ce56875512 and
932299414300129270dc412b9320aa1b31fc213a are identical. The measured
overlays are reproducible from 08f465997812e8887981dcdafe5cdca1431f8dd3.
See [the freeze](CONFIRM.md) and [reader rows](data/reader). Rust 1.99.1,
default features, locked release ab with fat LTO, Intel Xeon Platinum
8573C VM, four CPUs of quota. CPU 2 for one thread and 0–3 for four.
Twenty-one interleaved paired rounds, one warm pair excluded per cell.
Geometric candidate/stock ratios with paired log-t 95% intervals.
Neither primary gain is established. The control paid the same reader,
allocation, delivery and checksum costs.

| File | Threads | Median wall ms | Wall ratio [95%] | CPU ratio [95%] | Wins |
|---|---:|---|---|---|---:|
| text | 1 | 292.7 → 288.6 | 0.947 [0.855, 1.048] | 0.961 [0.884, 1.044] | 15 |
| text | 4 | 145.0 → 143.3 | 0.938 [0.825, 1.066] | 0.931 [0.853, 1.016] | 12 |
| Wikidata | 1 | 494.9 → 508.3 | 0.998 [0.955, 1.044] | 1.002 [0.964, 1.041] | 7 |
| Wikidata | 4 | 199.0 → 210.5 | 1.010 [0.944, 1.080] | 1.002 [0.964, 1.042] | 10 |
| random | 1 | 697.7 → 657.3 | 0.915 [0.869, 0.964] | 0.915 [0.867, 0.966] | 18 |
| random | 4 | 250.6 → 251.7 | 0.979 [0.887, 1.082] | 0.975 [0.926, 1.026] | 10 |
| records | 1 | 784.3 → 749.2 | 0.952 [0.912, 0.993] | 0.955 [0.925, 0.986] | 14 |
| records | 4 | 293.0 → 285.1 | 1.001 [0.909, 1.103] | 0.973 [0.927, 1.022] | 14 |

The [eleven-pair memory series](data/peak) forks from a small shell to
avoid a peak inherited from the interpreter. Median peak RSS in MiB
fell on the three Segmented inputs. The four-thread random maximum rose
68.80 → 70.20. Wikidata mostly takes Open.

| File | 1 thread | 4 threads |
|---|---|---|
| text | 23.87 → 19.13 | 73.11 → 65.47 |
| random | 24.52 → 20.15 | 66.91 → 59.72 |
| records | 24.52 → 19.75 | 76.27 → 63.34 |
| Wikidata | 14.77 → 14.77 | 34.98 → 34.95 |

**Caution.** The auxiliary series also recorded timing. One-thread
records reversed to 1.1461 [1.0118, 1.2983]. Its point estimates for
text were 0.928 and 1.032 at one and four. Preserve both series.
See [all auxiliary timing](data/peak-timing.txt), [all measured
timing](data/reader-results.txt), [peaks](data/memory.txt), and
[the proposed workstation check](TRANSFER.md). Do not infer adoption.

Each timing row gives round, arm, CPU and wall ns from ab's rounded
seconds, peak KiB, delivered bytes, streaming hash, run-queue time,
sampler time and time to last byte. Each untimed output at both widths
matched lbzip2 SHA-256. The [1,934 paired checks](data/mutate.json)
compare hashes, delivered prefixes and public errors at 1T and 4T.
They include CRC damage, truncation, random flips, concatenation,
periodic data, run boundaries and inputs near the 65,536-row change.
The tests also force each final offset, all drain widths, a single huge
segment, disjoint cycles, all byte values and 4,096 random permutations.
Five deliberately wrong variants failed the test suite. The small
cycle test passed under Miri with strict provenance.

## Allocation checks

The old ledger expected 512 growing per-segment buffers and a sorted
start table. Three tests caught the change. The candidate stages a
[separate ledger](ledger.patch) for tests and trace builds only.
The level-nine private walk now predicts a peak table of 3,665,536
bytes and one 916,384-byte array. The 512 successor entries remain.
Account for the largest block that used the fallback, excluding
Cells hits, and for Vec doubling after previous exact extensions.
The test deliberately falsifies each of the four segment capacities.
The estimates cover successful reservations. A scalar walk after a
failed reservation can allocate less and falls outside this model.

The default timed build excludes trace. Its executable on the same
local build path remained SHA-256
4c7de4a3d4598d7b70c21920e8b5f364abc6d4ee5249736f04123f3dacc1c470.
The VM exposes five CPUs with four CPUs of quota, which trips the
existing topology test. Restrict the release library suite to four
CPUs here. Keep normal affinity for the compiled reader plan tests.

## Replay

Use Linux x86-64, GNU patch, rustc 1.99.1, a fresh D below target, and inputs in I
named text, random, records and wiki as specified in reader.py. From this
directory run the following.

```sh
D=$(realpath ../../../target)/distance-replay-2
python3 -B stage.py "$D/stage"
for f in text records random wiki; do
    taskset -c 2 "$D/stage/probe" "$I/$f" 512 9 1
done
python3 -B transfer.py "$D/stock" stock
python3 -B transfer.py "$D/candidate" distance
(cd "$D/candidate" && taskset -c 0-3 cargo test --locked --release --lib)
for role in stock candidate; do
    (cd "$D/$role" && cargo build --locked --release --example ab)
done
python3 -B reader.py "$D" "$I" "$D/reader"
python3 -B score.py "$D"/reader/*.tsv
python3 -B reader.py "$D" "$I" "$D/peak" --peak
python3 -B rss.py "$D/peak"
python3 -B mutate.py "$D" "$D/mutate.json"
python3 -B mutants.py
cd "$D/candidate"
taskset -c 0-3 cargo test --locked --release --lib
cargo clippy --locked --release --lib --tests -- -D warnings
cargo fmt --all --check
MIRIFLAGS=-Zmiri-strict-provenance cargo +nightly-2026-12-15 miri test --locked --lib -- bwt::stop::checks::small
```

The current stage replay emits elapsed ns, comparing the checked walk
and stock starting from identical LF copies, and verifies all 562
tables and outputs. These forced walks on Wikidata do not predict the
default route. The locked reader is authoritative here.

## Earlier prototypes

The [exploratory implementations](https://github.com/lmmx/mibz2/tree/08f465997812e8887981dcdafe5cdca1431f8dd3/research/composition-probes/lf-stop-distance)
have a separate replay and raw measurements in data/explore. They include
unchecked experiments and are excluded from the transfer. Any reuse of
those requires its own safety case and B5 review. The earlier 15-pair
reader's text wall ratios of 0.915 and 0.898 came from an unchecked,
separate-suffix build. The checked bounds screen on text gave 0.905,
the power-of-two masked alternative 0.990, and the bounded continuation
0.944. Shared-VM timing varied substantially. These are exploration
figures, superseded by the locked reader above.

## Additional safety checks

Clippy with warnings denied, formatting and strict-provenance Miri on
the small case passed. In 42 seconds per mode, seed 722836, classic
ran 46,958 cases, read-api 915 and pipeline 546, with zero failures.
The two randomised streams refused by classic are the existing
compatibility exception. The fuzz profile enables overflow checks and
debug assertions. See data/fuzz-*.txt. From the staged candidate use

```sh
cargo build --locked --profile fuzz --example fuzz
for mode in classic read-api pipeline; do
    taskset -c 0-3 target/fuzz/examples/fuzz 42 722836 "bad-$mode" "$mode"
done
```
