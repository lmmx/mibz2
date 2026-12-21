# 5\. Wiring the compressed permutation

When [induction](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/stages/induction/index.md>) finishes, the compressed first-return permutation is known only in piece form: a list of sealed bands saying which range of image rows maps to which domain interval and which return-word code it carries. Meanwhile, the exact destination rows inside each byte's bucket sit in the chunked `OutQ16` queues written during [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/stages/pass-1/index.md>). Wiring joins those two halves together, writing out a flat, directly indexable link table over the \\(m\\) retained rows so [the tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/stages/chase/index.md>) can follow the permutation at full speed without binary searching intervals.

| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
| --- | --- |
| **Abstract count** | `bands` — 827,858 total (mean 3,553/block, CV 0.214) |
| **Fitted unit price** | 0.39 ns/row + 17.0 ns/band (\\(R^2=0.984\\)) |
| **i9 cycle share (1T)** | **3.7%** (220.9 M cycles, 0.263 cyc/B, IPC 1.65) |
| **i9 cycle share (10T stream / direct)** | **4.6%** / **5.5%** |
| **i9 Top-Down L1 (1T default)** | Ret 39.7% · BadSpec 42.0% · FE 5.6% · BE 12.7% |
| **i9 planner headroom** | **20.3 ms** 1T (0.39→0.20 ns/row) / **25.2 ms** 10T CPU (0.45→0.22 ns/row; [\#3759](<https://github.com/lmmx/mibz2/pull/3759>)) |
| **Atlas role** | **Constructor** |

## What the stage does

Wiring iterates over every sealed band emitted by induction. Each band spans some count of retained rows and carries a single word code (either a literal byte, an inline word index, or a `LONG` word handle). Using `Reader::wire` (for forward-only links) or `XorReader::wire_xor` (for bidirectional XOR links on large blocks), the stage drains the matching number of retained row ranks from the corresponding byte's `OutQ16` queue in Pass 1's output buffer and writes one 4-byte entry `links[row]` per retained row.

On the forward path, `fill_fwd_8` processes eight rows at a time without per-row bounds checks whenever a queue chunk has enough entries left; on the XOR path, `cell_xor_4x` XORs both endpoints into four cells at a stroke so later walkers can traverse a cycle in either direction using a single link word per row. Wiring is the smallest of the eight stages by cycle share on the single-thread and streaming paths, yet it suffers the highest branch-miss rate in the entire decoder because band widths vary unpredictably across the 3,553 bands of an average Wikidata block.

**Why a 3.7% stage has a 12.5% branch-miss rate.** Wiring performs very few instructions per output byte (`0.43 Insns/B`), so almost every branch is either a band-width loop exit or a queue-chunk boundary check. On the i9, 42% of wiring's single-thread pipeline slots go to Bad Speculation—and in `10t_direct`, first-touch allocation and cache contention push its backend bound to 48% and halve its IPC from 1.55 to 1.02.

## The mathematics

After elimination halts at width \\(m = S.\\mathrm{totalWidth}\\), the surviving state \\(S\\) is a well-formed `WordIET` representing the backward [first-return map](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/blog/2026-12-19-costs-defined-by-the-proof/index.md>) \\(\\mathrm{LF}\_{\[0, m)}\\) on \\(\[0, m)\\). To reconstruct the original text in forward order, the tour must step along the **inverse** permutation \\(\\Psi\_{\[0, m)} = \\mathrm{LF}\_{\[0, m)}^{-1}\\).

In [`LeanBwt/IET.lean`](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean>) ([Proving what unsafe Rust takes on trust](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust/index.md>)), inverting a discrete [interval exchange](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/blog/2026-11-10-rauzy-veech-reconstruction/index.md>) requires no algebra beyond swapping its domain and image orders (`WordIET.flip`):

\\\[ \\begin{aligned} S^{\\mathrm{flip}} := (\\text{top} &amp;= S.\\text{bot},\\;\\; \\text{bot} = S.\\text{top}, \\\\ \\text{width} &amp;= S.\\text{width},\\;\\; \\text{word} = S.\\text{word}). \\end{aligned} \\\]

Evaluating \\(S^{\\mathrm{flip}}\\) at any retained row \\(k \\in \[0, m)\\) locates the unique band \\(b\\) containing \\(k\\) in \\(S.\\mathrm{bot}\\) (at intra-band offset \\(\\delta = k - \\mathrm{startOf}(S.\\mathrm{bot}, b)\\)) and translates it rigidly to the corresponding coordinate in \\(S.\\mathrm{top}\\):

\\\[ \\begin{aligned} \\Psi\_m(k) &amp;= S^{\\mathrm{flip}}.\\mathrm{eval}(k) \\\\ &amp;= \\mathrm{startOf}(S.\\mathrm{top}, b) + \\bigl(k - \\mathrm{startOf}(S.\\mathrm{bot}, b)\\bigr). \\end{aligned} \\\]

Two Lean theorems certify that wiring is exact and bijective: `WordIET.eval_flip_eval` proves \\(S.\\mathrm{eval}(S^{\\mathrm{flip}}.\\mathrm{eval}(k)) = k\\) for every \\(k \< m\\), and `WordIET.toPerm` packages \\(S.\\mathrm{eval}\\) and \\(S^{\\mathrm{flip}}.\\mathrm{eval}\\) into a verified bijection \\(\\mathrm{Equiv.Perm}(\\mathrm{Fin}\\,m)\\). In Rust, each sealed band supplies the source interval and word code, while the drained `OutQ16` rank supplies \\(\\mathrm{startOf}(S.\\mathrm{top}, b) + \\delta\\), materialising the lookup array `links[k] = (Ψ_m(k), code(k))` (or the XOR pair `prev(k) ⊕ next(k)`).

## Formal statements in Lean

`LeanBwt/IET.lean` proves well-formedness preservation under `flip`, exact two-sided inverse identity (`eval_flip_eval`), and bijectivity (`toPerm`). `LeanBwt/TwoStepSelection.lean` adds the Zero-Hole Predecessor Theorems (`bipartite1Elim_zero_hole_pred`, `debruijn2Elim_zero_hole_pred`), formally justifying zero-`new_id` predecessor addressing for disjoint 1-gram and 2-gram De Bruijn cuts.

| Declaration | Kind | Source | Role |
| --- | --- | --- | --- |
| [`LeanBwt.WordIET.flip`](<https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.flip>) | `def` | [IET.lean:204](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L204>) | Swaps `top` and `bot` orders to form the forward first-return map `Ψ_m` from `LF_m`. |
| [`LeanBwt.WordIET.eval`](<https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.eval>) | `def` | [IET.lean:208](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L208>) | Piecewise translation mapping each active row to its image coordinate in `[0, m)`. |
| [`LeanBwt.WordIET.toPerm`](<https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.toPerm>) | `def` | [IET.lean:263](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L263>) | Certifies that the wired piecewise map is a bijection `Equiv.Perm (Fin m)`. |
| [`LeanBwt.WordIET.eval_flip_eval`](<https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.eval_flip_eval>) | `theorem` | [IET.lean:247](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L247>) | Proves `S.eval (S.flip.eval k) = k`: forward and backward wired maps are exact inverses. |
| [`LeanBwt.bipartite1Elim_zero_hole_pred`](<https://lmmx.github.io/mibz2/lean/LeanBwt/TwoStepSelection.html#LeanBwt.bipartite1Elim_zero_hole_pred>) | `theorem` | [TwoStepSelection.lean:682](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TwoStepSelection.lean#L682>) | 1-gram Zero-Hole Predecessor Theorem: disjoint `A ∩ B` keeps every predecessor `F`-bucket in `A` hole-free. |
| [`LeanBwt.debruijn2Elim_zero_hole_pred`](<https://lmmx.github.io/mibz2/lean/LeanBwt/TwoStepSelection.html#LeanBwt.debruijn2Elim_zero_hole_pred>) | `theorem` | [TwoStepSelection.lean:713](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TwoStepSelection.lean#L713>) | 2-gram Zero-Hole Predecessor Theorem: disjoint `A₂ ∩ B₂` keeps predecessor sub-intervals hole-free for zero-`new_id` wiring. |
| [`LeanBwt.RankGapIntervals.intervalCut_valid`](<https://lmmx.github.io/mibz2/lean/LeanBwt/RankGapIntervals.html#LeanBwt.RankGapIntervals.intervalCut_valid>) | `theorem` | [RankGapIntervals.lean:29](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/RankGapIntervals.lean#L29>) | Eligible intervals whose LF predecessors lie outside the candidate set give an independent two-step cut. |
| [`LeanBwt.TicketWire.wire_of_counters`](<https://lmmx.github.io/mibz2/lean/LeanBwt/TicketWire.html#LeanBwt.TicketWire.wire_of_counters>) | `theorem` | [TicketWire.lean:165](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TicketWire.lean#L165>) | Prove the same labelled edge relation from stable ranks, cursor counts and three width classes. |
| [`LeanBwt.TicketWire.packed_fields`](<https://lmmx.github.io/mibz2/lean/LeanBwt/TicketWire.html#LeanBwt.TicketWire.packed_fields>) | `theorem` | [TicketWire.lean:180](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TicketWire.lean#L180>) | Recover the exact successor and code with bit 31 clear under the lane limits. |
| [`LeanBwt.AdditionalFacts.ramp_of_span`](<https://lmmx.github.io/mibz2/lean/LeanBwt/AdditionalFacts.html#LeanBwt.AdditionalFacts.ramp_of_span>) | `theorem` | [AdditionalFacts.lean:109](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/AdditionalFacts.lean#L109>) | A strictly increasing queue of the minimum possible span has only unit increments. |

## Rust implementation

Wiring is orchestrated by `wire_fwd_edges` and `wire_xor_edges` in `src/open.rs`, delegating queue draining and unrolled 4/8-wide link packing to `Reader::wire` and `XorReader::wire_xor` in `src/open/outq.rs`.

| Function | Source | Role |
| --- | --- | --- |
| [`wire_fwd_edges`](<https://github.com/lmmx/mibz2/blob/master/src/open.rs#L1617>) | [src/open.rs:1617](<https://github.com/lmmx/mibz2/blob/master/src/open.rs#L1617>) | Wires forward-only `links[row] = (next_row, word_code)` entries from sealed bands and Pass 1 queues. |
| [`wire_xor_edges`](<https://github.com/lmmx/mibz2/blob/master/src/open.rs#L1575>) | [src/open.rs:1575](<https://github.com/lmmx/mibz2/blob/master/src/open.rs#L1575>) | Wires bidirectional XOR links (`prev ^ next`) for large blocks walked from both ends. |
| [`Reader::wire`](<https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L1114>) | [src/open/outq.rs:1114](<https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L1114>) | Drains per-byte `OutQ16` rank queues across chunks and writes forward links in 4/8-wide batches. |
| [`XorReader::wire_xor`](<https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L1032>) | [src/open/outq.rs:1032](<https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L1032>) | 4-wide XOR edge writer (`cell_xor_4x`) matching queue ranks against band destinations. |
| [`fill_fwd_8`](<https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L651>) | [src/open/outq.rs:651](<https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L651>) | Unrolled 8-row forward link pack writing `(dst, code)` pairs without per-row branches. |
| [`scatter`](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/rank-gap-streams/intervals/scatter.rs#L94>) | [research/composition-probes/rank-gap-streams/intervals/scatter.rs:94](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/rank-gap-streams/intervals/scatter.rs#L94>) | Research kernel. Emit exact-width or padded two-letter links with one destination per interval. |
| [`FlatQ16::issue`](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/width.rs#L49>) | [research/composition-probes/carried-facts/trials/width.rs:49](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/width.rs#L49>) | Research overlay. Clip a solved interval at saved epoch cursors while issuing width tickets. |
| [`Widths::wire`](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/width.rs#L99>) | [research/composition-probes/carried-facts/trials/width.rs:99](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/width.rs#L99>) | Research overlay. Consume the three classes with exact, bounded fills. |

## Cost decomposition

Notice the jump in explanatory power when `bands` joins `m`: retained row count `m` alone explains only \\(69.8\\%\\) of wiring time (with a \\(+32.5\\%\\) intercept), whereas `m + bands` explains **\\(98.4\\%\\)** (`0.39 ns/row + 17.0 ns/band`). That split confirms directly what the i9 hardware counters report: almost all of wiring's branch-misprediction tax sits in the per-band loop dispatch (`17.0 ns/band`), while per-row link emission (`0.39 ns/row`) runs near sequential memory speed.

### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
| --- | ---: | ---: | ---: | ---: | --- |
| 1T `decode` (default) | 220.9 M (3.7%) | 0.43 | 1.65 | 6.50 | 39.7 / 42.0 / 5.6 / 12.7% |
| 1T `decode` (`jcc32`) | 219.5 M (3.7%) | 0.44 | 1.68 | 6.52 | 40.1 / 41.1 / 5.3 / 13.5% |
| 10T stream (default) | 235.7 M (4.6%) | 0.43 | 1.55 | 6.53 | 36.9 / 39.3 / 5.4 / 18.3% |
| 10T direct (default) | 399.4 M (5.5%) | 0.48 | 1.02 | 7.02 | 23.7 / 24.9 / 3.2 / 48.2% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | \\(R^2\\) | RMSE / Int | Fitted slopes |
| --- | --- | ---: | --- | --- |
| wiring (VM 1T) (93.8 µs) | `m (tour_len)` | **0.6977** | 12.0 µs (12.8%) · +32.5% | `m` 0.56 ns |
| wiring (VM 1T) (93.8 µs) | `m + bands` | **0.9843** | 2.7 µs (2.9%) · -11.5% | `m` 0.39 ns, `bands` 17.0 ns |

### Inside the stage

From the cost map (`m + bands` explains 98.43% of block-to-block variance) and i9 stage counters (`#3718`).

| Sub-stage / component | Count or share | Measured cost / mechanism |
| --- | --- | --- |
| Per-band setup and cursor/epoch dispatch (`bands` term) | 827,858 bands across 233 Open blocks (mean 3,553/block); 12.5% branch miss rate on i9 | 17.0 ns/band on VM; accounts for 42.0% BadSpec at 1T (39.3% at 10T stream) |
| Per-retained-row link emission (`m` term, `fill_fwd_8` / `cell_xor_4x`) | 26,567,581 retained rows across 233 Open blocks (mean 114,024/block) | 0.39 ns/row on VM; sequential chunked writes into `4 B × m` links array |
| 10T direct vs streaming gap | 399.4 M cyc (48.2% BE, IPC 1.02) in `10t_direct` vs 235.7 M cyc (18.3% BE, IPC 1.55) in `10t_stream` | \+69% cycles under 10T direct contention and demand-zero page pressure |

## Permutation atlas role

**Atlas role: Constructor.** Together with [induction](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/stages/induction/index.md>), wiring completes the atlas constructor. Induction computes the compressed permutation in interval-exchange form, and wiring compiles those intervals into the dense per-row representation that [the tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/stages/chase/index.md>) consumes. Any atlas product that changes how retained rows are numbered or stored—such as cache-friendly row relabelling or pair-doubled edges—changes wiring directly.

## Levers tried

Batched 8-row forward and 4-row XOR draining (`fill_fwd_8`, `cell_xor_4x`) keep wiring below 5% of total streaming cycles. Four ambitious constructor experiments that tried to move extra work into wiring—piecewise pair-doubling of \\(\\Psi\_m\\), piggybacking rank-fold ruler offsets onto wiring, fusing wiring directly into elimination (`A6c`), and post-wiring run-space `W3` two-step literal contraction (`#3768`)—were all killed because they broke batched draining or shattered writes across thin runs (`1.59–1.84` rows/run vs `32.1` rows/band in shipped Open), leaving `W3` scattering at `1.94 ns/elim` flat oracle / `2.22 ns/row` streaming even with free `0.00 ns` selection against the `1.12–1.68 ns/elim` Rank-3 budget.

| Lever | Status | Change | Measured outcome | Record |
| --- | --- | --- | --- | --- |
| 8-wide batched queue wiring (`fill_fwd_8` / `cell_xor_4x`) | **Kept** | Amortises queue-chunk boundary checks across 8-row and 4-row slices inside `OutQ16`. | Wiring is only 3.7% of 1T cycles (4.6% of 10T stream) at 0.43 insns/B. | [src/open/outq.rs](<https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L651>) |
| Piecewise pair-doubled map inside Open wiring | **Killed** | Composed two steps of `Ψ_m` per affine piece during wiring to halve chase hops. | Piecewise composition fragmented to 1.90 rows/piece on 116 Wikidata blocks, exceeding the 0.75 ns/row break-even ceiling. | [frontier/dead-ends.tsv](<https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv>) |
| Fused rank-fold ruler offsets inside wiring | **Killed** | Piggybacked ruler-offset calculation onto wiring to eliminate lane assembly. | 650.8M Ir (24.5 Ir/row; fused floor 385.1M) against smaller avoided assembly. | [frontier/dead-ends.tsv](<https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv>) |
| Fused elimination + dual-space wiring (`A6c` fusion) | **Killed** | Tried writing links directly during elimination to skip the separate wiring pass. | Broke SIMD `Reader::wire` batching (`wire_dual_space` 2.20x slower, `fused_elim` +3.66 ms). | [frontier/dead-ends.tsv](<https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv>) |
| Post-wiring / run-space `W3` two-step literal contraction (`#3768`) | **Killed** | Used Zero-Hole Predecessor addressing (`TwoStepSelection.lean`) to wire 2-byte contracted edges in `v`-order (`W3`) without `WordIET` strips or `new_id[]`. | Closed by the irreducible `W3` scatter floor: thin `L`-runs shatter writes to `1.59–1.84` rows/run (vs `32.1` rows/band in shipped Open), costing `1.94 ns/elim` flat oracle (`0.58× S_m`) / `2.22 ns/row` streaming (`0.64–0.67× S_m`) even with free `0.00 ns` selection against the `1.12–1.68 ns/elim` (`0.35–0.50× S_m`) budget; byte-exact `FULL_1GRAM` `3.39×` / `FULL_2GRAM` `4.59× S_m`. | [Atlas oracle journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-atlas-oracle.md>) |
| Two-letter intervals from retained gaps | **Stopped** | Require two adjacent eligible rows with a common label and no predecessor conflict. Write 16 words into a padded bucket and repair later slots in increasing order. | Mean width reached 3.14, but only 9.74% of retained rows could be cut. At most 0.968 ms projected savings on ×4 even with free tickets and remapping. | [Literal intervals](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md>) |
| Omit entire ramp queues | **Stopped** | W4 tracks endpoints during split MTF and reconstructs a certified queue from the first rank and a constant stride. | Only 609 of 14,386,594 records qualify, covering 2,235 retained rows. Endpoint tracking dominates. | [Handoff screen](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs>) |
| Resolve epochs at seal | **Stopped** | W1 issues 842,369 tickets in three width classes with the high field ready. Count both ticket production and wiring. | Local paired kernel ratios were 0.8941 and 0.8193 with exact labels on 233 blocks. Held worker ratios were 0.9677 and 0.9944. On the i9 at ten threads, Wikidata ×4 measured 98.310 → 98.539 ms default and 98.900 → 98.804 ms aligned. Paired ratios 1.00293 and 1.00001. STOP at the registered transfer gate. | [Width queues](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c18--width-queues-on-the-i9>) |

## Open questions

1. **Closing the `10t_direct` backend stall.** Wiring costs 235.7 M cycles in `10t_stream` (18.3% BE) but jumps to 399.4 M cycles in `10t_direct` (48.2% BE, IPC 1.02) for nearly identical instruction counts. Identifying why direct placement triggers extra cache or TLB stalls inside wiring could recover \~2% of 10T direct cycles.
2. **Pricing row relabelling for cache-local chasing.** The cost map shows that [the tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/stages/chase/index.md>) slows superlinearly as the `4 B × m` links array spills out of L2 into shared L3. Could wiring—or an atlas constructor—relabel retained rows so the tour visits memory in a more sequential order for less than the chase saves? That trade-off is a primary target for paper pricing.
3. **Cutting per-band branch mispredictions.** At 12.5% BrMiss% and 42% BadSpec at 1T, wiring's per-band loop is the branchiest short stage in the decoder. Whether branchless masked tail writes (analogous to Pass 1's overlapping AVX2 store) cut `17 ns/band` without hurting the `0.39 ns/row` bulk fill remains open.

---

Previous: [4\. Induction and elimination](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/stages/induction/index.md>) · Next: [6\. The tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/stages/chase/index.md>) · Back to [Decoder stages](<https://lmmx.github.io/mibz2/pr-preview/pr-3839/stages/index.md>)
