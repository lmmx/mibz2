# Flat-based overlays and the Open kernel's contract (`decoder-composition--flat-kernel-contract`)

- **Investigation:** `decoder-composition--flat-kernel-contract`; mechanism `flat-overflow-stock-rebuild`
- **Base:** `origin/master` `61de4015bd98` (repository `src/` unchanged; every arm built in a scratch crate)
- **Files:** `repair.py` (scratch crates per arm, the arm made default, and the three repairs),
  `overflow_e2e.rs` (streams whose Open blocks overflow Flat, decoded on three routes).
  The QuantumTag repair is #3204's `contract.py` (`quantum-tag-shared-pool-tour/`).

## Question

The Antigravity Flat/Tour campaigns (#3194, #3199–#3204) are being taken to the physical
i9 against PSHL, and one (CompactFlat) towards a production port. Every kernel caller relies on
one contract: `Kernel::try_run_with`, `run` and `construct` return `None` only when the block
is past `cap` (the tests' `expect("no cap")`; `OpenCells` reads `None` as a refusal). #3204
disclosed 11 failing `open::` tests for its candidate. Which candidate arms break the
contract, which failures are real, and does an exact in-kernel repair restore it?

## Method

For each candidate arm, `repair.py ARM DST` builds the repository crate with the arm's own
frozen overlay (its probe's `build.py`), makes the arm the default (its mode constant or cfgs)
and names the overlay's const-generic walks at the stock tests' call sites, then
`cargo test --release --lib --features pooled-division open::` (rustc 1.99.1, 53 tests, 1
ignored). `--repaired` adds the repair. A failure is classified **contract** (a panic on
`expect("no cap")`: the kernel refused a block within its cap), **output** (bytes differ from
the plain inverse) or **white-box** (an assertion about the stock dictionary's internal shape:
short-word dedup count, spiral contraction statistics, the mux poison controls that expect stock
regions live, the word-encoding check, direct reads of `lens`, `inline16` or spelling capacity
that the arm does not keep). In every white-box case the test's byte-exactness assertion against
the plain inverse runs first and passes.

`overflow_e2e.rs` writes level-9 streams from arbitrary last columns (the full-block columns of
`b5::wide_links_on_full_blocks` and six `runs_column` shapes, three primary indices each; 27
blocks, 24,404,264 decoded bytes, blocks ending inside a run skipped as libbzip2 refuses them)
with tests/common's fixed-code block writer, and decodes each stream sequentially, with the
parallel `BzReader` (2 workers) and with `decode_pooled` (2 workers), asserting equality with
the plain inverse BWT and RLE1. On the QuantumTag arm its counters show 27 of 54 Open decodes
overflow Flat; no stream in any campaign's record overflowed (0/932 on Wikidata x4).

## Results

| arm (PR) | as frozen: pass / fail | failures | overflow handling as frozen | repaired: pass / fail |
|---|---:|---|---|---:|
| QT_FlatComp, QT_SelfDesc15 (#3204) | 41 / 11 | 6 contract, 5 white-box | `None` | 47 / 5 white-box (52 / 0 gated), #3204 |
| IF_PT (#3199) | 41 / 11 | 6 contract, 5 white-box | `None` | **47 / 5** white-box |
| SLF_Pool (#3201) | 39 / 13 | 6 contract, **1 output**, 6 white-box | `None` | **46 / 6** white-box |
| CF_PT16S (#3202) | 41 / 11 | 6 contract, 5 white-box | `None` | **47 / 5** white-box |
| OT2_U16_OSF (#3200) | 47 / 5 | 5 white-box | in-kernel (`induced_inline_short`) | not needed |
| cf (#3203) | 47 / 5 | 5 white-box | in-kernel (stock `induced`) | not needed |
| Flat-G32-Tour (#3194) | 43 / 9 | 9 white-box | in-kernel (`active_mode = 0`, stock `induced`) | not needed |

The six contract failures are the same in every broken arm: `b5::{arbitrary_columns_through_one_kernel,
worst_case_scratch_per_row, wide_links_on_full_blocks}`, `dense::cap_is_exact_and_refusal_leaves_no_state`,
`lanes::tests::lanes_match_the_plain_inverse`, `mux::regions_dead_after_their_last_read`.

**SLF_Pool's output failure.** `lanes::tests::lanes_on_periodic_and_full_blocks` fails on its
third instance (`run::<false, true>`, no induction; n = 900,000, row 302,955): the walk chooses
its engine from the global arm mode, so it walks a stock dictionary built by the uninduced path
as if it were Reclaim-Flat's. That instance is test-only (production always induces), so no
recorded decode reached it, but the kernel is wrong for an instance it exposes. The repair makes
the walk follow the dictionary actually built (`walk_stock`).

**The repairs** add only safe Rust (no new `unsafe`):
- *IF_PT:* after an inline3 Flat overflow, construct again with `force_stock` (stock `induced`,
  stock arena), walk with the tour declined (`eligible` false), so the lanes or slice walk reads
  the stock dictionary. Applied to `try_run_with` and `try_run_with_pool`; the fused RLE1/CRC
  entry (`try_run_fused`, the IFT_L1 arm, not a candidate) keeps its refusal.
- *SLF_Pool:* the retry is inside `construct_capped` (where this overlay refuses), with the
  mode forced to the stock control for that build; `walk_stock` records which dictionary the
  walk must read.
- *CF_PT16S:* stock induction after a compact Flat overflow; its dictionary is the stock
  format the paged tour and lanes already read (the recorded `PT16S` arm), so the walk needs no
  change. The raw-spelling reference arm (`flat_raw`, FT) keeps its refusal.

The overflowed attempt's work is still lost in every arm, as before; the common path gains a
branch on a field that is false. **End to end**, all six arms (three repaired, three as frozen)
decode every overflow stream byte-exactly on all three routes, as does the stock decoder.
Frozen QT_FlatComp is also exact end to end, through `OpenCells`' fallback to `Cells::invert`:
the break was in the kernel's contract and its other callers, not in the shipped route's bytes.

## What this means for the physical transfer and a production port

- The i9 timings recorded on Wikidata x4 are unaffected: no candidate overflows there.
- A physical arm, and any production port, should carry its arm's repair (or, for OT2_U16_OSF,
  cf and Flat-G32-Tour, its existing in-kernel fallback). Otherwise a block that overflows Flat
  on another corpus silently pays a stock-kernel refusal plus a full `Cells::invert` rerun.
- A port must restate the white-box tests for the new representation (what the dedup count,
  spiral statistics and region liveness mean there), not delete them.
- Overflow is a cost event as well as a correctness one: an off-Wikidata corpus guard that
  overflows Flat pays the failed attempt plus the stock rebuild. The overflow rate on the
  physical guards (text, records) is worth recording beside their timings.

## Caveats

Per-arm counters confirming overflow on the e2e streams were read only for the QuantumTag arm;
for the others the repaired kernels' overflow paths are those the formerly panicking tests now
exercise. One VM (4 vCPU, rustc 1.99.1); no timing was taken, and none is claimed.

## Reproduction

```bash
python3 research/composition-probes/flat-kernel-contract/repair.py IF_PT /tmp/t-ifpt --repaired
cd /tmp/t-ifpt && RUSTFLAGS="--cfg overlay" cargo test --release --lib --features pooled-division open::
# overflow_e2e: build the scratch crate's rlib with the same cfgs, then
rustc --edition=2021 -O --cfg 'feature="pooled-division"' <cfgs> --extern mibz2=<rlib> \
  research/composition-probes/flat-kernel-contract/overflow_e2e.rs -o e2e && ./e2e LABEL
```
