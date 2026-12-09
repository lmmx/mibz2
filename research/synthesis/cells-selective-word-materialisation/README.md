# Select the Cells word representation before writing it

Investigation: `grothendieckian-synthesis--cells-selective-word-materialisation`.
Baseline: unmodified `examples/rauzy.rs`, SHA-256
`eff14da07eef398780c7d95fe1b0cb0612715b0136b77dc98c8ed3f12fdf8545`.

## Pre-data contract (9 December 2026)

Question: does the exact Cells induction need to materialise both candidate word
representations before selecting one? The original loop copies two 16-byte factors
into the byte arena and stores two eight-byte grammar factors on every step.
It retains the byte representation iff the marked length is at most SMALL=16.
The candidate performs only the retained operation, preserving coordinates,
allocation, marked lengths, induction order and emitter. Added work: one branch
per cell. No interning, changed induction scheduler, duplicate-join coalescing,
production change, or queue action is in scope.

Implement the comparison using checked safe Rust accesses in two new functions:
all representations versus selected representation. The original Cells function
and emitter remain byte-for-byte included. This separates a safe model's access
cost from representation selection; a model timing is never a raw-kernel speedup.

Freeze before data: exhaustive arbitrary columns (binary lengths 1..10, ternary
1..7, every primary row), deterministic constant/periodic/random guards through
8192 rows, then the existing compressed text/runs/pattern/random/records panel.
Every output must equal unmodified Cells byte for byte and the independent LF
walk, with identical root word/marked length/cell count and rule end. Count exact
small and long operations; any mismatch refutes the transformation as implemented.
Empty/invalid-column validation is at the wrapper boundary and tested; no scanner
or malformed compressed input behavior changes. The source kernel assumes valid
columns and records. Memory allocation must stay identical.

At most 90 minutes, no workstation run. First establish exact operation removal.
No elapsed-time screen or speedup gate is authorised by this registration; timing
requires a distinct pre-data amendment if the evidence and remaining budget
justify it. Stop at a reproducible exact operation and quantified workload scope,
or a counterexample. Any unsafe optimisation requires its separate B5 review.

## Prior evidence and scope

