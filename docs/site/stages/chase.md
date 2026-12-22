---
description: "Stage 6 of mibz2: the tour's chase across the compressed permutation, multi-lane memory-level parallelism, Lean tourLength theorem, i9 cost decomposition, and levers tried."
---

# 6. The tour's chase

Once [wiring](wiring.md) has materialised the compressed permutation $\Psi_m$ into the `4 B × m` links array, the decoder must traverse that permutation in cycle order to learn the exact sequence of return-word codes that spell the block. This stage—the tour's chase—is where memory-level parallelism lives inside Open. Just as mibz2's general-purpose fallback runs [32 couriers in parallel](../concepts/couriers.md) over the full T-vector, Open's chase plants anchor flags across the retained rows and runs eight interleaved pointer-chasing lanes in lockstep, recording each step's 16-bit word code into compact tour pages for [spelling](spelling.md).

<!-- stages:begin chase-summary -->
| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
|---|---|
| **Abstract count** | `m` — 26,567,581 total (mean 114,024/block, CV 0.288) |
| **Fitted unit price** | i9 2.69 (1T) / 3.09 (10T) ns/row ($R^2=0.973$) |
| **i9 cycle share (1T)** | **12.6%** (759.2 M cycles, 0.905 cyc/B, IPC 1.21) |
| **i9 cycle share (10T stream / direct)** | **14.2%** / **11.5%** |
| **i9 Top-Down L1 (1T default)** | Ret 40.1% · BadSpec 3.8% · FE 1.0% · BE 55.1% |
| **i9 planner headroom** | **78.6 ms** 1T (1.25→0.51 ns/row) / **48.6 ms** 10T CPU (1.39→0.93 ns/row; [#3759](https://github.com/lmmx/mibz2/pull/3759)) |
| **Atlas role** | **Consumer** |
| **Throughput (Wikidata x4)** | **8.29 GB/s** recycled-buffer path (`par_fused`, with the worker stack); **5.77 GB/s** fresh-buffer `decode_parallel` (0.5.33). The fresh-buffer path is bounded by page provisioning ([#3709](https://github.com/lmmx/mibz2/issues/3709), [#3628](https://github.com/lmmx/mibz2/issues/3628)) and is not changed by `par_fused`. |
<!-- stages:end chase-summary -->

## What the stage does

In a single-lane walk, every step waits for a dependent load from L2 or L3 cache before it can compute the next row's address. To hide that latency, `phase1_setup` (on 1T and 10T streaming) or `Program::record` → `chase_pages` (on 10T direct) chooses pseudo-random anchor rows in $[0, m)$ (always including the block's starting row `startRow`), marks each anchor in the links array, and launches eight independent lanes inside `Arena::run_out_u16_v2_fast`.

Each lane advances in 32-step quanta, loading `links[row]`, extracting the next row and the 16-bit word code, and writing the code into that lane's tour page. When a lane hits a flagged anchor, its segment ends and it picks up the next unwalked anchor until all segments close. On the ten-thread direct route (`decode_parallel`, shipped in v0.5.33), recording all chased tour pages first lets `interval_rle::edited_length` determine the block's exact post-RLE1 byte length before spelling writes directly into the contiguous destination buffer.

<aside class="il-gloss" markdown>**Why the chase grows faster than linearly in $m$.** Across the 233 Open Wikidata blocks, $m$ ranges from 65,112 to 231,600 retained rows, so the `4 B × m` links table grows from 255 KiB to 906 KiB. On Intel's Skylake and Comet Lake cores, each private L2 cache holds 256 KiB: small-$m$ blocks stay mostly L2-resident, whereas large-$m$ blocks spill into shared L3—creating a sharp negative linear-fit intercept (`−42.1%` on VM) and adding another `+15%` to the i9 per-row slope when ten threads contend for L3.</aside>

## The mathematics

Let $S$ be a well-formed `WordIET` representing $(\mathrm{LF}_L, L)$ on the retained prefix $[0, m)$ (`m = S.totalWidth`), and let $\Psi_m = S^{\mathrm{flip}}.\mathrm{eval}$ be the wired forward [first-return map](../blog/2026-12-19-costs-defined-by-the-proof.md). Starting from any retained row $p < m$, iterating $\Psi_m$ for $k$ hops collects the concatenated tour words (`tourWords`):

$$
\begin{aligned}
\mathrm{tourWords}(S, p, 0) &= \varepsilon, \\
\mathrm{tourWords}(S, p, k + 1) &= S.\mathrm{wordAt}(\Psi_m(p)) \mathbin{\Vert} \mathrm{tourWords}(S, \Psi_m(p), k).
\end{aligned}
$$

Because the original BWT starting row $\mathrm{origPtr}$ need not lie inside $[0, m)$, [`LeanBwt/Inversion.lean`](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean) ([Proving what unsafe Rust takes on trust](../blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust.md)) defines the intrinsic starting offset and starting row whenever $\mathrm{origPtr}$'s forward orbit meets $[0, m)$:

$$
\begin{aligned}
r_0 &= \mathrm{startOffset}(\pi, m, \mathrm{origPtr}) := \min\{\, r \ge 0 : \Psi^r(\mathrm{origPtr}) < m \,\}, \\
p_0 &= \mathrm{startRow}(\pi, m, \mathrm{origPtr}) := \Psi^{r_0}(\mathrm{origPtr}).
\end{aligned}
$$

Then `startRow_spec` proves $p_0 < m$, $r_0 < |S.\mathrm{wordAt}(p_0)|$, and $\pi^{r_0}(p_0) = \mathrm{origPtr}$.

How many hops must the chase take to emit all $n$ bytes of the block? `LeanBwt/Cost.lean` defines `tourLength` as the minimum number of $\Psi_m$ steps whose accumulated words reach the remaining byte count $n - r_0$, and proves `tourLength_eq_totalWidth_of_singleCycle`: whenever the BWT permutation $\pi$ is a single $n$-cycle (which holds for every primitive block, and for 233/233 Open Wikidata blocks), the tour visits every retained row exactly once:

$$
L_{\text{tour}} = \mathrm{readoutTourLength}(S, p_0, r_0, n) = m.
$$

Multi-lane chasing partitions this single cycle of length $m$ at $A$ anchor vertices $a_0, a_1, \dots, a_{A-1}$ into $A$ disjoint directed paths whose lengths sum identically to $m$. Because every lane follows the exact same deterministic edges $\Psi_m$, concatenating the recorded segments in anchor-visit order produces the exact same $m$-code sequence as a single sequential chase.

## Formal statements in Lean

`LeanBwt/Inversion.lean` defines the tour walk and intrinsic starting pair, while `LeanBwt/Cost.lean` proves that `tourLength` suffices for exact readout and equals `m` identically on every single-cycle block.

<!-- stages:begin chase-lean-table -->
| Declaration | Kind | Source | Role |
|---|---|---|---|
| [`LeanBwt.tourWords`](https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.tourWords) | `def` | [Inversion.lean:34](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L34) | Iterates `S.flip.eval` (`Ψ_m`) for `k` hops from starting row `p`. |
| [`LeanBwt.startRow`](https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.startRow) | `def` | [Inversion.lean:54](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L54) | Identifies the unique retained row `p ∈ [0, m)` whose return word contains `origPtr`. |
| [`LeanBwt.startOffset`](https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.startOffset) | `def` | [Inversion.lean:49](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L49) | Exact byte offset of `origPtr` inside `startRow`'s return word. |
| [`LeanBwt.tourLength`](https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.tourLength) | `def` | [Cost.lean:451](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L451) | Minimum number of `Ψ_m` tour hops required to spell all `n` bytes. |
| [`LeanBwt.tourLength_eq_totalWidth_of_singleCycle`](https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.tourLength_eq_totalWidth_of_singleCycle) | `theorem` | [Cost.lean:791](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L791) | Proves `readoutTourLength = m` on every primitive (single-cycle) BWT block. |
| [`LeanBwt.CarriedFacts.visits`](https://lmmx.github.io/mibz2/lean/LeanBwt/CarriedFacts.html#LeanBwt.CarriedFacts.visits) | `def` | [CarriedFacts.lean:236](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CarriedFacts.lean#L236) | Count half-map crossings and modeled four-way LRU misses in canonical visit order. |
| [`LeanBwt.AdditionalFacts.windows`](https://lmmx.github.io/mibz2/lean/LeanBwt/AdditionalFacts.html#LeanBwt.AdditionalFacts.windows) | `def` | [AdditionalFacts.lean:128](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/AdditionalFacts.lean#L128) | Count non-primary windows that can receive a first singleton seed during wiring. |
<!-- stages:end chase-lean-table -->

## Rust implementation

Both the single-thread/streaming route (`phase1_setup`) and the 10T direct deferred-tour route (`Program::record` → `chase_pages`) execute the same 8-lane chase kernel `run_out_u16_v2_fast` in `src/open/out_tail_tour.rs`.

<!-- stages:begin chase-rust-table -->
| Function | Source | Role |
|---|---|---|
| [`Arena::run_out_u16_v2_fast`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1376) | [src/open/out_tail_tour.rs:1376](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1376) | 8-lane interleaved pointer-chase kernel writing 32-step quanta of 16-bit word codes to tour pages. |
| [`Arena::phase1_setup`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L825) | [src/open/out_tail_tour.rs:825](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L825) | Selects anchor rows, flags them in `links`, and drives the multi-lane chase on 1T and 10T streaming. |
| [`Arena::chase_pages`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L863) | [src/open/out_tail_tour.rs:863](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L863) | Executes the decoupled chase into page buffers for `Program::record` on the 10T direct deferred-tour route. |
| [`Program::record`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour/program.rs#L92) | [src/open/out_tail_tour/program.rs:92](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour/program.rs#L92) | Captures chased tour pages so `10t_direct` can learn exact post-RLE1 block length before spelling. |
| [`count::cache`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/count.rs#L162) | [research/composition-probes/carried-facts/count.rs:162](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/count.rs#L162) | Research model. Replay canonical visit addresses without interleaving or prefetch. |
<!-- stages:end chase-rust-table -->

## Cost decomposition

The chase is the cleanest **backend-bound** stage in the entire decoder: 55.1% Backend Bound at 1T, 56.2% at 10T streaming, and 60.2% at 10T direct, with barely 4% Bad Speculation and an IPC around 1.1–1.3. On physical i9 hardware (`distillate-i9` `m3`), `m` alone explains **$97.3\%$** of block-to-block settled-walk time at 1T (`2.69 ns/row`) and **$97.5\%$** at 10T (`3.09 ns/row`), directly measuring the `+15%` L3-contention penalty when ten workers chase concurrently.

<!-- stages:begin chase-cost-table -->
### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
|---|---:|---:|---:|---:|---|
| 1T `decode` (default) | 759.2 M (12.6%) | 1.09 | 1.21 | 1.94 | 40.1 / 3.8 / 1.0 / 55.1% |
| 1T `decode` (`jcc32`) | 704.6 M (11.9%) | 1.11 | 1.33 | 1.90 | 40.4 / 0.5 / 1.0 / 58.1% |
| 10T stream (default) | 724.0 M (14.2%) | 1.09 | 1.27 | 1.99 | 38.6 / 4.0 / 1.2 / 56.2% |
| 10T direct (default) | 831.6 M (11.5%) | 1.11 | 1.12 | 2.01 | 34.6 / 3.5 / 1.6 / 60.2% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | $R^2$ | RMSE / Int | Fitted slopes |
|---|---|---:|---|---|
| chase_or_walk (VM 1T direct) (184.7 µs) | `m (tour_len)` | **0.9627** | 14.8 µs (8.0%) · -42.1% | `m` 2.30 ns |
| settled_walk (i9 1T min, #m3) (358.1 µs) | `m (tour_len)` | **0.9732** | 14.6 µs (4.1%) · +14.5% | `m` 2.69 ns |
| settled_walk (i9 1T jcc32 min) (357.0 µs) | `m (tour_len)` | **0.9744** | 14.1 µs (4.0%) · +15.2% | `m` 2.65 ns |
| settled_walk (i9 10T min, #m3) (404.2 µs) | `m (tour_len)` | **0.9746** | 16.4 µs (4.0%) · +12.8% | `m` 3.09 ns |
<!-- stages:end chase-cost-table -->

### Inside the stage

<!-- stages:begin chase-substage-table -->
From the cost map (`analysis-summary.json`), physical i9 `distillate-i9` `m3` per-block settled-walk timings, and `#3718` stage counters.

| Sub-stage / component | Count or share | Measured cost / mechanism |
|---|---|---|
| Working-set scaling (`4 B × m` links table vs 256 KiB L2) | m = 65,112–231,600 rows → 255–906 KiB links table (mean 445 KiB) | Superlinear in `m`: VM intercept −42.1% (`2.30 ns/row`), resid corr `chase_miss32 = −0.632` |
| Physical i9 1T vs 10T L3 contention (`distillate-i9` `m3`, `settled_walk`) | 26,567,581 tour hops across 233 Open blocks (`max |tour_len - m| = 0`) | `m` slope rises +15% from 1T (`2.69 ns/row`, R²=0.9732) to 10T (`3.09 ns/row`, R²=0.9746) |
| Branch-alignment sensitivity (`1t` default vs `jcc32` in `#3718`) | 759.2 M cyc (IPC 1.21, 55.1% BE) default vs 704.6 M cyc (IPC 1.33, 58.1% BE) `jcc32` | −7.2% cycles in `jcc32` on 1T (`chase_or_walk` is the one stage that shifts under 32B alignment) |
<!-- stages:end chase-substage-table -->

## Permutation atlas role

**Atlas role: Consumer.** The tour's chase is the direct consumer of the permutation atlas. Its entire runtime is $m$ hops times the cache-level price of a random hop at working-set size `4 B × m`. Shrinking $m$ (fewer retained rows) or moving hops from random L3 latency toward sequential L1/L2 latency (by relabelling retained rows) attacks both factors of that product directly—and also shrinks downstream [spelling](spelling.md) and [wiring](wiring.md) simultaneously.

## Levers tried

The 8-lane spill-free decoupled chase (`run_out_u16_v2_fast`) and v0.5.33's deferred interval tour (`Program::record`) are kept. Pushing wider than 8 lanes (`wide-lane-chase` at 12 or 16 lanes) spilled lane state onto the stack; replacing the pointer chase with index-order splice contraction (`splice-contraction-step`) proved slower per row on the i9; and offline atlas consumers (`F1a`, `F4a`, `top-3gram-flat`) showed that cutting chase time in half or better is straightforward *if* the constructor can be made cheap enough—none of their constructors came within 2× of break-even.

<!-- stages:begin chase-levers-table -->
| Lever | Status | Change | Measured outcome | Record |
|---|---|---|---|---|
| Decoupled 8-lane chase into u16 code pages (`run_out_u16_v2_fast`) | **Kept** | Overlaps 8 independent cache-missing pointer loads in 32-step quanta with zero register spills. | 55–60% backend-bound on i9 (3.8–4.0% BadSpec); MLP hides most L3 latency. | [Four lanes forward](../blog/2026-11-28-four-lanes-forward.md) |
| Deferred interval tour (`Program::record`, v0.5.33) | **Kept** | Records chased tour pages first so `interval_rle::edited_length` learns exact block output size before spelling straight into the contiguous destination. | −9.0% `decode_parallel` API time at 10T on i9 (160.4→145.6 ms, 5.76 GB/s). | [v0.5.33 release](https://github.com/lmmx/mibz2/releases/tag/v0.5.33) |
| 12-lane & 16-lane scalar chase and AVX2 `vpgatherdd` (`wide-lane-chase`) | **Killed** | Raised decoupled chase lanes from 8 to 12/16 (scalar and gather) to extract more MLP. | Scalar spilled 24 (12L) and 42 (16L) `rsp` ops vs 0 at 8L; failed frozen spill/speed rule. | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Boxed 8-lane forward walk on 4 KiB slabs (`boxed-wide-lanes-i9`) | **Killed** | Ran 8 forward lanes on boxed slabs without the flat arena on i9. | Stopped on i9: failed adoption gate across 18 Williams rounds. | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Index-order splice contraction (`splice-contraction-step`) | **Killed** | Replaced random pointer chase with sequential index-order doubly linked splice contraction. | 7.20 ns/row (6.06 with free predecessors) vs 5.10 ns/row for chase-4 on i9 (`m = 116,600`). | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Offline atlas consumers (F1a / F4a / top-3gram-flat) | **Killed** | Aggressive permutation compression cutting held-out walk time from 80 ms to 26–40 ms (21 ms on top-3gram-flat). | Constructors cost 2.2–2.6× (online) or 27–37× (offline) the entire control. | [Stage docs & atlas journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-stage-docs-and-paper-priced-atlas.md) |
| Change physical order or anchor placement | **Stopped** | V1–V5 test successor mailboxes, epoch colouring, local contractions, paired page literals and seeding windows from singleton writes. | Colouring adds 6,148 model misses. Only three disjoint unit translations qualify. Even at a cold L3 price the 17,561 singleton seeds save under 0.04 ms before probes. | [Handoff screen](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs) |
<!-- stages:end chase-levers-table -->

## External primitive catalogue

<!-- stages:begin chase-catalogue-table -->
Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `c7772c120512`). Full catalogue: [`primitive-catalogue.json`](https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json).

| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |
|---|---|---|---:|---:|---:|---|
| `chase_k4` (`avx2_gather_step_k4`) | `scalar_k4` | Ainsworth & Jones 2017 (public literature) | 0.450 (1.72) | 0.451 (1.72) | 0.368× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `chase_k8_gather` (`avx2_gather_step_k8_vpgather`) | `avx2_vpgatherdd_k8` | Intel AVX2 ISA (clean-room idiom) | 0.951 (3.63) | 0.952 (3.63) | 0.778× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
<!-- stages:end chase-catalogue-table -->

## Open questions

1. **Lowering $m$ cheaply on paper first (Rank 3 in [#3759](https://github.com/lmmx/mibz2/pull/3759)).** In the `#3759` cost planner, `m` (`tour_len`) drives `wiring + chase_or_walk + spell_settle` = **427.5 ms (40.4% of 10T CPU)**—with chase itself carrying `78.6 ms` 1T / `48.6 ms` 10T CPU headroom (`0.51 ns/row` 1T port-6 floor; `0.93 ns/row` 10T L3-latency floor over 6 effective LFB lanes). Any cheap 25–40% reduction in `m` whose added construction CPU stays $\le 0.35$–$0.50\times$ the `m`-side savings adds **+1.0 to +1.8 GB/s** on `10t_par_fused`, ruling out naive `LIMIT < 16` or strip-exploding fanout-1.
2. **Row relabelling to reduce L2/L3 misses.** Relabelling the $m$ retained rows so that $\Psi_m(k)$ lands closer to $k$ in memory would convert random L3 hops into sequential or L2-local hops. Pricing the relabelling pass against the `+15%` 10T L3 penalty and superlinear working-set curve will decide whether to build it.
3. **Why `jcc32` cuts 1T chase cycles by 7.2%.** In `#3718`, `chase_or_walk` was the only stage where 32-byte branch alignment moved cycles appreciably at 1T (759.2 M → 704.6 M cycles, IPC 1.21 → 1.33). Pinpointing which loop branch in `run_out_u16_v2_fast` straddles a 32-byte boundary may recover that saving cleanly without a global compiler flag.

---

Previous: [5. Wiring](wiring.md) · Next: [7. Spelling](spelling.md) · Back to [Decoder stages](index.md)
