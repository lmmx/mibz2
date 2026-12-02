# Density does not price a return map

2 December 2026. Synthesis of the new online top-three-gram constructor
(`#2132`, `bab8ae27`) and band-navigation receipt (`#2135`, `98be9c48`) against
[synthesis 62](../2026-12-01-synthesis-sixty-second-pass/README.md). The useful
connection is a separation of three questions: whether production considers
a block, whether a chosen return map shares words, and whether constructing
that map pays. Run density alone answers none of the latter two.

## An independently reconstructed counterexample to the density proxy

`verify.py` checks all 22 constructor manifest blobs, then independently
regenerates its eight deterministic JSON guard texts. It computes their cyclic
BWT using prefix doubling, checks that algorithm against naive rotation sorting
on all 254 binary strings of lengths 1–7, builds explicit FL by stable sorting,
and enumerates first-return words. Every reconstructed marked orbit emits the
original 40,000 bytes exactly. These are structural computations, not timings.

All eight guards satisfy the current **count-admission** predicate:
`1/64 <= records/n < 0.21`. Their actual record densities are
`0.170500–0.172850`. Their most-frequent three-gram intervals cover
`4.2750–4.2875%` of rows, far above the constructor's 0.5% threshold.
Nevertheless, their singleton-word bytes occupy `78.50–82.31%` of each block.
Independent totals reproduce the Rust metadata exactly:

| Quantity | Eight guards combined |
|---|---:|
| Original bytes | 320,000 |
| Anchors / first-return visits | 13,704 |
| Distinct return words | 12,351 |
| Bytes in length > 1 words visited once | 259,165 (80.9891%) |
| Edge bytes | 54,816 |
| Dictionary, span and pad bytes | 387,425 |
| Complete representation | 442,241 (1.3820 bytes/input byte) |

This refutes using the density condition, even together with frequent anchors,
as a sufficient condition for reused-word compactness. It does **not** establish
that the production kernel ultimately takes these blocks: the current dense
band also runs `within_cap`, which this reconstruction does not execute.
Synthesis 62's four-corpus alignment remains a useful observation; its
"regime-alignment law" and "structurally dead" language must stay scoped to
the tested families and selection rules, not become a universal classifier.

## The copied admission policy is older than its claimed contract

The digest-checked `#2132` `src/open_core.rs` admits outright below `3/20`,
considers the dense band below `7/25`, and caps retained nodes at `0.30*n`.
Production `6dadb163:src/open.rs` admits outright below `1/10`, considers
the dense band below `21/100`, and uses `0.27*n`. The probe's protocol and
`run_top3gram_arm` comment instead describe the current 0.21 boundary.
Moreover, that candidate dispatch tests only `open_cap(...).is_some()`;
it does not establish production's eventual `within_cap` acceptance.

The reconstructed guards are below **both** upper density cutoffs, so that
source discrepancy does not explain away their weak word reuse. It does mean
that the probe's general admission/fallback contract is not a faithful
implementation of the production policy. Its four-lane control is also its
standalone `emit_fwd_4lane_online` with lane buffers, not a call to the shipped
bounded-slab `lanes::walk`. Exact mathematical products and measured comparisons
between the recorded arms remain usable. A current production route or price
cannot be inferred from the "production control" name.

## Removing front-end passes still leaves the propagation problem

From all 140 archived valid held-out rows, pair each candidate repeat with its
four-lane control and compute
`candidate CE - discover - table - control CE`. This deliberately grants
discovery and table construction zero cost while retaining the observed
propagation, padding and emission. All 28 differences remain positive:

| Build/cache | Median residual gap | Smallest paired gap |
|---|---:|---:|
| Baseline warm | +381.56 ms | +372.04 ms |
| Baseline EVICT64 | +374.93 ms | +366.46 ms |
| Native warm | +377.84 ms | +363.79 ms |
| Native EVICT64 | +386.63 ms | +374.72 ms |

This is a bookkeeping subtraction, not a measured oracle or a lower bound on
a redesigned constructor. It shows why the existing discovery/table fusion
lever alone cannot close the **recorded** paid gap. It complements synthesis
58's enclosing-phase warning: source times the whole propagation region,
with no separate singleton/multi-row timers. The receipt's roughly 450–500 ms
attribution to multi-row nodes is an inference from variants and counts, not a
direct measurement. Four-way MLP changes batching, suffix storage and scheduling
too. Narrow-node work is a credible existing lever, but should be judged by
its actual full cost rather than an assumed removable 450–500 ms component.

## The move-structure space boundary is conditional, not a speed law

The digest-checked baseline Q3 table of `#2135` satisfies the exact identity
`bytes = 16*(balanced_bands + blocks)` in all four corpora. With
`alpha = balanced_bands/r`, the exact comparison with a `4*n` table is

`r/n < (1/4 - blocks/n)/alpha`.

The recorded balancing factors are `1.02849`, `1.05257`, `1.07044`, and
`1.04459`; their conditional density thresholds are respectively `0.24307`,
`0.23751`, `0.23355`, and `0.23933`. Thus 0.238 is a useful approximate value
for some observed factors, not one exact density threshold. These identities
price storage only. Four observed speed comparisons cannot make that storage
equality a universal speed crossover. No timings from separate implementations
are combined here, and no Q2/Q3 verdict is changed.

## Consequences for the existing investigations

`permutation-constructor-golf` already owns the required next work: preserve
this guard in its conformance panel; align or explicitly parameterize admission
against production; price a reuse guard including the cost of rejecting;
and test a substantive propagation change with full paid costs. No duplicate
claim is needed. `permutation-atlas-valuation` should retain the copied policy
and standalone control identity when importing the online baseline.
`permutation-product-discovery` can use the exact balancing-factor expression
without treating a fitted density or a storage inequality as a speed theorem.

Reproduce with `python3 docs/notebook/2026-12-02-open-admission-and-return-cost/verify.py --check`.
`summary.json` pins all source identities and preserves per-block structural
results and every paired subtraction. Frozen original results, including the
constructor's failed paid-cost and guard gates, remain intact. No decoder,
catalogue, surface or other holder's claim was modified. The audit completed
within its 60-minute registered budget; no timed reruns.