The g2 labelled constructor (#2927, `0ca2ebf958c2`) and readiness receipt
`research/permutation-constructor-probes/rauzy-ready-dedup/README.md` eliminate
repeat event evaluation and coalesce notifications; initial sweeps remove initial
scheduler work. Their exactness is established; their full shared-VM timing
screens are UNRESOLVED, and neither establishes a Cells speedup. Their scheduler
and grammar differ from original Cells. The November rauzy-census induction
prefetch/interleaving/layout STOPs remain; the present operation removes discarded
materialisation and does not retry those mechanisms.

The existing `cells-step-counters` registration and ready pin are untouched. At
entry its physical receipt was unavailable; no bottleneck class is inferred from
scorer unit tests, VM results, or absent evidence. This investigation is independent
of its pending counter readback and of the live birth-interning work.

## Novelty audit: already implemented (after the first checks)

**No new decoder optimisation is established.** The source audit found the exact
selection already in `src/cells.rs:933-950`, introduced by
`1388759acf` (#383, 14 November), and retained in the later lazy-letters patch.
The pre-data search found g2/readiness and the induction census but missed this
closest implementation; that search was incomplete. The newly written checked
witness independently reproduces the existing operation against the original
example. It must not be marketed as a new constructor or speedup.

This distinction matters for the pending counter recipe: it intentionally pins
`examples/rauzy.rs` with eager materialisation, whereas current Cells code already
contains selective materialisation (among many other differences). A counter
classification of that original kernel is not a classification of the current
Cells or Open implementation. Neither the counter recipe nor its frozen rule is
changed. Historical full-reader evidence in
`docs/journal/2026-11-14-cells-default/INTEGRATION.md` includes other changes and
cannot isolate this branch's performance. No new timing or workstation run is
justified by rediscovering it. The useful receipt is the baseline distinction,
plus an executable safe conformance/census witness for future distinct changes.

## Result and invariant

**Exact operation established on the registered scope; performance unmeasured.**
All 39,758 exhaustive column/primary cases, 156 deterministic guards and 21
compressed guard blocks (15,998,642 rows) pass all three arms. Every arm starts
from its own fresh kernel, so prior discarded writes cannot initialise the
candidate's buffer. The original Cells source is hash-checked at build time;
only inner documentation comments are converted for inclusion. The candidate
module enforces `forbid(unsafe_code)`. The original order stage, prefetch helper,
emitter, scanner and MTF are unchanged. Two invalid wrapper inputs are rejected.
This does not qualify an altered raw-pointer kernel or a production decoder.

At every step the same lengths select the same word offset, and `top` and `rp`
advance identically. When small, both factors are unmarked byte words and their
meaningful prefixes total at most 16 bytes. Their copies are retained; the
unpublished rule at the current `rp` is never referenced. When long (including
any marked word), the factor pair at `rp` is retained; no word references the
unpublished byte destination at `top`. Earlier meaningful byte payload ends at
`top`; earlier rules end at `rp`. Copy padding may differ, but cannot enter a
word's meaningful prefix. Slot writes depend only on the same `cw`, lengths and
geometry, so induction state and future retained words agree by induction.
The tests additionally compare root offset, marked length, step count, rule end
and allocated buffer capacity with unmodified Cells, before the common writer.
This is a local semantic argument and executable witness, not a compiler proof.

| Guard | Blocks | Small cells | Long cells | Removed reads (bytes) | Removed writes (bytes) |
| --- | ---: | ---: | ---: | ---: | ---: |
| text | 8 | 2,348,821 | 655,995 | 20,991,840 | 58,572,976 |
| runs | 1 | 34,579 | 11,530 | 368,960 | 922,224 |
| pattern | 6 | 36 | 700,019 | 22,400,608 | 22,401,184 |
| random | 3 | 1,764,141 | 235,823 | 7,546,336 | 35,772,592 |
| records | 3 | 2,067,527 | 332,467 | 10,638,944 | 43,719,376 |

These are source-level operations: 2 eight-byte rule stores removed per small
cell, and 2 sixteen-byte reads plus 2 sixteen-byte writes removed per long cell.
Overlapping addresses count per operation. They are not cache-line traffic,
retired instructions, a physical counter result, or inferred time saved. Added
work is the per-cell representation-selection branch; checked bounds accesses
and census counters are also paid in this prototype. Buffer allocation is
unchanged, so no memory-footprint reduction is claimed. There is no new
independence or reduced induction-step count. Wikidata was unavailable.

The result is a checked witness for an existing retained-representation operation
with the original Cells emitter, distinct from the g2 readiness primitive.
**STOP as a proposed new decoder optimisation: already present.** The counts
quantify the historical example's extra work, not incremental saving over current
Cells. A next investigation must first identify a genuinely unremoved operation
in its explicitly chosen comparator. There is no new queue entry, no new timing
gate, and no duplicate of the pending physical counter run.

## Reproduce

The receipt uses Rust 1.90.0 available on this development host (the repository's
physical benchmark toolchain remains unchanged). Input/source/binary hashes and
the exact rustc build are in `data/verified/environment.json`; raw per-block
counts and the exhaustive check are adjacent. Earlier `data/exactness.txt` and
`data/corpus.tsv` are the initial identical checks before adding the compiler's
unsafe-code prohibition. All are untimed; no runs were discarded.

```sh
RUSTUP_TOOLCHAIN=1.90.0 python3 research/synthesis/cells-selective-word-materialisation/run.py /tmp/cells-selective-fresh
```

The output directory must not exist. `run.py` builds the locked standalone crate,
checks all registered cases and writes a fresh receipt; it does not overwrite
published evidence. The crate adds no root dependency or build configuration.

The environment receipt's `head` is the pre-data registration commit; its explicit
source hashes identify the checked source, subsequently committed at `eb5e9d5c1`.
The implementation and raw results are unchanged by this integration note.

## Integration handoff

PR #2942 contains the complete bounded result. Its lightweight exact-head
validation is pending; production/packaging inputs are unchanged from
`a86ac2dbcc7f8ebb7a399de5f4ff55108b41c671`. No merge is claimed. An eligible
participant can re-acquire this investigation, read the PR's exact head, run
`coord.py head-sha` and `coord.py checks`, apply ordinary job-input scope rules,
then merge with the expected head and explicit squash message and check the
merged head. Do not rerun the frozen census to seek a performance pass or add a
hardware recipe for an operation already present.
