# A byte-exact labelled constructor for the g2 schedule

**EXACT EXECUTABLE REFERENCE; no speedup established.** The eight-slot schedule in
[#2898](https://github.com/lmmx/mibz2/pull/2898) now builds a binary grammar, transports
a primary row, and emits actual inverse-BWT bytes. The constructor is safe Rust in
an independent crate. It supports arbitrary byte columns, including multiple LF
cycles and periodic inputs. It makes no production change.

The schedule source is `cf4f1e83b840c42bca090fcd63150dde575bfc9b`, copied with
provenance. Its geometry and ready-pool policy are retained. Each issue still runs
sequentially within a logical tick: this is a paid reference for a future kernel,
not eight simultaneous CPU lanes or a SIMD implementation. `construct(column,
primary, lanes)` returns a grammar product; `Product::emit()` consumes it without
reading the original column. No decoded transcript is stored in the product.

## Contract and construction

For active band j, `LF^len[j]` translates its top interval to its bottom interval;
its grammar root spells the bytes observed *before* each of those LF steps.
At a corner the new word is **B followed by A**, whichever band survives. One
immutable `(root_B, root_A)` rule is allocated per elementary induction step.
Leaves are byte values; the grammar is a DAG, expanded iteratively.

The marked row is represented by `(marker, offset)`: applying LF `offset` times
to `marker` reaches the original primary row. When the removed suffix of A
contains `marker`, move it backwards through the old B translation and add
`len[B]` to its offset. Otherwise its coordinates and offset stay unchanged.
This is performed using the pre-step geometry. At termination the containing
band maps to itself. Expand its word, then traverse it backwards beginning one
position before `offset`, repeating for exactly the input length. That is the
forward inverse-BWT orientation used by `bwt::walk`, even when the primary
belongs to a short cycle in a multicycle column.

Empty columns, invalid primary indices, zero lanes and columns beyond the
explicit u32 arithmetic bound are rejected. This is an inverse-BWT operation;
compressed-stream parsing, RLE1 and CRC remain outside its API.

## Exactness

- **79,516** exhaustive checks: all binary columns through length 10 and ternary
  columns through 7, every primary index, lanes 1 and 8, compared with shipped
  `bwt::Plain` (`build` + `walk`). No single-cycle filter.
- **168** deterministic checks: lengths 1–8192, constant, periodic, run-heavy and
  seeded arbitrary bytes, first/middle/last primary, lanes 1 and 8.
- **660** timed outputs equal the oracle on every repeat: 44 compressed guard
  blocks, five repeats, scalar g2 / eight-slot g2 / shipped OpenCells. A further
  45 text outputs pass in the separate peak-RSS processes.
- Invalid-input tests pass. Test output is retained in `data/tests.log`.

Wikidata is absent from this workspace. These figures do not reproduce #2898's
233-block Wikidata occupancy or establish a Wikidata constructor price.

## Paid exploratory result

The question and finite budget were frozen in [PROTOCOL.md](PROTOCOL.md) at
`de7f0deb`, before tests/timing. All rows are retained, including first rounds;
no tuning or repeat selection. Rust 1.99.1, baseline target, AMD EPYC 9V74 VM, one thread
pinned to CPU 0, other independent peers active. Five alternating-order rounds.
Input hashes and source hashes are in `data/environment.json`; original files
are checked into this repository and have different sizes from older similarly
named benchmark corpora.

Median whole-corpus C+E, milliseconds:

| corpus | blocks | scalar g2 | eight-slot g2 | shipped OpenCells | eight-slot busy fraction |
|---|---:|---:|---:|---:|---:|
| text | 15 | 3281.61 | 3750.80 | 37.09 | 0.5774 |
| runs | 1 | 34.09 | 39.23 | 0.586 | 0.4487 |
| pattern | 22 | 604.10 | 761.31 | 27.38 | 0.1250 |
| random | 3 | 1213.99 | 1369.47 | 6.76 | 1.0000 |
| records | 3 | 1558.32 | 1829.06 | 7.55 | 1.0000 |

The frozen speed rule fails: eight-slot C+E is not below scalar g2 on every
repeat. Even nearly full logical occupancy on random and records does not make
this sequential scheduler faster. Text's eight-slot median constructor is
3512.45 ms and consumer 233.59 ms (medians need not sum to the total median).
The full constructor includes run extraction, dense maps, ready queues, heap
selection, conflict checking, grammar rules, marker tracking, final root lookup
and disposal of scheduler scratch. C+E additionally includes expansion, cyclic
output and disposal of the product. Reading/scanning/MTF and oracle generation
are excluded equally, with their combined duration retained in each `.log`.
Output comparison is after the timer. No timing of validation is hidden inside a
claimed production decoder cost: this is the unvalidated inverse-BWT primitive.

Fresh-process text peak RSS, including identical input/oracle retention: scalar
g2 **82,452 KiB**, eight-slot **81,796 KiB**, OpenCells **40,624 KiB**. The grammar
capacity reaches 4,194,392 bytes per text block (8,388,696 for random/records).
`terminal_capacity_bytes` reports live backing allocations at schedule completion,
not peak memory; drained waiter vectors and consumer scratch are not a peak
estimate. `/proc/self/status` VmHWM supplies the process high-water measurements.

## What this makes reusable

This closes the missing labels/marked-row/output connection in the simulation.
The indexed geometry, labelled join and marker transport are an executable oracle
for alternate endpoint and waiter storage or genuinely batched issue. The
standalone tests expose multicycle and orientation mistakes before a real corpus
is needed. The paid result is an obstruction to shipping this dense sequential
reference: full occupancy alone is insufficient. #933's auxiliary-exchange
induction-order, SLP-emission and interleaving STOPs remain unchanged.

The current consumer expands one whole marked orbit before rotating it. A future
constructor may preserve the same product contract while changing storage or
issue machinery, but this result supplies no performance prediction for one.
No new queue entry, production candidate or target-machine run is justified here.

## Reproduce

From the repository root (shared toolchain environment as usual):

```sh
cargo test --release --manifest-path research/permutation-constructor-probes/rauzy-g2-labelled-constructor/Cargo.toml -- --nocapture
cargo build --release --manifest-path research/permutation-constructor-probes/rauzy-g2-labelled-constructor/Cargo.toml
taskset -c 0 research/permutation-constructor-probes/rauzy-g2-labelled-constructor/target/release/rauzy-g2-labelled-constructor research/composition-probes/forward-slot4-parity-rescue-i9/corpora/text.bz2 5
python3 research/permutation-constructor-probes/rauzy-g2-labelled-constructor/summarise.py
```

For a separate peak-RSS process, use final arguments `1 1`, `1 8` or `1 open`.
`src/lib.rs` forbids unsafe code; production code and dependencies are untouched.
