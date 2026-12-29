---
description: "Stage 5 of mibz2: wiring the compressed permutation into navigable links, Lean flip/toPerm theorems, Rust OutQ16 batch writers, i9 cost decomposition, and levers tried."
---

# 5. Wiring the compressed permutation

When [induction](induction.md) finishes, the compressed first-return permutation is known only in piece form: a list of sealed bands saying which range of image rows maps to which domain interval and which return-word code it carries. Meanwhile, the exact destination rows inside each byte's bucket sit in the chunked `OutQ16` queues written during [Pass 1](pass-1.md). Wiring joins those two halves together, writing out a flat, directly indexable link table over the $m$ retained rows so [the tour's chase](chase.md) can follow the permutation at full speed without binary searching intervals.

<!-- stages:begin wiring-summary -->
| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
|---|---|
| **Abstract count** | `bands` — 827,858 total (mean 3,553/block, CV 0.214) |
| **Fitted unit price** | 0.39 ns/row + 17.0 ns/band ($R^2=0.984$) |
| **i9 cycle share (1T)** | **3.7%** (220.9 M cycles, 0.263 cyc/B, IPC 1.65) |
| **i9 cycle share (10T stream / direct)** | **4.6%** / **5.5%** |
| **i9 Top-Down L1 (1T default)** | Ret 39.7% · BadSpec 42.0% · FE 5.6% · BE 12.7% |
| **i9 planner headroom** | **20.3 ms** 1T (0.39→0.20 ns/row) / **25.2 ms** 10T CPU (0.45→0.22 ns/row; [#3759](https://github.com/lmmx/mibz2/pull/3759)) |
| **Atlas role** | **Constructor** |
<!-- stages:end wiring-summary -->

## What the stage does

Wiring iterates over every sealed band emitted by induction. Each band spans some count of retained rows and carries a single word code (either a literal byte, an inline word index, or a `LONG` word handle). Using `Reader::wire` (for forward-only links) or `XorReader::wire_xor` (for bidirectional XOR links, used only for blocks of 65,536 kept rows or more whose word codes need more bits than the forward walks allow), the stage drains the matching number of retained row ranks from the corresponding byte's `OutQ16` queue in Pass 1's output buffer and writes one 4-byte entry `links[row]` per retained row.

On the forward path, `fill_fwd_8` processes eight rows at a time without per-row bounds checks whenever a queue chunk has enough entries left; on the XOR path, `cell_xor_4x` XORs both endpoints into four cells at a stroke so a walker can traverse a cycle in either direction using a single link word per row. [The tour's chase](chase.md) takes forward links only. Wiring is the smallest of the eight stages by cycle share on the single-thread and streaming paths, yet it suffers the highest branch-miss rate in the entire decoder because band widths vary unpredictably across the 3,553 bands of an average Wikidata block.

<aside class="il-gloss" markdown>**Why a 3.7% stage has a 12.5% branch-miss rate.** Wiring performs very few instructions per output byte (`0.43 Insns/B`), so almost every branch is either a band-width loop exit or a queue-chunk boundary check. On the i9, 42% of wiring's single-thread pipeline slots go to Bad Speculation—and in `10t_direct`, first-touch allocation and cache contention push its backend bound to 48% and halve its IPC from 1.55 to 1.02.</aside>

### What a band is, exactly

A band is the part of one live node of the eliminated interval exchange that lies in one terminating-byte bucket: a run of consecutive rows that map to consecutive queue ranks and share one return word. The seal writes one band per such piece and never joins neighbours, so a band count is a count of nodes plus bucket splits. On the 233 Open Wikidata blocks (instrumented 0.5.35 sources) that is 3,502.6 nodes and 50.5 bucket splits per block, 3,553.0 in all, and the cost map's `bands` column equals it on every block. Literal bands (a bare byte, code below 256) are 1,970 of them per block, 55.4%, and carry 81.6% of the rows; the other 1,583 carry inline or long words (`bands_short` plus `bands_long`). Of the literal bands, 918 per block (25.8% of all bands) directly continue the previous band in the same bucket (same code, contiguous rows, contiguous ranks) and could be one. Merging them in the shipped wiring kernel makes it 13% cheaper on the warm VM (233/233 byte-exact), about 0.3–0.4 ms of wall at the full-decode price, so it is recorded, not pursued ([receipt](https://github.com/lmmx/mibz2/blob/master/research/explorations/psi-closure-decay/shipped-bands/README.md)).

## The mathematics

After elimination halts at width $m = S.\mathrm{totalWidth}$, the surviving state $S$ is a well-formed `WordIET` representing the backward [first-return map](../blog/2026-12-19-costs-defined-by-the-proof.md) $\mathrm{LF}_{[0, m)}$ on $[0, m)$. To reconstruct the original text in forward order, the tour must step along the **inverse** permutation $\Psi_{[0, m)} = \mathrm{LF}_{[0, m)}^{-1}$.

In [`LeanBwt/IET.lean`](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean) ([Proving what unsafe Rust takes on trust](../blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust.md)), inverting a discrete [interval exchange](../blog/2026-11-10-rauzy-veech-reconstruction.md) requires no algebra beyond swapping its domain and image orders (`WordIET.flip`):

$$
\begin{aligned}
S^{\mathrm{flip}} := (\text{top} &= S.\text{bot},\;\; \text{bot} = S.\text{top}, \\
\text{width} &= S.\text{width},\;\; \text{word} = S.\text{word}).
\end{aligned}
$$

Evaluating $S^{\mathrm{flip}}$ at any retained row $k \in [0, m)$ locates the unique band $b$ containing $k$ in $S.\mathrm{bot}$ (at intra-band offset $\delta = k - \mathrm{startOf}(S.\mathrm{bot}, b)$) and translates it rigidly to the corresponding coordinate in $S.\mathrm{top}$:

$$
\begin{aligned}
\Psi_m(k) &= S^{\mathrm{flip}}.\mathrm{eval}(k) \\
&= \mathrm{startOf}(S.\mathrm{top}, b) + \bigl(k - \mathrm{startOf}(S.\mathrm{bot}, b)\bigr).
\end{aligned}
$$

Two Lean theorems certify that wiring is exact and bijective: `WordIET.eval_flip_eval` proves $S.\mathrm{eval}(S^{\mathrm{flip}}.\mathrm{eval}(k)) = k$ for every $k < m$, and `WordIET.toPerm` packages $S.\mathrm{eval}$ and $S^{\mathrm{flip}}.\mathrm{eval}$ into a verified bijection $\mathrm{Equiv.Perm}(\mathrm{Fin}\,m)$. In Rust, each sealed band supplies the source interval and word code, while the drained `OutQ16` rank supplies $\mathrm{startOf}(S.\mathrm{top}, b) + \delta$, materialising the lookup array `links[k] = (Ψ_m(k), code(k))` (or the XOR pair `prev(k) ⊕ next(k)`).

One further fact is proved about the retained map: on two rows of one F-bucket whose successors are both retained (the one-byte, literal rows) $\Psi_m$ is strictly increasing (`psi_m_strictMono_on_literal_bucket`). On the 233 blocks that is 0 descents in 21,571,902 adjacent literal pairs, and 99.4% of them advance the queue rank by exactly one, which is why literal bands are long runs and why every descent of $\Psi_m$ involves a non-literal row. The census of how this order decays under composition is in the [closure-decay atlas entry](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-22-closure-decay.md).

## Formal statements in Lean

`LeanBwt/IET.lean` proves well-formedness preservation under `flip`, exact two-sided inverse identity (`eval_flip_eval`), and bijectivity (`toPerm`). `LeanBwt/TwoStepSelection.lean` adds the Zero-Hole Predecessor Theorems (`bipartite1Elim_zero_hole_pred`, `debruijn2Elim_zero_hole_pred`), formally justifying zero-`new_id` predecessor addressing for disjoint 1-gram and 2-gram De Bruijn cuts.

<!-- stages:begin wiring-lean-table -->
| Declaration | Kind | Source | Role |
|---|---|---|---|
| [`LeanBwt.WordIET.flip`](https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.flip) | `def` | [IET.lean:204](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L204) | Swaps `top` and `bot` orders to form the forward first-return map `Ψ_m` from `LF_m`. |
| [`LeanBwt.WordIET.eval`](https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.eval) | `def` | [IET.lean:208](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L208) | Piecewise translation mapping each active row to its image coordinate in `[0, m)`. |
| [`LeanBwt.WordIET.toPerm`](https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.toPerm) | `def` | [IET.lean:263](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L263) | Certifies that the wired piecewise map is a bijection `Equiv.Perm (Fin m)`. |
| [`LeanBwt.WordIET.eval_flip_eval`](https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.eval_flip_eval) | `theorem` | [IET.lean:247](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L247) | Proves `S.eval (S.flip.eval k) = k`: forward and backward wired maps are exact inverses. |
| [`LeanBwt.bipartite1Elim_zero_hole_pred`](https://lmmx.github.io/mibz2/lean/LeanBwt/TwoStepSelection.html#LeanBwt.bipartite1Elim_zero_hole_pred) | `theorem` | [TwoStepSelection.lean:682](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TwoStepSelection.lean#L682) | 1-gram Zero-Hole Predecessor Theorem: disjoint `A ∩ B` keeps every predecessor `F`-bucket in `A` hole-free. |
| [`LeanBwt.debruijn2Elim_zero_hole_pred`](https://lmmx.github.io/mibz2/lean/LeanBwt/TwoStepSelection.html#LeanBwt.debruijn2Elim_zero_hole_pred) | `theorem` | [TwoStepSelection.lean:713](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TwoStepSelection.lean#L713) | 2-gram Zero-Hole Predecessor Theorem: disjoint `A₂ ∩ B₂` keeps predecessor sub-intervals hole-free for zero-`new_id` wiring. |
| [`LeanBwt.RankGapIntervals.intervalCut_valid`](https://lmmx.github.io/mibz2/lean/LeanBwt/RankGapIntervals.html#LeanBwt.RankGapIntervals.intervalCut_valid) | `theorem` | [RankGapIntervals.lean:29](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/RankGapIntervals.lean#L29) | Eligible intervals whose LF predecessors lie outside the candidate set give an independent two-step cut. |
| [`LeanBwt.TicketWire.wire_of_counters`](https://lmmx.github.io/mibz2/lean/LeanBwt/TicketWire.html#LeanBwt.TicketWire.wire_of_counters) | `theorem` | [TicketWire.lean:165](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TicketWire.lean#L165) | Prove the same labelled edge relation from stable ranks, cursor counts and three width classes. |
| [`LeanBwt.TicketWire.packed_fields`](https://lmmx.github.io/mibz2/lean/LeanBwt/TicketWire.html#LeanBwt.TicketWire.packed_fields) | `theorem` | [TicketWire.lean:180](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TicketWire.lean#L180) | Recover the exact successor and code with bit 31 clear under the lane limits. |
| [`LeanBwt.AdditionalFacts.ramp_of_span`](https://lmmx.github.io/mibz2/lean/LeanBwt/AdditionalFacts.html#LeanBwt.AdditionalFacts.ramp_of_span) | `theorem` | [AdditionalFacts.lean:109](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/AdditionalFacts.lean#L109) | A strictly increasing queue of the minimum possible span has only unit increments. |
| [`LeanBwt.LiteralMonotone.psi_m_eq_psi_of_forward_literal`](https://lmmx.github.io/mibz2/lean/LeanBwt/LiteralMonotone.html#LeanBwt.LiteralMonotone.psi_m_eq_psi_of_forward_literal) | `theorem` | [LiteralMonotone.lean:27](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/LiteralMonotone.lean#L27) | On a row whose successor is retained, the first-return map equals the ground forward map (one-byte word). |
| [`LeanBwt.LiteralMonotone.psi_m_strictMono_on_literal_bucket`](https://lmmx.github.io/mibz2/lean/LeanBwt/LiteralMonotone.html#LeanBwt.LiteralMonotone.psi_m_strictMono_on_literal_bucket) | `theorem` | [LiteralMonotone.lean:40](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/LiteralMonotone.lean#L40) | Two forward-literal rows of one F-bucket never descend: the forward retained map is strictly increasing on them. |
| [`LeanBwt.LiteralMonotone.no_descent_between_adjacent_literals`](https://lmmx.github.io/mibz2/lean/LeanBwt/LiteralMonotone.html#LeanBwt.LiteralMonotone.no_descent_between_adjacent_literals) | `theorem` | [LiteralMonotone.lean:61](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/LiteralMonotone.lean#L61) | Contrapositive: no descent between forward-literal rows of one bucket (0 in 21,571,902 pairs on 233 blocks). |
<!-- stages:end wiring-lean-table -->

## Rust implementation

Wiring is orchestrated by `wire_fwd_edges` and `wire_xor_edges` in `src/open.rs`, delegating queue draining and unrolled 4/8-wide link packing to `Reader::wire` and `XorReader::wire_xor` in `src/open/outq.rs`.

<!-- stages:begin wiring-rust-table -->
| Function | Source | Role |
|---|---|---|
| [`wire_fwd_edges`](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L2004) | [src/open.rs:2004](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L2004) | Wires forward-only `links[row] = (next_row, word_code)` entries from sealed bands and Pass 1 queues. |
| [`wire_xor_edges`](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L1962) | [src/open.rs:1962](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L1962) | Wires bidirectional XOR links (`prev ^ next`) for large blocks whose word codes don't fit the forward walks. |
| [`Reader::wire`](https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L1184) | [src/open/outq.rs:1184](https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L1184) | Drains per-byte `OutQ16` rank queues across chunks and writes forward links in 4/8-wide batches. |
| [`XorReader::wire_xor`](https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L1099) | [src/open/outq.rs:1099](https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L1099) | 4-wide XOR edge writer (`cell_xor_4x`) matching queue ranks against band destinations. |
| [`fill_fwd_8`](https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L718) | [src/open/outq.rs:718](https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L718) | Unrolled 8-row forward link pack writing `(dst, code)` pairs without per-row branches. |
| [`scatter`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/rank-gap-streams/intervals/scatter.rs#L94) | [research/composition-probes/rank-gap-streams/intervals/scatter.rs:94](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/rank-gap-streams/intervals/scatter.rs#L94) | Research kernel. Emit exact-width or padded two-letter links with one destination per interval. |
| [`FlatQ16::issue`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/width.rs#L49) | [research/composition-probes/carried-facts/trials/width.rs:49](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/width.rs#L49) | Research overlay. Clip a solved interval at saved epoch cursors while issuing width tickets. |
| [`Widths::wire`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/width.rs#L99) | [research/composition-probes/carried-facts/trials/width.rs:99](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/width.rs#L99) | Research overlay. Consume the three classes with exact, bounded fills. |
<!-- stages:end wiring-rust-table -->

## Cost decomposition

Notice the jump in explanatory power when `bands` joins `m`: retained row count `m` alone explains only $69.8\%$ of wiring time (with a $+32.5\%$ intercept), whereas `m + bands` explains **$98.4\%$** (`0.39 ns/row + 17.0 ns/band`). That split confirms directly what the i9 hardware counters report: almost all of wiring's branch-misprediction tax sits in the per-band loop dispatch (`17.0 ns/band`), while per-row link emission (`0.39 ns/row`) runs near sequential memory speed.

<!-- stages:begin wiring-cost-table -->
### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
|---|---:|---:|---:|---:|---|
| 1T `decode` (default) | 220.9 M (3.7%) | 0.43 | 1.65 | 6.50 | 39.7 / 42.0 / 5.6 / 12.7% |
| 1T `decode` (`jcc32`) | 219.5 M (3.7%) | 0.44 | 1.68 | 6.52 | 40.1 / 41.1 / 5.3 / 13.5% |
| 10T stream (default) | 235.7 M (4.6%) | 0.43 | 1.55 | 6.53 | 36.9 / 39.3 / 5.4 / 18.3% |
| 10T direct (default) | 399.4 M (5.5%) | 0.48 | 1.02 | 7.02 | 23.7 / 24.9 / 3.2 / 48.2% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | $R^2$ | RMSE / Int | Fitted slopes |
|---|---|---:|---|---|
| wiring (VM 1T) (93.8 µs) | `m (tour_len)` | **0.6977** | 12.0 µs (12.8%) · +32.5% | `m` 0.56 ns |
| wiring (VM 1T) (93.8 µs) | `m + bands` | **0.9843** | 2.7 µs (2.9%) · -11.5% | `m` 0.39 ns, `bands` 17.0 ns |
<!-- stages:end wiring-cost-table -->

### Inside the stage

<!-- stages:begin wiring-substage-table -->
From the cost map (`m + bands` explains 98.43% of block-to-block variance) and i9 stage counters (`#3718`).

| Sub-stage / component | Count or share | Measured cost / mechanism |
|---|---|---|
| Per-band setup and cursor/epoch dispatch (`bands` term) | 827,858 sealed bands across 233 Open blocks (mean 3,553/block = 3,502.6 live nodes + 50.5 bucket splits; 55.4% literal bands carrying 81.6% of rows); 12.5% branch miss rate on i9 | 17.0 ns/band on VM; accounts for 42.0% BadSpec at 1T (39.3% at 10T stream) |
| Adjacent literal bands the seal does not coalesce | 918 per block (25.8% of bands): same code, contiguous rows and queue ranks, from separate live nodes | shipped wiring kernel 13% cheaper with them merged (0.22-0.24 to 0.19-0.21 ns/row, warm VM, 233/233 exact); about 0.3-0.4 ms wall; STOP |
| Per-retained-row link emission (`m` term, `fill_fwd_8` / `cell_xor_4x`) | 26,567,581 retained rows across 233 Open blocks (mean 114,024/block) | 0.39 ns/row on VM; sequential chunked writes into `4 B × m` links array |
| 10T direct vs streaming gap | 399.4 M cyc (48.2% BE, IPC 1.02) in `10t_direct` vs 235.7 M cyc (18.3% BE, IPC 1.55) in `10t_stream` | +69% cycles under 10T direct contention and demand-zero page pressure |
<!-- stages:end wiring-substage-table -->

## Permutation atlas role

**Atlas role: Constructor.** Together with [induction](induction.md), wiring completes the atlas constructor. Induction computes the compressed permutation in interval-exchange form, and wiring compiles those intervals into the dense per-row representation that [the tour's chase](chase.md) consumes. Any atlas product that changes how retained rows are numbered or stored—such as cache-friendly row relabelling or pair-doubled edges—changes wiring directly.

## Levers tried

Batched 8-row forward and 4-row XOR draining (`fill_fwd_8`, `cell_xor_4x`) keep wiring below 5% of total streaming cycles. Four ambitious constructor experiments that tried to move extra work into wiring—piecewise pair-doubling of $\Psi_m$, piggybacking rank-fold ruler offsets onto wiring, fusing wiring directly into elimination (`A6c`), and post-wiring run-space `W3` two-step literal contraction (`#3768`)—were all killed because they broke batched draining or shattered writes across thin runs (`1.59–1.84` rows/run vs `32.1` rows/band in shipped Open), leaving `W3` scattering at `1.94 ns/elim` flat oracle / `2.22 ns/row` streaming even with free `0.00 ns` selection against the `1.12–1.68 ns/elim` Rank-3 budget.

<!-- stages:begin wiring-levers-table -->
| Lever | Status | Change | Measured outcome | Record |
|---|---|---|---|---|
| 8-wide batched queue wiring (`fill_fwd_8` / `cell_xor_4x`) | **Kept** | Amortises queue-chunk boundary checks across 8-row and 4-row slices inside `OutQ16`. | Wiring is only 3.7% of 1T cycles (4.6% of 10T stream) at 0.43 insns/B. | [src/open/outq.rs](https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L651) |
| Piecewise pair-doubled map inside Open wiring | **Killed** | Composed two steps of `Ψ_m` per affine piece during wiring to halve chase hops. | Piecewise composition fragmented to 1.90 rows/piece on 116 Wikidata blocks, exceeding the 0.75 ns/row break-even ceiling. | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Fused rank-fold ruler offsets inside wiring | **Killed** | Piggybacked ruler-offset calculation onto wiring to eliminate lane assembly. | 650.8M Ir (24.5 Ir/row; fused floor 385.1M) against smaller avoided assembly. | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Fused elimination + dual-space wiring (`A6c` fusion) | **Killed** | Tried writing links directly during elimination to skip the separate wiring pass. | Broke SIMD `Reader::wire` batching (`wire_dual_space` 2.20x slower, `fused_elim` +3.66 ms). | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Post-wiring / run-space `W3` two-step literal contraction (`#3768`) | **Killed** | Used Zero-Hole Predecessor addressing (`TwoStepSelection.lean`) to wire 2-byte contracted edges in `v`-order (`W3`) without `WordIET` strips or `new_id[]`. | Closed by the irreducible `W3` scatter floor: thin `L`-runs shatter writes to `1.59–1.84` rows/run (vs `32.1` rows/band in shipped Open), costing `1.94 ns/elim` flat oracle (`0.58× S_m`) / `2.22 ns/row` streaming (`0.64–0.67× S_m`) even with free `0.00 ns` selection against the `1.12–1.68 ns/elim` (`0.35–0.50× S_m`) budget; byte-exact `FULL_1GRAM` `3.39×` / `FULL_2GRAM` `4.59× S_m`. | [Atlas oracle journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-atlas-oracle.md) |
| Two-letter intervals from retained gaps | **Stopped** | Require two adjacent eligible rows with a common label and no predecessor conflict. Write 16 words into a padded bucket and repair later slots in increasing order. | Mean width reached 3.14, but only 9.74% of retained rows could be cut. At most 0.968 ms projected savings on ×4 even with free tickets and remapping. | [Literal intervals](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md) |
| Omit entire ramp queues | **Stopped** | W4 tracks endpoints during split MTF and reconstructs a certified queue from the first rank and a constant stride. | Only 609 of 14,386,594 records qualify, covering 2,235 retained rows. Endpoint tracking dominates. | [Handoff screen](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs) |
| Resolve epochs at seal | **Stopped** | W1 issues 842,369 tickets in three width classes with the high field ready. Count both ticket production and wiring. | Local paired kernel ratios were 0.8941 and 0.8193 with exact labels on 233 blocks. Held worker ratios were 0.9677 and 0.9944. On the i9 at ten threads, Wikidata ×4 measured 98.310 → 98.539 ms default and 98.900 → 98.804 ms aligned. Paired ratios 1.00293 and 1.00001. STOP at the registered transfer gate. | [Width queues](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c18--width-queues-on-the-i9) |
| Branchless masked tail for short bands (`wire-branchless`, Rank 7a) | **Kept** | Span ≤ 16 bands written with two overlapping masked stores instead of a per-band branch cascade. | Wiring 48.09 → 31.26 ms CPU×4 (about 0.294 ns/row). The cost map's 17.0 ns/band was fitted before this; it is not a marginal price in the shipped decoder. | [docs/journal/2026-12-19-worker-kernel-stack.md](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-worker-kernel-stack.md) |
| Coalesce adjacent literal bands at the seal | **Killed** | Join literal bands that continue the previous one (same bucket, contiguous rows and ranks, same code): 918 of 3,553 bands per block. | Shipped kernel 13% cheaper on Wikidata, 9% on distinct blocks (exact); 3.5–4.0 ns saved per removed band (8.1 on distinct), about 0.3–0.55 ms wall before the seal-side check that finds them. Same population as the earlier 27.26% mergeable-band figure. | [docs/journal/2026-12-22-psi-closure-decay.md](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-22-psi-closure-decay.md) |
| Literal-pair contraction and monotone plain wiring | **Killed** | Use the literal-pair order lemma to delete pair rows (pull form, no class lookup) or to turn wiring into contiguous per-band fills. | Contraction nets 1.5–1.9 ms wall (free ceiling 4.2 ms); plain wiring has at most 1.8–1.9 ms of a 3.2 ms stage removable by any layout. | [docs/journal/2026-12-22-psi-closure-decay.md](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-22-psi-closure-decay.md) |
<!-- stages:end wiring-levers-table -->

## External primitive catalogue

<!-- stages:begin wiring-catalogue-table -->
Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `c7772c120512`). Full catalogue: [`primitive-catalogue.json`](https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json).

| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |
|---|---|---|---:|---:|---:|---|
| `cmp32_avx2` (`dp_stream_compact_vpermd_u32`) | `avx2_vpermd_lut` | data-parallel / AVX2 (public literature) | 0.281 (4.26) | 0.286 (4.33) | 0.790× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp32_ref` (`dp_stream_compact_vpermd_u32`) | `scalar_ref` | data-parallel / AVX2 (public literature) | 0.854 (12.93) | 0.860 (13.03) | 2.391× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `hist_tiled` (`libcubwt_tiled_histogram_scan`) | `portable_4way_tiled` | libcubwt (algo only) (Apache-2.0 (algo)) | 0.354 (74.22) | 0.352 (73.93) | 1.010× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pbig_ref` (`libsais_prefix_bigrams_simd`) | `scalar_ref` | libsais (Apache-2.0 WITH LLVM-exception) | 0.305 (4.66) | 0.306 (4.67) | 1.000× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pbig_sse2` (`libsais_prefix_bigrams_simd`) | `sse2_prefix16` | libsais (Apache-2.0 WITH LLVM-exception) | 0.252 (3.85) | 0.255 (3.90) | 0.827× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pdep_bmi2` (`avx2_pdep_pext_scatter_extract`) | `bmi2_pdep` | Intel BMI2 ISA (clean-room idiom) | 0.443 (0.10) | 0.453 (0.11) | 0.756× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pdep_ref` (`avx2_pdep_pext_scatter_extract`) | `scalar_ref` | Intel BMI2 ISA (clean-room idiom) | 40.455 (9.58) | 40.509 (9.59) | 69.143× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pext_bmi2` (`avx2_pdep_pext_scatter_extract`) | `bmi2_pext` | Intel BMI2 ISA (clean-room idiom) | 0.444 (0.10) | 0.454 (0.11) | 0.759× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pext_ref` (`avx2_pdep_pext_scatter_extract`) | `scalar_ref` | Intel BMI2 ISA (clean-room idiom) | 40.918 (9.69) | 40.942 (9.69) | 69.926× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `psum_avx2` (`fastpfor_simd_prefix_sum_u32`) | `avx2_lane_doubling` | FastPFor (Apache-2.0) | 0.296 (4.49) | 0.301 (4.55) | 0.830× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `psum_ref` (`fastpfor_simd_prefix_sum_u32`) | `scalar_ref` | FastPFor (Apache-2.0) | 0.357 (5.40) | 0.358 (5.42) | 1.000× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `rank512` (`succinct_rank512_popcnt`) | `portable_popcnt_512` | paper (Vigna 2008) (clean-room from paper) | 5.068 (4.84) | 5.060 (4.83) | 1.037× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `run_lanes_ref` (`libsais_run_lanes_scatter`) | `scalar_ref` | libsais (Apache-2.0 WITH LLVM-exception) | 1.045 (219.12) | 1.053 (220.84) | 47.038× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `run_lanes_sse2` (`libsais_run_lanes_scatter`) | `sse2_run16` | libsais (Apache-2.0 WITH LLVM-exception) | 0.397 (83.23) | 0.374 (78.53) | 17.850× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `segscan_ref` (`dp_segmented_scan_add`) | `scalar_ref` | Blelloch 1990 (public literature) | 0.644 (9.74) | 0.648 (9.81) | 1.805× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `sel64_bmi2` (`succinct_select64_pdep_tzcnt`) | `bmi2_pdep_tzcnt` | paper (Pandey et al. 2017) (clean-room from paper) | 1.906 (0.45) | 1.716 (0.41) | 3.247× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `sel64_ref` (`succinct_select64_pdep_tzcnt`) | `scalar_ref` | paper (Pandey et al. 2017) (clean-room from paper) | 0.745 (0.18) | 0.806 (0.19) | 1.272× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `svb_ref` (`streamvbyte_unpack_vpshufb`) | `scalar_ref` | streamvbyte (Apache-2.0) | 4.381 (66.34) | 4.383 (66.36) | 12.290× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `svb_ssse3` (`streamvbyte_unpack_vpshufb`) | `ssse3_pshufb_lut` | streamvbyte (Apache-2.0) | 0.240 (3.64) | 0.251 (3.80) | 0.675× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `trans256` (`libsais_transpose_bucket2`) | `portable_tiled_16x16` | libsais (Apache-2.0 WITH LLVM-exception) | 0.837 (12.79) | 0.848 (12.96) | 2.745× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
<!-- stages:end wiring-catalogue-table -->

## Open questions

1. **Closing the `10t_direct` backend stall.** Wiring costs 235.7 M cycles in `10t_stream` (18.3% BE) but jumps to 399.4 M cycles in `10t_direct` (48.2% BE, IPC 1.02) for nearly identical instruction counts. Identifying why direct placement triggers extra cache or TLB stalls inside wiring could recover ~2% of 10T direct cycles.
2. **Pricing row relabelling for cache-local chasing.** The cost map shows that [the tour's chase](chase.md) slows superlinearly as the `4 B × m` links array spills out of L2 into shared L3. Could wiring—or an atlas constructor—relabel retained rows so the tour visits memory in a more sequential order for less than the chase saves? That trade-off is a primary target for paper pricing.
3. **Cutting per-band branch mispredictions.** At 12.5% BrMiss% and 42% BadSpec at 1T, wiring's per-band loop is the branchiest short stage in the decoder. This was answered after the cost map was fitted: branchless masked tail writes (Rank 7a, `wire-branchless`) shipped and cut the stage from 48.09 to 31.26 ms CPU×4, so `17 ns/band` is the pre-branchless coefficient, not a marginal price in the shipped decoder (measured marginal cost of a removable literal band: 3.5–4.0 ns on Wikidata, 8.1 ns on distinct blocks).

---

Previous: [4. Induction and elimination](induction.md) · Next: [6. The tour's chase](chase.md) · Back to [Decoder stages](index.md)
