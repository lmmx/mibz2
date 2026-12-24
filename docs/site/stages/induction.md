---
description: "Stage 4 of mibz2: Rauzy–Veech induction and right-end elimination, Poincaré first-return mathematics, Lean theorems, Rust flat-tape loop, i9 cost decomposition, and levers tried."
---

# 4. Induction and elimination

Induction is the algorithmic heart of [Open](../blog/2026-11-19-open-returns.md) and the single heaviest worker stage on the ten-thread streaming path. Rather than chasing the Burrows–Wheeler permutation across all $n \approx 900{,}000$ rows of a block, Open eliminates the thick strips gathered in [Pass 1](pass-1.md) from the right end of an interval exchange, replacing the full permutation by its **first-return map** onto the roughly one tenth of rows ($m \approx 114{,}000$) that remain. Every thick strip removed along the way contributes its skipped symbols into concatenated return words stored on a flat byte tape, shrinking an $n$-step random walk into an $m$-step tour at roughly one elimination step for every 79 removed rows overall (mean 83 per block).

<!-- stages:begin induction-summary -->
| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
|---|---|
| **Abstract count** | `steps` — 2,668,970 total (mean 11,455/block, CV 0.214) |
| **Fitted unit price** | 38.2 ns/step total; 21.5 elim ($R^2=0.959$) |
| **i9 cycle share (1T)** | **15.0%** (898.9 M cycles, 1.072 cyc/B, IPC 2.67) |
| **i9 cycle share (10T stream / direct)** | **18.2%** / **14.4%** |
| **i9 Top-Down L1 (1T default)** | Ret 56.7% · BadSpec 27.9% · FE 3.4% · BE 12.0% |
| **i9 planner headroom** | **77.1 ms** 1T / **89.1 ms** 10T CPU total (`elimination`: 10.86 → 5.33 ns/step, 59.1 ms 10T; [#3759](https://github.com/lmmx/mibz2/pull/3759)) |
| **Atlas role** | **Constructor** |
<!-- stages:end induction-summary -->

## What the stage does

Induction runs in three consecutive sub-stages inside `induced_out_scratch_flat_with`:

1. **Arena construction (`elim_construct`):** builds the doubly linked *open-complement* auxiliary interval exchange. Each thick strip becomes a piece carrying its single byte `[c]` on both the domain list (`top`) and the image list (`bot`), while each gap of retained thin rows becomes a zero-word terminal piece placed at the left end of the active prefix. Total initial width is $m + n$.
2. **Right-end elimination (`elimination`):** repeatedly inspects the rightmost piece $x$ of `top` (width $w_x$) and the rightmost piece $y$ of `bot` (width $w_y$). Because both pieces end at the same right boundary $M$, the shorter piece sits entirely inside the suffix $[M - \min(w_x, w_y), M)$ being removed. The loop cuts that suffix away, updates at most two doubly linked list pointers, concatenates the composed return word $\mathrm{word}(x) \mathbin{\Vert} \mathrm{word}(y)$ onto the flat tape (`FlatTape::put`), and repeats until the active prefix reaches total width $m$. Repeated same-winner strict steps with a large width ratio are contracted algebraically via `power` (Euclidean spirals).
3. **Sealing (`elim_seal`):** walks the surviving bottom list (`assign_bottom`), deduplicates short inline return words (up to 16 bytes) and long flat-tape words into the block's word dictionary, and emits the sealed *bands* that [wiring](wiring.md) connects to Pass 1's per-byte queues.

<aside class="il-gloss" markdown>**Why identical abstract counts can move hardware time by 62%.** Herein lies the sharpest lesson of [Costs defined by the proof](../blog/2026-12-19-costs-defined-by-the-proof.md). Across variants `A` (verbatim), `B` (unchecked), `V6` (register-hoisted 16-bit links), and `V6b` (direct link stores), every single elimination step, branch choice, and tape write is bit-for-bit identical—yet kernel time drops nearly 30% from removing partial store-to-load forwarding and stack spills, while an un-folded `fill(0)` in `V6`'s arena construction emits 1.8 million `memset` calls and cancels 85% of that loop win in full context.</aside>

## The mathematics

Let $\pi \in \mathrm{Perm}(X)$ be a permutation on a finite set $X$ (for BWT inversion, $X = \mathrm{Fin}\,n$ and $\pi = \mathrm{LF}_L$) and let $S \subseteq X$ be any subset. By the pigeonhole principle (`exists_return`), every $x \in S$ returns to $S$ after a least positive **first-return time**

$$
\tau_S(x) := \min\{\, k \ge 1 : \pi^k(x) \in S \,\}.
$$

The **discrete [Poincaré](https://en.wikipedia.org/wiki/Poincar%C3%A9_recurrence_theorem){ .il-ref } first-return map** (`firstReturn`) and its **forward-order [return word](../blog/2026-11-12-rauzy-technical-companion.md)** (`returnWord`) are

$$
\pi_S(x) := \pi^{\tau_S(x)}(x) \in S,
\qquad
W_S(x) := \bigl[\, L(\pi^{\tau_S(x)-1}(x)),\; \dots,\; L(\pi^0(x)) \,\bigr].
$$

Notice the reversal in $W_S(x)$: because $\pi = \mathrm{LF}$ steps *backwards* in the original text while $\Psi = \mathrm{LF}^{-1}$ steps *forwards*, reversing the excursion order ensures that concatenating $W_S$ along $\pi_S^{-1} = \Psi_S$ emits the original block in forward order. When shrinking $S$ to a smaller subset $T \subseteq S$, the two-step tower law (`firstReturn_subset_two`) governs every row whose successor leaves $T$ and immediately returns:

$$
x \in T,\; y = \pi_S(x) \notin T,\; \pi_S(y) \in T
\implies
\pi_T(x) = \pi_S(y), \quad W_T(x) = W_S(y) \mathbin{\Vert} W_S(x).
$$

A **weighted discrete interval exchange** (`WordIET`) consists of duplicate-free domain and image piece lists `top`, `bot` over an active piece set, strictly positive piece widths $w : \iota \to \mathbb{N}_{>0}$, and piece words $\mathrm{word} : \iota \to \Sigma^*$, with total width $M = \sum_{a \in \text{top}} w(a)$. It **represents** $(\pi, L)$ (`WordIET.Represents`) when its piecewise translation `eval` agrees with $\pi_{[0, M)}$ and `wordAt` agrees with $W_{[0, M)}$ on every active row $k < M$.

One right-end elimination step (`WordIET.step`) compares the rightmost `top` piece $x$ (width $w_x$) and rightmost `bot` piece $y$ (width $w_y$), setting $w' = \mathrm{word}(x) \mathbin{\Vert} \mathrm{word}(y)$ and dropping $\Delta M = \min(w_x, w_y)$ rows from the right end in four mutually exclusive cases:

$$
\begin{aligned}
\textbf{selfClose}\;(x = y): &\quad \text{pop } x \text{ from top and bot}, \\
\textbf{botWins}\;(w_x < w_y): &\quad \text{move } x \text{ after } y \text{ in top},\; w(y) \leftarrow w_y - w_x,\; \mathrm{word}(x) \leftarrow w', \\
\textbf{topWins}\;(w_y < w_x): &\quad \text{move } y \text{ after } x \text{ in bot},\; w(x) \leftarrow w_x - w_y,\; \mathrm{word}(y) \leftarrow w', \\
\textbf{equal}\;(x \ne y,\, w_x = w_y): &\quad \text{replace } y \text{ with } x \text{ in top, pop } y \text{ from bot},\; \mathrm{word}(x) \leftarrow w'.
\end{aligned}
$$

The main theorem `WordIET.step_represents` proves that all four branches preserve `Represents π L`. Iterating `step` down to target width $m$ (`elimToWidth`) obeys three exact conservation laws proved in `LeanBwt/Cost.lean`:

$$
\begin{aligned}
N_{\text{steps}} &= N_{\text{self}} + N_{\text{bot}} + N_{\text{top}} + N_{\text{eq}}, \\
\sum_{t=1}^{N_{\text{steps}}} \Delta M_t &= M_0 - m,
\qquad
N_{\text{self}} + N_{\text{eq}} = |\mathrm{top}_0| - |\mathrm{top}_{\text{final}}|.
\end{aligned}
$$

On Open's auxiliary open-complement IET ($M_0 = m + n$, stopping at $m$), row conservation specialises to $\sum \Delta M_t = n$ and interval conservation specialises to $N_{\text{self}} + N_{\text{eq}} = \text{init\_nodes} - \text{final\_nodes}$.

## Formal statements in Lean

`LeanBwt/FirstReturn.lean`, `LeanBwt/Elimination.lean`, `LeanBwt/Cost.lean`, and `LeanBwt/TwoStepSelection.lean` contain the full mathematical proof of induction, its preservation invariant, its cost identities, and the validity (and non-locality) of two-step literal elimination—zero `sorry`s and only Lean's three standard axioms (`propext`, `Classical.choice`, `Quot.sound`). Each declaration below links to its generated [`doc-gen4` entry](https://lmmx.github.io/mibz2/lean/LeanBwt/Elimination.html) alongside its GitHub source line.

<!-- stages:begin induction-lean-table -->
| Declaration | Kind | Source | Role |
|---|---|---|---|
| [`LeanBwt.firstReturn`](https://lmmx.github.io/mibz2/lean/LeanBwt/FirstReturn.html#LeanBwt.firstReturn) | `def` | [FirstReturn.lean:116](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/FirstReturn.lean#L116) | Discrete Poincaré first-return permutation on any subset S of a finite type. |
| [`LeanBwt.returnWord`](https://lmmx.github.io/mibz2/lean/LeanBwt/FirstReturn.html#LeanBwt.returnWord) | `def` | [FirstReturn.lean:126](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/FirstReturn.lean#L126) | Forward-order return word collected along an excursion before returning to S. |
| [`LeanBwt.firstReturn_subset_two`](https://lmmx.github.io/mibz2/lean/LeanBwt/FirstReturn.html#LeanBwt.firstReturn_subset_two) | `theorem` | [FirstReturn.lean:180](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/FirstReturn.lean#L180) | Two-step tower law: skipping an eliminated row concatenates `returnWord(y) ++ returnWord(x)`. |
| [`LeanBwt.WordIET.step`](https://lmmx.github.io/mibz2/lean/LeanBwt/Elimination.html#LeanBwt.WordIET.step) | `def` | [Elimination.lean:162](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Elimination.lean#L162) | The four-case right-end elimination transition (`selfClose`, `botWins`, `topWins`, `equal`). |
| [`LeanBwt.WordIET.Represents`](https://lmmx.github.io/mibz2/lean/LeanBwt/Elimination.html#LeanBwt.WordIET.Represents) | `structure` | [Elimination.lean:295](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Elimination.lean#L295) | Induction invariant: `S.eval = firstReturn π [0, m)` and `S.wordAt = returnWord π L [0, m)`. |
| [`LeanBwt.WordIET.step_represents`](https://lmmx.github.io/mibz2/lean/LeanBwt/Elimination.html#LeanBwt.WordIET.step_represents) | `theorem` | [Elimination.lean:935](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Elimination.lean#L935) | Main correctness theorem: every `WordIET.step` preserves `Represents π L`. |
| [`LeanBwt.elimToWidth`](https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.elimToWidth) | `def` | [Cost.lean:219](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L219) | Runs `WordIET.step` to target width while accumulating exact `ElimCost` counts. |
| [`LeanBwt.elimToWidth_removed_sum`](https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.elimToWidth_removed_sum) | `theorem` | [Cost.lean:313](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L313) | Row conservation law: `Σ rowsRemoved + S'.totalWidth = S.totalWidth` (`= n` on Open's auxiliary IET). |
| [`LeanBwt.elimToWidth_piece_count`](https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.elimToWidth_piece_count) | `theorem` | [Cost.lean:350](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L350) | Interval conservation law: `selfClose + equal = S.top.length - S'.top.length`. |
| [`LeanBwt.zorichBatches`](https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.zorichBatches) | `def` | [Cost.lean:392](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L392) | Counts maximal consecutive same-winner strict runs as single Zorich batches. |
| [`LeanBwt.IsTwoStepLitElim`](https://lmmx.github.io/mibz2/lean/LeanBwt/TwoStepSelection.html#LeanBwt.IsTwoStepLitElim) | `structure` | [TwoStepSelection.lean:142](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TwoStepSelection.lean#L142) | Independent literal-in/literal-out elimination set `E ⊆ S \ {mark}` for two-step contraction. |
| [`LeanBwt.twoStepLitElim_valid`](https://lmmx.github.io/mibz2/lean/LeanBwt/TwoStepSelection.html#LeanBwt.twoStepLitElim_valid) | `theorem` | [TwoStepSelection.lean:177](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TwoStepSelection.lean#L177) | Proves any `IsTwoStepLitElim` set yields a valid first-return representation with 1-step or 2-step literal-pair words. |
| [`LeanBwt.subsetTour_bwt`](https://lmmx.github.io/mibz2/lean/LeanBwt/TwoStepSelection.html#LeanBwt.subsetTour_bwt) | `theorem` | [TwoStepSelection.lean:117](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TwoStepSelection.lean#L117) | Forward `firstReturn`-tour from `bwtOrigPtr` recovers exact `List.ofFn t` for any retained subset containing `mark`. |
| [`LeanBwt.oracleAltElim_not_local_LF`](https://lmmx.github.io/mibz2/lean/LeanBwt/TwoStepSelection.html#LeanBwt.oracleAltElim_not_local_LF) | `theorem` | [TwoStepSelection.lean:609](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/TwoStepSelection.lean#L609) | Witness `t = "$abxab"` proving alternating 2-step oracle parity is not a local function of `(L, F)` or `L`-runs. |
| [`LeanBwt.RankGaps.arena_eq`](https://lmmx.github.io/mibz2/lean/LeanBwt/RankGaps.html#LeanBwt.RankGaps.arena_eq) | `theorem` | [RankGaps.lean:80](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/RankGaps.lean#L80) | Both labelled orders agree in retained and full coordinates, including the terminal prefixes. |
| [`LeanBwt.RankGaps.count`](https://lmmx.github.io/mibz2/lean/LeanBwt/RankGaps.html#LeanBwt.RankGaps.count) | `def` | [RankGaps.lean:225](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/RankGaps.lean#L225) | Counts initial strips, nonempty gaps on both axes, the retained mark and the widest node. |
| [`LeanBwt.AdditionalFacts.shared_test`](https://lmmx.github.io/mibz2/lean/LeanBwt/AdditionalFacts.html#LeanBwt.AdditionalFacts.shared_test) | `theorem` | [AdditionalFacts.lean:87](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/AdditionalFacts.lean#L87) | Prove one packed OR and bound accepts exactly two inline lengths with a biased nonempty field. |
<!-- stages:end induction-lean-table -->

### Full `eliminate_narrow` loop proof (Anneal Plans A–C)

In [Section 9 of the Anneal trial journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-anneal-trial.md#9-full-eliminate_narrow-loop-proof-plans-ac-and-wordiet-bridge-statement) (research branch `research/anneal-elimination-chain-v6` at `ad6bd04c0`), Anneal extended verification from the eleven helper functions to all **18/18** callable bodies (`body_0`–`body_17`) of the `#![no_std]` raw-pointer extraction `elim_narrow_anneal` across **16,327 lines** of zero-`sorry` Lean (`maxHeartbeats 200000`, untainted receipt `9cc652ba…`, independent `con-ron` kernel replay of 7,890 declarations):

- **Plan A (coupled loop invariant & panic unreachability):** `CoupledInv` and `ElimListsInv` couple the disjoint arena and tape allocations (`limit < FLAT_SPACE`), proving **`0 < w ∧ w ≤ left`** at every loop head with `left > 0`, strong-induction termination on `left`, and that the post-loop `step_out_of_range()` (`panicAbort`) branch is **unreachable** on valid inputs.
- **Plan B (`join_word` discharging `inline_join`):** proves `stop + m + n` cannot wrap `usize` on the inline fast path, discharges `inline_join`'s `CallSiteSafetyV2` precondition, and frames existing tape bytes (`TapeOnlyAfterStop`).
- **Plan C (`put_cold_raw`):** verifies the straight-line raw-pointer rewrite of `FlatSlice::put` (`read_unaligned`, `write_unaligned`, `copy`) for UB-freedom, non-panic, and `WordInTape` across both overflow and write paths.
- **Statement-only `WordIET` bridge (`proof/Bridge.lean`, excluded from `request.json`):** 301 lines defining `ArenaRepresentsWordIET` and stating `eliminate_narrow_iter_refines_wordIET_step` across all four cases (`3` `sorry`s remaining, kept outside `Proof.lean` so the verified receipt stays untainted).

*Scope note:* elimination-chain V6 is not yet in `master`'s `src/` (PR #3724 received a `STOP` verdict on the i9 before `V6b`), so this proof covers shipped code only if V6/V6b merges.

## Rust implementation

The shipped Narrow and Wide flat-tape elimination constructor lives in `src/open/endpoint/out_scratch_flat.rs`, invoked from `Kernel::induced_shipped` in `src/open.rs`.

<!-- stages:begin induction-rust-table -->
| Function | Source | Role |
|---|---|---|
| [`Kernel::induced_shipped`](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L584) | [src/open.rs:584](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L584) | Dispatches into the flat-tape elimination constructor (`Narrow` ≤ 65,535 nodes, else `Wide`). |
| [`induced_out_scratch_flat_with`](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint/out_scratch_flat.rs#L487) | [src/open/endpoint/out_scratch_flat.rs:487](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint/out_scratch_flat.rs#L487) | Builds the open-complement auxiliary arena, executes elimination, and seals final bands. |
| [`FlatSliceElim::eliminate`](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint/out_scratch_flat.rs#L1701) | [src/open/endpoint/out_scratch_flat.rs:1701](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint/out_scratch_flat.rs#L1701) | Production four-case elimination loop with spiral contraction (`power`) and inline-16 tape joins. |
| [`FlatTape::put`](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint/out_scratch_flat.rs#L88) | [src/open/endpoint/out_scratch_flat.rs:88](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint/out_scratch_flat.rs#L88) | Concatenates two return words onto the flat byte tape (16-byte fast inline copy or cold `memmove`). |
| [`FlatSliceElim::assign_bottom`](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint/out_scratch_flat.rs#L1444) | [src/open/endpoint/out_scratch_flat.rs:1444](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint/out_scratch_flat.rs#L1444) | Walks the surviving bottom list after elimination to assign sealed band coordinates. |
| [`rank_nodes`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/rank-gap-streams/arena.rs#L6) | [research/composition-probes/rank-gap-streams/arena.rs:6](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/rank-gap-streams/arena.rs#L6) | Research probe. Build the narrow lists directly while scattering retained ranks and node IDs. |
| [`extra::bias`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/extension/count.rs#L56) | [research/composition-probes/carried-facts/extension/count.rs:56](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/extension/count.rs#L56) | Research census. Reserve the escape field when checking the proposed biased operand test. |
<!-- stages:end induction-rust-table -->

## Cost decomposition

Across the 233 Open Wikidata blocks, `steps` alone explains $96.2\%$ of elimination-loop time, and splitting steps into the three occurring `StepKind` branches (`bot_wins`, `top_wins`, `equal`, since `self_close = 0` on Wikidata) raises explained variance to **$98.6\%$** with a near-zero intercept. That three-case split does not price the cases causally, however. Re-fitted against the current V6b and BM8 loops it gives the same pattern (about 28–33 ns for `bot_wins`, 3–5 for `top_wins`, 22–25 for `equal`), but on the retained-ranks arena 71% of top-wins do write a word. Across exact alternative schedules of the same block, the labels price at only 12–18, 4–8 and 8–10 ns a put, and they explain half of the variance. What makes a step expensive is a mispredicted step kind or word emptiness, and both follow the interleaving of the two lists' boundaries ([elimination schedules](https://github.com/lmmx/mibz2/blob/master/research/permutation-constructor-probes/elim-order-expensive-steps/README.md)). On the physical i9, induction is retiring-capable (IPC 2.67 at 1T) yet loses roughly 28% of pipeline slots to Bad Speculation.

<aside class="il-gloss" markdown>**Why worker-side induction gains do not reach the wall in `10t_stream`.** Even though induction is the largest worker stage on the ten-thread streaming path (18.2% of total cycles), `StreamDecoder` runs a single serial scanner thread that takes **147.4 ms** out of **149.2 ms** median wall (`145.5 ms` in `huffman_scan` alone). Because that single scanner binds wall time, worker-side sensitivity is $\kappa = 0$: cutting induction cycles frees worker headroom without shortening `10t_stream` wall time (confirmed in `#3747`, where 10T stream measured `0.9958× [0.9577, 1.0353]` against the [#3759 cost planner's](https://github.com/lmmx/mibz2/pull/3759) `1.0000×` prediction). Induction's `89.0 ms` of 10T CPU headroom (`59.1 ms` `elimination` + `18.6 ms` `elim_seal` + `11.3 ms` `elim_construct`) translates to 10T wall savings only once scanning is parallelised (`10t_par_fused`, where $\kappa \approx 0.104$).</aside>

<!-- stages:begin induction-cost-table -->
### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
|---|---:|---:|---:|---:|---|
| 1T `decode` (default) | 898.9 M (15.0%) | 2.86 | 2.67 | 14.43 | 56.7 / 27.9 / 3.4 / 12.0% |
| 1T `decode` (`jcc32`) | 900.9 M (15.2%) | 2.98 | 2.78 | 14.42 | 58.6 / 26.7 / 3.3 / 11.4% |
| 10T stream (default) | 926.9 M (18.2%) | 2.86 | 2.59 | 14.54 | 54.8 / 27.4 / 3.6 / 14.2% |
| 10T direct (default) | 1042.1 M (14.4%) | 3.06 | 2.46 | 15.41 | 52.8 / 25.1 / 3.2 / 18.9% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | $R^2$ | RMSE / Int | Fitted slopes |
|---|---|---:|---|---|
| elim_construct (VM 1T) (95.7 µs) | `strips` | **0.9930** | 1.9 µs (2.0%) · -1.4% | `strips` 29.9 ns |
| elimination (VM 1T in-ctx) (247.1 µs) | `steps` | **0.9623** | 10.4 µs (4.2%) · +0.5% | `steps` 21.5 ns |
| elimination (VM 1T in-ctx) (247.1 µs) | `3 cases (bw, tw, eq)` | **0.9862** | 6.3 µs (2.5%) · -0.6% | `bot_wins` 34.1 ns, `top_wins` 6.17 ns, `equal` 30.3 ns |
| elimination (VM 1T in-ctx) (247.1 µs) | `steps + puts + put_bytes` | **0.9854** | 6.4 µs (2.6%) · -2.8% | `steps` 12.8 ns, `puts` 11.5 ns, `put_bytes` 0.19 ns |
| elim_seal (VM 1T) (85.2 µs) | `bands + bands_long` | **0.9863** | 2.2 µs (2.6%) · -4.6% | `bands` 20.0 ns, `bands_long` 39.6 ns |
| induction total (VM 1T) (441.6 µs) | `steps` | **0.9586** | 19.4 µs (4.4%) · +0.8% | `steps` 38.2 ns |
| induction total (VM 1T) (441.6 µs) | `3 cases (bw, tw, eq)` | **0.9846** | 11.8 µs (2.7%) · -0.4% | `bot_wins` 51.0 ns, `top_wins` 17.0 ns, `equal` 53.9 ns |

### Elimination lineage: fixed algorithm (`A`, `B`, `V6`) vs algorithmic batching (`Z`)

| Arm | Abstract steps / batches | VM 233-block total | VM vs `A` | VM ns/step | Mechanism |
|---|---|---:|---:|---:|---|
| **A (verbatim)** | 2,668,970 steps (exact match) | 60.83 ms | 1.000× | 22.79 | Bounds-checked slices, 32-bit link loads, inlined `put`. |
| **B (unchecked)** | 2,668,970 steps (exact match) | 46.20 ms | 0.760× | 17.31 | Unchecked indexing; exact same 2,668,970-step trace; exposes 16b/32b STLF on i9. |
| **V6 (reg-hoist 16-bit)** | 2,668,970 steps (exact match) | 38.86 ms | 0.639× | 14.56 | 16-bit link loads + register-hoisted tails/widths + outlined `put_slow`; identical trace. |
| **Z (Zorich batch)** | 1,644,702 batches (2,668,970 inner) | 57.55 ms | 0.946× | 21.56 | Zorich batching: −38.4% batches/splices (`1,644,702`), same `1,647,746` puts, +24.6% slower vs `B`. |
<!-- stages:end induction-cost-table -->

### Inside the stage

Splitting induction into its three measured sub-stages (`elim_construct`, `elimination`, and `elim_seal`) explains both where the time sits and why isolated loop screens must be checked in full context.

<!-- stages:begin induction-substage-table -->
Decomposed into three measured sub-stages from `research/cost-map/results/analysis-summary.json` (VM 1T, 233 Open Wikidata blocks) and the V6 in-context stage-bracket readback (`#3747`).

| Sub-stage / component | Count or share | Measured cost / mechanism |
|---|---|---|
| Arena construction (`elim_construct`: `node`, `append_to`, `close`) | 95.7 µs/block mean (21.7% of VM induction); 1,802,974 initial nodes, 755,021 strips | 29.9 ns/strip (R² = 0.9930); V6 `fill(0)` → 1.80M `memset` calls (+62% in `#3747`) |
| Elimination loop (`elimination`: `WordIET.step` / `FlatSliceElim::eliminate`) | 247.1 µs/block mean (56.0% of VM induction; ~9.6% of 1T decode in `#3747`); 2,668,970 steps | 21.5 ns/step (R² = 0.9623); 3-case fit: 34.1 `bw` / 6.2 `tw` / 30.3 `eq` ns (R² = 0.9862) |
| Sealing (`elim_seal`: `assign_bottom`, inline dictionary & band emission) | 85.2 µs/block mean (19.3% of VM induction); 827,858 bands (106,866 long > 16 B) | 20.0 ns/band + 39.6 ns/long band (R² = 0.9863) |
<!-- stages:end induction-substage-table -->

## Permutation atlas role

**Atlas role: Constructor.** Induction is the primary constructor of the permutation atlas. Starting from the implicit BWT permutation over $n$ rows, it constructs the compressed first-return permutation onto the $m$ retained rows together with the flat-tape dictionary of return words that every retained edge carries.

## Levers tried

The elimination lineage provides both a textbook machine-level victory (`V6` / `V6b` + `BM8`) and the canonical algorithmic cautionary tale ([Zorich batching](../blog/2026-12-19-costs-defined-by-the-proof.md), which cut abstract batches by 38.4% yet ran 25–27% slower because it doubled pointer-chase `prev` reads and added unpredictable run-exit branches while leaving all 1.65M tape concatenations unchanged). In the [#3759 cost planner's](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-cost-planner.md) 233-block `LIMIT` sweep, lowering elimination depth below `LIMIT = 16` loses steeply (`L=8`: `+7.2%`, `L=4`: `+18.9%`), while raising `LIMIT` to 20 saves only `0.57–0.69%` on paper before breaking Pass 1's single-YMM `w <= 16` AVX2 store. Attempting to cut $m$ further *outside* `WordIET` via post-wiring two-step literal elimination (`#3768`) is proved mathematically valid in `LeanBwt/TwoStepSelection.lean`, yet closed on `10t_par_fused` by a four-wall obstruction—decisively the irreducible `W3` scatter floor (`1.94 ns/elim` flat oracle / `2.22 ns/row` streaming even with free selection, against the `1.12–1.68 ns/elim` Rank-3 budget).

<!-- stages:begin induction-levers-table -->
| Lever | Status | Change | Measured outcome | Record |
|---|---|---|---|---|
| Open-complement flat-tape Narrow elimination (`out_scratch_flat.rs`) | **Kept** | Eliminates thick strips down to retained thin rows in a 16 B/node arena with 16-byte inline flat-tape words. | Up to −11% Wikidata 10T wall (v0.5.7); 2.67M steps replace 183M individual BWT hops. | [Open Returns](../blog/2026-11-19-open-returns.md) |
| V6 register-hoisted 16-bit links + outlined `put_slow` | **Parked** | Replaced 32-bit `prev` loads with 16-bit loads (killing STLF), hoisted tails/widths, outlined `put_slow` (spills 54→26). | −27.0% default / −28.9% JCC-32B on i9 kernel bench (`#3733`), but `fill(0)` → 1.80M `memset` calls (+62% `elim_construct`) cancelled 85% in context (`#3747`). | [V6 in-context journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-v6-in-context.md) |
| V6b direct-store link zeroing (rescue of V6) | **Candidate** | Replaces `fill(0)` slice call with direct zero stores to link words; preserves Anneal/B5 invariant. | Cuts `elim_construct` overhead +6.41→+2.66 ms; 0.970x paired 1T VM wall; queued on i9 (`bench-v6-in-context-i9`). | [V6 in-context journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-v6-in-context.md) |
| BM8: AVX2 32B inline `put` + inline AVX2 `put_slow` + sentinel store elim | **Candidate** | Layered on V6: widens inline join 16→32 B (−41% `put_slow` calls), removes 1.15M indirect `memmove` jumps. | −13.7% default / −10.5% JCC-32B on top of V6 (−21.5% Callgrind mispredicts); awaiting i9 kernel bench. | [Branch misprediction journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-branch-misprediction.md) |
| Zorich batching (`Z`, `#3696`) | **Killed** | Collapsed maximal same-winner strict runs into single batches and list splices. | Cut outer batches & splices −38.4% and insns −33.1%, yet ran +24.6% to +27.3% SLOWER (+50.6% branch misses, same 1.65M `puts`, 3.60 `prev` reads/step). | [Cost map journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-cost-map.md) |
| Branchless `cmov` on `aw.cmp(bw)` (BM1–BM6) & speculative empty stores (BM7/9/10) | **Killed** | Replaced sticky 3-way width branches with `cmov` or unconditional 32B stores. | BM1–BM6 +4.6% to +33.5% slower (serialised next-node address chain); BM7/9/10 saturated Port 4. | [Branch misprediction journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-branch-misprediction.md) |
| Residual thin-run elimination (`LIMIT 1 -> 0`) | **Killed** | Promoted width-1 runs into strips to shrink `m` further. | +13.03M elimination steps removed 10.85M codes, adding +361 ms C+E on VM. | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Post-wiring two-step literal elimination (`D_alt_2step_lit_oracle` / De Bruijn, `#3768`) | **Killed** | Eliminates an independent set of literal rows outside `WordIET` (proved valid in `TwoStepSelection.lean`), cutting `m` by −19.3% (1-gram), −26.0% (2-gram De Bruijn), or −38.1% (oracle). | Closed on `10t_par_fused` (`1.12–1.68 ns/elim` Rank-3 budget) by four walls—decisively the irreducible `W3` scatter floor (`1.94 ns/elim` flat oracle / `2.22 ns/row` streaming even with free selection; `FULL_2GRAM_RUNSPACE` `4.59× S_m`). | [Atlas oracle journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-atlas-oracle.md) |
| Direct construction in retained coordinates | **Kept** | Scatter two words per strip in stable byte order. Subtract thin ranks to recover terminal widths and close two contiguous ranges on top. | 233/233 identical labelled arenas. Rust 1.99.1 paid worker ratios on 116 held-out blocks were 0.950 and 0.922 (default and jcc32) against #3780. Full-decode i9 ×4 measured 98.614 → 94.494 ms default and 99.295 → 94.980 aligned. Paired ratios 0.96288 and 0.95562. KEEP for integration study at #3786. | [Retained ranks](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md) |
| Paired splice guard | **Stopped** | I4 biases nonempty tape lengths so two operands fit one threshold. Keep the empty word, escape and tape-capacity tests. | At most 0.261 ms for both old length tests. Biased addresses, length arithmetic and seal reads bring the paid forecast to 98.652 ms against 98.614 ms. | [Handoff screen](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs) |
| Exact elimination schedules (block orders, relabelings, two fronts, (1,1) pre-contraction) | **Stopped** | Permute or reflect the ~3,100 interval-compatible blocks of E between common cuts, relabel node ids, run two confluent fronts, or contract the 67% of blocks that are one piece on each side before the loop. Every arm keeps the first-return words and row order exactly. | Exact on 233 Wikidata and 15 held-out blocks. Best kernel-only effect is the (1,1) groups first: steps -3.3%, puts -5.5%, modelled mispredicts -15%, BM8 0.954-0.960, held-out 0.955. Finding the common cuts alone costs 0.49x the kernel, so every charged total is 1.13x-1.58x. Two interleaved fronts are 1.21x against 0.977x run in sequence, so the step is bound by mispredicted kind and empty-word branches, not by its link chain. STOP. | [Elimination schedules](https://github.com/lmmx/mibz2/blob/master/research/permutation-constructor-probes/elim-order-expensive-steps/README.md) |
<!-- stages:end induction-levers-table -->

## External primitive catalogue

<!-- stages:begin induction-catalogue-table -->
Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `c7772c120512`). Full catalogue: [`primitive-catalogue.json`](https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json).

| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |
|---|---|---|---:|---:|---:|---|
| `cmp32_avx2` (`dp_stream_compact_vpermd_u32`) | `avx2_vpermd_lut` | data-parallel / AVX2 (public literature) | 0.281 (4.26) | 0.286 (4.33) | 0.790× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp32_ref` (`dp_stream_compact_vpermd_u32`) | `scalar_ref` | data-parallel / AVX2 (public literature) | 0.854 (12.93) | 0.860 (13.03) | 2.391× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp8_ref` (`dp_stream_compact_vpshufb_u8`) | `scalar_ref` | data-parallel / Lemire (public literature) | 0.763 (11.56) | 0.797 (12.06) | 2.142× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp8_ssse3` (`dp_stream_compact_vpshufb_u8`) | `ssse3_pshufb_lut` | data-parallel / Lemire (public literature) | 0.175 (2.64) | 0.180 (2.73) | 0.489× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `p1_gap_ref` (`pass1_accum_gap_profile`) | `scalar_ref` | mibz2/synthesis (Apache-2.0/MIT) | 0.747 (11.30) | 0.858 (12.99) | 2.094× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `p1_thist_ref` (`pass1_thin_symbol_hist`) | `scalar_ref` | mibz2/synthesis (Apache-2.0/MIT) | 0.739 (11.19) | 0.739 (11.19) | 2.072× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pdep_bmi2` (`avx2_pdep_pext_scatter_extract`) | `bmi2_pdep` | Intel BMI2 ISA (clean-room idiom) | 0.443 (0.10) | 0.453 (0.11) | 0.756× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pdep_ref` (`avx2_pdep_pext_scatter_extract`) | `scalar_ref` | Intel BMI2 ISA (clean-room idiom) | 40.455 (9.58) | 40.509 (9.59) | 69.143× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pext_bmi2` (`avx2_pdep_pext_scatter_extract`) | `bmi2_pext` | Intel BMI2 ISA (clean-room idiom) | 0.444 (0.10) | 0.454 (0.11) | 0.759× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pext_ref` (`avx2_pdep_pext_scatter_extract`) | `scalar_ref` | Intel BMI2 ISA (clean-room idiom) | 40.918 (9.69) | 40.942 (9.69) | 69.926× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `psum_avx2` (`fastpfor_simd_prefix_sum_u32`) | `avx2_lane_doubling` | FastPFor (Apache-2.0) | 0.296 (4.49) | 0.301 (4.55) | 0.830× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `psum_ref` (`fastpfor_simd_prefix_sum_u32`) | `scalar_ref` | FastPFor (Apache-2.0) | 0.357 (5.40) | 0.358 (5.42) | 1.000× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `rank512` (`succinct_rank512_popcnt`) | `portable_popcnt_512` | paper (Vigna 2008) (clean-room from paper) | 5.068 (4.84) | 5.060 (4.83) | 1.037× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `segscan_ref` (`dp_segmented_scan_add`) | `scalar_ref` | Blelloch 1990 (public literature) | 0.644 (9.74) | 0.648 (9.81) | 1.805× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `sel64_bmi2` (`succinct_select64_pdep_tzcnt`) | `bmi2_pdep_tzcnt` | paper (Pandey et al. 2017) (clean-room from paper) | 1.906 (0.45) | 1.716 (0.41) | 3.247× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `sel64_ref` (`succinct_select64_pdep_tzcnt`) | `scalar_ref` | paper (Pandey et al. 2017) (clean-room from paper) | 0.745 (0.18) | 0.806 (0.19) | 1.272× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `svb_ref` (`streamvbyte_unpack_vpshufb`) | `scalar_ref` | streamvbyte (Apache-2.0) | 4.381 (66.34) | 4.383 (66.36) | 12.290× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `svb_ssse3` (`streamvbyte_unpack_vpshufb`) | `ssse3_pshufb_lut` | streamvbyte (Apache-2.0) | 0.240 (3.64) | 0.251 (3.80) | 0.675× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `wavelet_step` (`succinct_wavelet_matrix_step`) | `portable_popcnt_512` | paper (Claude & Navarro 2012) (clean-room from paper) | 5.425 (5.18) | 5.453 (5.20) | 1.109× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
<!-- stages:end induction-catalogue-table -->

## Open questions

1. **Confirming `V6b` and `BM8` in full context on the i9—and unlocking 10T wall via `10t_par_fused`.** `V6b` rescues `V6`'s `memset` regression (`bench-v6-in-context-i9`), and `BM8` layers AVX2 32-byte inline joins and inline non-overlapping `put_slow` on top of `V6` to eliminate 1.15M indirect `memmove` jumps (−21.5% Callgrind branch mispredicts). In the `#3759` planner, `V6b` + hoisted construction asserts rank #5 (`+0.2 to +0.4 GB/s` on `10t_par_fused`), but only reach 10T wall once parallel scanning removes `10t_stream`'s single-scanner bottleneck.
2. **Hoisting construction asserts while keeping B5/Anneal safety.** Even after replacing `fill(0)` with direct stores in `V6b`, construction asserts account for +2.3 ms on the VM (`V6b` vs `V6c`). Proving stronger invariants at arena entry could remove per-node asserts without weakening memory safety.
3. **Proving the `WordIET` refinement bridge (`proof/Bridge.lean`).** Anneal now verifies memory safety and `step_out_of_range()` unreachability for all 18/18 callable bodies of `eliminate_narrow_raw`, while `research/lean-bwt/` proves mathematical correctness of `WordIET.step`. Discharging the 3 `sorry`s in `proof/Bridge.lean` (`eliminate_narrow_iter_refines_wordIET_step`)—and adding a spiral-contraction lemma equating `power` to `WordIET.step^[q]`—would close the bridge between the two proofs end to end.

---

Previous: [3. Pass 1](pass-1.md) · Next: [5. Wiring](wiring.md) · Back to [Decoder stages](index.md)
