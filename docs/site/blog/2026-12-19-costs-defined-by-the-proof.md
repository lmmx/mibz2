---
title: "Costs defined by the proof: separating algorithm from machine"
image: assets/social/blog-2026-12-19-costs-defined-by-the-proof.png
description: "Defining exact cost counts inside our Lean proof lets hardware stage timings split what the algorithm demands from what the machine adds."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Costs defined by the proof: separating algorithm from machine

Defining exact cost counts inside our Lean proof lets hardware stage timings split what the algorithm demands from what the machine adds.
{: .post-dek }

19 December 2026 · 11 min read · [Research in progress](#6-results)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

mibz2 is a bzip2 decoder written in Rust, built to push ordinary `.bz2` decompression towards 10 GB/s on desktop hardware. On a ten-core Intel Core i9-10900K, release 0.5.33 decodes an 839 MB Wikidata JSON benchmark at about 5.8 GB/s. Decoding each block begins by unpacking Huffman symbols, then undoing move-to-front and run-length coding to recover the last column of the [Burrows–Wheeler transform](2026-12-08-taking-a-bwt-apart.md) (BWT). The decoder then inverts that transform, expands bzip2's initial run-length code, and checks each block's CRC-32. In [Open](2026-11-19-open-returns.md), mibz2's fastest inversion kernel, the decoder avoids walking every row of the BWT table. Instead, it eliminates intervals from the right end down to roughly a tenth of the rows. It then walks a compact tour over those kept rows and spells out the original bytes.

Two lines of work have now converged on that kernel. On one side, mibz2 has two machine-checked proofs in the [Lean](https://lean-lang.org/){ .il-ref } proof assistant: a mathematical proof that the inversion algorithm recovers every block, and a program proof that eleven unsafe Rust helper functions stay in bounds. On the other side, mibz2 has a [performance interface](2026-12-17-performance-described-by-a-program.md) built from recorded memory traces, compiled-loop analysis and physical i9-10900K stage counters. Yet neither side alone tells us where the next factor of two sits. Neither separates what the algorithm requires from what the compiled code and processor add.

The method set out here connects the two directly. We define the algorithm's own cost quantities inside the same Lean model that proves correctness, and prove the exact identities linking them. We then count those quantities on real blocks, checked against the Lean definitions, and join them with per-stage timings from the performance interface. What the abstract costs explain belongs to the algorithm; the residual belongs to the machine.

Sections [1](#1-two-proofs-two-questions) and [2](#2-what-neither-proof-says-where-the-time-goes) set out what the two proofs establish and what hardware timings leave unresolved. [Section 3](#3-costs-defined-by-the-mathematics) defines the proof-anchored cost quantities, their conservation laws and the join with hardware timings. [Section 4](#4-predictions-stated-before-the-measurements) states testable predictions across code rewrites, algorithmic batching and individual stages before the measurements are read. [Section 5](#5-why-separating-algorithm-from-machine-matters) explains how this split directs work towards 10 GB/s, and [section 6](#6-results) marks where the measured cost map will be filled in.

## 1. Two proofs, two questions

mibz2's formal verification rests on two separate proofs that answer two distinct questions, covered in full in [Proving what unsafe Rust takes on trust](2026-12-19-proving-what-unsafe-rust-takes-on-trust.md).

The mathematical proof establishes that Open's inversion algorithm is right. It is written in Lean 4 over [Mathlib](https://github.com/leanprover-community/mathlib4), spans 2,826 lines across five modules, contains zero placeholders, and rests solely on Lean's three standard axioms. First, it proves that the Last-to-First (LF) mapping between rows of the BWT table is an **[interval exchange](2026-11-08-inverse-bwt-navigation.md)** over the maximal runs of equal bytes in the BWT column. An interval exchange cuts a row sequence into contiguous intervals and reorders those intervals as rigid translations, keeping every row's relative order inside its interval. Because LF shifts every row in an equal-byte run by the same offset, grouping the column into runs turns LF into a weighted interval exchange.

Second, each right-end [elimination step](2026-11-10-rauzy-veech-reconstruction.md)—written in the same four cases as mibz2's loop—preserves the **first-return map** on the surviving rows. Restricting a permutation to a kept subset of rows defines that map. Starting from any kept row, we follow the original permutation until the path first re-enters the subset, collecting the bytes passed along that excursion as the row's return word. Across all four cases, eliminating trailing intervals shrinks the active prefix while keeping every surviving row's next return and return word exact.

Third, eliminating down to the retained rows and then [touring the surviving prefix and spelling its words](2026-11-16-stop-and-walk.md) recovers the original block. That theorem holds for every non-empty input, periodic blocks included. It also covers malformed inputs: on any column and starting row, corrupt ones included, elimination followed by the tour agrees byte for byte with bzip2's reference walk.

<aside class="il-gloss" markdown>**First-return maps and return words.** Herein lies the invariant that makes partial elimination exact. Because each kept row records the exact bytes passed before its orbit returns to the kept prefix, elimination may stop at any prefix size without losing information. Walking the forward first-return map across those kept rows and concatenating their [return words](2026-11-12-rauzy-technical-companion.md) therefore replays the full block in forward order.</aside>

The program proof answers a separate question: whether the unsafe Rust helpers are memory-safe. It uses [Anneal](https://github.com/google/anneal), a verifier for unsafe Rust that captures the compiler's mid-level intermediate representation (MIR) and checks Lean specifications and proofs against it. In 5,600 lines of handwritten Lean, with zero placeholders and an untainted sandboxed receipt, Anneal verified eleven extracted helper functions behind the rewritten elimination step. Those functions comprise the nine node-table accessors and setters, inline word joining on the byte tape, and loop-exit flushing. Lean checked that every pointer offset and dereference stays inside its live allocation and alignment. It also proved that none of the eleven functions can panic or trigger undefined behaviour, that internal calls meet their preconditions, and that every mutating helper preserves the arena and tape invariants.

The two proofs therefore sit at opposite ends of the same kernel. The mathematical proof works on intervals and orbits without touching Rust. The program proof checks extracted Rust helpers without stating what algorithm they compute, and leaves the outer elimination loop, the cold tape path and pointer aliasing outside the proof. The bridge between them—a refinement proof showing that mibz2's linked lists and tape perform the exact abstract steps of the mathematical model—is still to come.

## 2. What neither proof says: where the time goes

Neither proof says how long any stage takes. Correctness settles the output bytes, and memory safety settles the pointers, yet neither explains why decoding runs at 5.8 GB/s rather than 10 GB/s.

Measuring where time goes is the role of mibz2's performance interface. It was proposed in [A program's performance, described by a smaller program](2026-12-17-performance-described-by-a-program.md) and applied in [What a performance interface has done for idea generation](2026-12-18-performance-interface-and-ideation.md) and [From cache traces to compiled loops](2026-12-19-from-cache-traces-to-compiled-loops.md). Modelled on [CFAR](https://www.usenix.org/conference/osdi24/presentation/iyer), it pairs recorded memory-access traces with independent projectors for working-set footprint, cache misses and memory-level latency. A disassembly-based core projector sits beside them to expose register spills, in-loop calls and store-forwarding hazards. Physical Intel Core i9-10900K stage counters and a standing kernel benchmark then confirm loop timings on real silicon in minutes.

Even so, timings and hardware counters leave a basic ambiguity unresolved. They measure time per stage and per block on real hardware, and pinpoint microarchitectural hazards inside compiled loops. On their own, however, they cannot say whether a stage's time is forced by the algorithm or added by how the compiled code runs on the machine.

The elimination-loop rewrite labelled V6 in [From cache traces to compiled loops](2026-12-19-from-cache-traces-to-compiled-loops.md) illustrates this sharply. We replayed all 233 Open Wikidata blocks, totalling 2,668,970 elimination steps. Stripping bounds checks from the verbatim loop (variant B) cut instructions by 35.6%, from 136.1 to 87.7 per step. Wall time stayed flat on the first virtual machine. On the i9-10900K it fell by only 9–11%, because Backend Bound rose from 15.8% to 26.6%. V6 then removed the real core hazards: it outlined the cold copy path to stop register spills, read 16-bit link halves to end a partial forwarding stall, and kept loop state in registers. On the physical i9-10900K kernel benchmark, V6 ran 27.0% faster in the default build and 28.9% faster in the 32-byte-aligned build.

When V6 entered the full single-thread decoder on the i9-10900K, however, whole-decode wall time hardly changed. Paired medians were 0.993× in the default build and 0.996× in the aligned build, while total CPU cycles fell only 0.26% and 0.52%. Neither interval excluded no change. Separate timing on the virtual machine showed where the saving went. Inside a full decode, the loop itself stayed 22% faster, falling from 34.1 to 26.6 ms to save 7.5 ms. Yet extra setup in arena construction, added to enforce the unsafe loop's invariants, grew construction time by 62%. That added 6.4 ms, rising from 10.3 to 16.7 ms. Most of the overhead came from an unfolded slice fill that compiled into 1.8 million library `memset` calls per decode, up from 466. Setup consumed about 85% of the loop's saving.

Across A, B and V6, hardware measurements swung from flat to 29% faster in isolation and back to flat in full context. None of those swings altered the algorithm by a single step. Every shift was a machine effect layered over the exact same mathematical work.

## 3. Costs defined by the mathematics

Separating algorithmic cost from machine execution requires cost quantities defined by the mathematics itself, not by ad-hoc counters. Our Lean correctness model already specifies the exact discrete state of Open's inversion and every transition it executes. Following cost-aware logical frameworks such as [calf](2026-12-17-performance-described-by-a-program.md)—where one formal program produces both its result and its cost without bookkeeping changing the answer—we define exact cost functions directly inside that Lean model.

Five quantities cover elimination, the tour and spelling:

- **Elimination steps ($N_{\text{steps}}$):** the total number of right-end elimination transitions taken before reaching the retained prefix.
- **Four-case step counts ($N_{\text{self}}, N_{\text{bot}}, N_{\text{top}}, N_{\text{eq}}$):** the count of each branch when comparing the trailing domain interval $x$ (width $w_x$) with the trailing image interval $y$ (width $w_y$). The four disjoint cases are self-closing ($x = y$), bottom wins ($w_x < w_y$), top wins ($w_y < w_x$), and equal width ($w_x = w_y$ with $x \neq y$).
- **Rows removed per step ($\Delta m_t = \min(w_x^{(t)}, w_y^{(t)})$):** the exact width reduction already proved at every step by Lean's termination theorem.
- **Tour length ($L_{\text{tour}}$):** the number of forward first-return steps the tour makes across the retained prefix to recover the block.
- **Total spelled length ($L_{\text{spell}}$):** the total number of output bytes emitted as the tour concatenates each visited row's return word.

Because these quantities live inside the Lean proof, the identities relating them are proved theorems rather than empirical fits. On any valid block of length $n$ with $r$ initial BWT runs, eliminated down to a retained prefix of $m$ rows and $r'$ intervals, four exact conservation laws hold:

| Conservation law | Exact identity in Lean | What it fixes |
|---|---|---|
| Step partition | $N_{\text{steps}} = N_{\text{self}} + N_{\text{bot}} + N_{\text{top}} + N_{\text{eq}}$ | Total elimination iterations across all four branches |
| Row conservation | $\sum_{t=1}^{N_{\text{steps}}} \min(w_x^{(t)}, w_y^{(t)}) = n - m$ | Total rows removed from block length $n$ to prefix width $m$ |
| Interval conservation | $r - r' = N_{\text{self}} + N_{\text{eq}}$ | Self-closing and equal steps drop one interval each; strict steps keep the count unchanged |
| Output conservation | $L_{\text{spell}} = n$, covered in $L_{\text{tour}}$ steps | Total spelled bytes equal block length, split across $L_{\text{tour}}$ return words |

Interval conservation exposes a useful structural constraint straight away. Once a block's initial run count $r$ and stopping interval count $r'$ are fixed, the sum $N_{\text{self}} + N_{\text{eq}}$ is fixed by the endpoints alone. Only the strict steps $N_{\text{bot}} + N_{\text{top}}$ depend on the arithmetic of run widths during elimination.

The method connects those formal definitions to real hardware in two further steps. First, we count all five quantities across real Wikidata blocks and check them directly against the Lean definitions. Every proved identity must hold with zero discrepancy on every block. Second, we join that table of proof-defined counts, block by block and stage by stage, with the performance interface's i9-10900K timings and hardware counters.

<figure class="bf-fig">
<p class="bf-title">Joining proof-defined costs with hardware stage timings separates algorithm from machine</p>
<svg viewBox="0 0 720 296" role="img" aria-label="Pipeline diagram showing a bzip2 block feeding two parallel tracks: top track runs the Lean mathematical model to produce exact proof-defined counts and conservation laws; bottom track runs compiled Rust and the performance interface to produce per-stage i9 timings; both join on the right into the cost map splitting algorithmic cost from machine residual."><rect x="12" y="96" width="128" height="104" rx="8" class="bf-card"/><text x="76" y="126" text-anchor="middle" class="bf-ts">Real bzip2 block</text><text x="76" y="148" text-anchor="middle" class="bf-tm">BWT column L</text><text x="76" y="166" text-anchor="middle" class="bf-tm">n bytes, r runs</text><text x="76" y="184" text-anchor="middle" class="bf-tm">retained prefix m</text><line x1="140" y1="126" x2="176" y2="74" class="bf-arrow"/><line x1="140" y1="170" x2="176" y2="222" class="bf-arrow"/><rect x="180" y="16" width="302" height="114" rx="8" class="bf-card-hi"/><text x="196" y="40" class="bf-ts">Lean mathematical model (proved exact)</text><text x="196" y="62" class="bf-t">ofColumn → 4-case step → tourReadout</text><text x="196" y="84" class="bf-tm">Exact counts: steps, 4 cases, Δm, tour, bytes</text><text x="196" y="104" class="bf-tm">Proved laws: ΣΔm = n − m, r − r' = self + eq</text><text x="196" y="120" class="bf-t-green">Checked on every block against Lean</text><rect x="180" y="166" width="302" height="114" rx="8" class="bf-card"/><text x="196" y="190" class="bf-ts">Compiled Rust + performance interface</text><text x="196" y="212" class="bf-t">Setup → elimination → tour → spelling</text><text x="196" y="234" class="bf-tm">Measured on i9-10900K (wall time, cycles)</text><text x="196" y="254" class="bf-tm">Memory traces, core spills &amp; Top-Down slots</text><text x="196" y="270" class="bf-tm">Variants: A, B, V6 (or algorithmic batching)</text><line x1="482" y1="74" x2="518" y2="122" class="bf-arrow"/><line x1="482" y1="222" x2="518" y2="174" class="bf-arrow"/><rect x="522" y="54" width="186" height="188" rx="8" class="bf-card-hi"/><text x="615" y="80" text-anchor="middle" class="bf-ts">The cost map</text><text x="615" y="98" text-anchor="middle" class="bf-tm">Joined per block &amp; stage</text><rect x="536" y="112" width="158" height="54" rx="6" class="bf-pill-hi"/><text x="615" y="133" text-anchor="middle" class="bf-t-green">Explained by counts</text><text x="615" y="152" text-anchor="middle" class="bf-tm">Algorithmic work &amp; price</text><rect x="536" y="176" width="158" height="54" rx="6" class="bf-pill-ready"/><text x="615" y="197" text-anchor="middle" class="bf-pill-ready-t">Residual at fixed counts</text><text x="615" y="216" text-anchor="middle" class="bf-tm">Machine, compiler &amp; setup</text></svg>
<figcaption>Conceptual architecture of the cost map. Every block supplies both its exact Lean cost vector and its measured per-stage timings on the Intel Core i9-10900K, splitting variation explained by the algorithm from variation introduced by the machine.</figcaption>
</figure>

The rule for reading the join is simple. **What the abstract costs explain is algorithmic; the residual is the machine.** When a stage's measured time tracks its proof-defined counts across blocks, the fitted slope measures the hardware price of one abstract unit of work. By contrast, when time changes while every abstract count stays identical—under different compiler layouts, [branch alignment](2026-12-17-performance-described-by-a-program.md), register allocation, setup code or unsafe rewrites—that difference belongs wholly to the machine residual.

<aside class="il-gloss" markdown>**The branch-alignment floor.** Herein sits the resolution limit of any hardware comparison. Earlier measurements showed that shifting conditional jumps across 32-byte boundaries moves unchanged baseline code by up to 8.5%, so any machine residual below that threshold must hold across both default and 32-byte-aligned builds before it is attributed to a microarchitectural cause.</aside>

## 4. Predictions stated before the measurements

A cost model earns trust by making falsifiable claims before the measurements arrive. The Lean definitions and earlier hardware measurements yield four testable predictions.

### Fixed-algorithm lineage: A, B and V6

The verbatim loop (A), the unchecked-indexing loop (B) and the register-hoisted rewrite (V6) execute the exact same sequence of abstract elimination transitions on every block. Across all 233 Open Wikidata blocks, every proof-defined count must agree identically across A, B and V6. Any non-zero discrepancy in steps, branch mix, removed rows, tour length or spelled bytes would falsify functional equivalence immediately. Every timing difference among them must therefore sit wholly in the machine residual. That covers B's 9–11% i9 shift and higher Backend Bound, V6's 27–29% loop gain, and V6's 6.4 ms setup penalty. Specifically, V6 must lower the machine residual per abstract elimination step while raising the setup residual per initial node.

### Algorithmic variants: Zorich-style batching

Unlike A, B and V6, an algorithmic variant such as [Zorich-style batching](2026-11-12-rauzy-technical-companion.md) changes the abstract cost vector directly. Whenever the same trailing interval wins several consecutive strict steps, batching collapses $q = \lfloor (w_y - 1) / w_x \rfloor$ repeated subtractions into one quotient-and-remainder step with repeated word doubling. In the Lean model, batching must strictly cut $N_{\text{steps}}$ by collapsing runs of consecutive $N_{\text{bot}}$ or $N_{\text{top}}$ steps. At the same time, it leaves removed rows $n - m$, interval drops $N_{\text{self}} + N_{\text{eq}}$, tour length $L_{\text{tour}}$ and spelled length $n$ unchanged.

Its timing effect should therefore be predictable from the cost map. The expected change equals the measured cost per strict step times the drop in $N_{\text{steps}}$, minus any rise in per-step machine overhead from division or multi-copy word assembly. That prediction also tests why an earlier naive attempt to batch same-type runs slowed the copied loop by 25–27% on the virtual machine. Either real Wikidata blocks contain too few long consecutive same-winner runs to cut $N_{\text{steps}}$ appreciably, or the extra per-step overhead outweighed the cycles saved per collapsed strict step.

<aside class="il-gloss" markdown>**Zorich acceleration** comes from ergodic theory, where Anton Zorich grouped consecutive Rauzy–Veech steps with the same winner into one step, turning repeated subtraction such as $17 - 3 - 3 - 3 - 3 - 3 = 2$ into Euclidean division $17 = 5 \cdot 3 + 2$. In our Lean formalisation, an accelerated spiral step equals $q$ elementary steps, so its correctness reduces to proving equivalence with iterated single steps.</aside>

### Per-stage expectations across real blocks

The existing hardware profiles justify four specific, stage-by-stage predictions across the 233 Open Wikidata blocks:

| Stage | Primary abstract driver | Expected machine residual |
|---|---|---|
| Arena setup | Initial run count $r$ (not $N_{\text{steps}}$) | Pure per-node jump between A and V6 from extra link zeroing |
| Elimination | Total steps $N_{\text{steps}}$ and four-case mix (not $n - m$) | Disproportionate drop on $N_{\text{eq}}$ between A/B and V6 as forwarding stalls vanish |
| Tour (pointer chase) | Tour length $L_{\text{tour}}$ | Positive residual per step where $4m$ exceeds the 256 KiB L2 cache |
| Spelling | Tour length $L_{\text{tour}}$ and spelled bytes $n$ | Residual variance where return words exceed the 16-byte inline copy path |

In elimination, equal-width steps make up 37.0% of all 2,668,970 steps on Wikidata. On the i9-10900K, induction loses 27.9% of its issue slots to Bad Speculation while spending only 10–12% backend-bound. Per-block elimination time should therefore scale linearly with $N_{\text{steps}}$ and its branch mix, not with removed rows $n - m$. Two blocks that remove the same number of rows in different numbers of steps will separate in proportion to $N_{\text{steps}}$. Because every equal-width step triggers the 16-bit/32-bit partial forwarding stall in A and B, the fitted cost on $N_{\text{eq}}$ should drop more sharply in V6 than the cost on strict steps.

In the tour, the edge table occupies 4.0 bytes per retained row and overflows the i9-10900K's 256 KiB L2 cache on 232 of the 233 Wikidata blocks. As a result, the pointer chase is 55.1% Backend Bound at IPC 1.21. Tour time should therefore track $L_{\text{tour}}$ linearly while $4m \le 256\text{ KiB}$, then show a positive machine residual once the table spills into L3.

In spelling, the compact program averages about 0.127 entries per output byte, and the stage loses 35.0% of its i9 issue slots to Bad Speculation. On a representative block, the fixed per-byte walk cost was about 100 µs of computation against 31 µs of read-for-ownership misses. Spelling time should therefore fit a two-term linear model in $L_{\text{tour}}$ (per-word dispatch and [branch misprediction](2026-12-19-from-cache-traces-to-compiled-loops.md)) and $L_{\text{spell}} = n$ (byte copying). Residuals should concentrate on blocks that hit long words past the 16-byte inline threshold.

Finally, construction cache misses are almost all first touches of fresh memory. Setup time before elimination should therefore track initial run count $r$ rather than elimination step count $N_{\text{steps}}$, and V6's added zeroing should appear as a clean increase in machine residual per initial node.

## 5. Why separating algorithm from machine matters

Release 0.5.33 runs at 5.8 GB/s against a destination of 10 GB/s, and its single-thread i9-10900K profile is flat. No single stage exceeds about a sixth of decode cycles. Run-length expansion leads at 16.9%, followed by induction at 15.0%, spelling at 13.3% and the pointer chase at 12.6%, with five smaller stages filling the rest. No single local patch can double throughput across a profile that even. Future agent sessions need to know *which kind* of headroom remains in each stage before spending engineering time or workstation queue slots.

Separating algorithmic cost from machine residual answers that question directly. Where a stage already runs near the silicon limit per abstract unit, local code edits cannot move it. The hot-loop screen found three such stages: move-to-front already retires 80.3% of issue slots, pass 1 sits on its 4.2-cycle issue bound, and fused settlement sits on its 14-cycle Port 5 bound. Only an algorithmic change that lowers the proof-defined counts can speed up stages on those limits. Conversely, where the machine residual per abstract unit is high—as in elimination's spills and forwarding stalls, or spelling's mispredicted bitmask loop—code-level work pays off without changing the algorithm.

The join also gives idea screening a cost model anchored in a proof. Recorded traces already dismissed roughly thirty proposals before anyone wrote decoder code, yet empirical traces describe only the blocks and machines observed. A cost model defined inside Lean starts from exact quantities whose conservation laws hold for every valid block. Every candidate idea must state up front which proved abstract count it lowers, or which machine residual per count it shrinks. Both algorithmic invention and microarchitectural tuning then answer to one shared map.

## 6. Results

The measurement joining the Lean-defined block counts with Intel Core i9-10900K per-stage timings is running. This section will be populated with the measured decomposition and the verdict on each prediction once the cost-map record reports.

---

**Sources:**

- Performance interfaces and cost-aware frameworks: [A program's performance, described by a smaller program](2026-12-17-performance-described-by-a-program.md) (CFAR, calf and decalf) and [What a performance interface has done for idea generation](2026-12-18-performance-interface-and-ideation.md) ([PR #3659](https://github.com/lmmx/mibz2/pull/3659)).
- Compiled-loop hazards, i9 stage counters, V6 and the setup finding: [From cache traces to compiled loops](2026-12-19-from-cache-traces-to-compiled-loops.md) ([PR #3724](https://github.com/lmmx/mibz2/pull/3724), [PR #3737](https://github.com/lmmx/mibz2/pull/3737), [PR #3747](https://github.com/lmmx/mibz2/pull/3747)).
- The two formal proofs: [Proving what unsafe Rust takes on trust](2026-12-19-proving-what-unsafe-rust-takes-on-trust.md) ([PR #3743](https://github.com/lmmx/mibz2/pull/3743), [PR #3750](https://github.com/lmmx/mibz2/pull/3750), [PR #3753](https://github.com/lmmx/mibz2/pull/3753)).
- The mathematical proof: [Lean BWT formalisation](https://github.com/lmmx/mibz2/tree/ad79d0f522eee9e6e667fe423f68b7e6cc674e46/research/lean-bwt) and [journal entry](https://github.com/lmmx/mibz2/blob/ad79d0f522eee9e6e667fe423f68b7e6cc674e46/docs/journal/2026-12-19-lean-bwt-core.md) ([PR #3751](https://github.com/lmmx/mibz2/pull/3751)).
- The program proof: [Anneal trial record](https://github.com/lmmx/mibz2/blob/0490293396f928e51a07c9cb91dcd783fa6728e1/docs/journal/2026-12-19-anneal-trial.md) and [verification receipt](https://github.com/lmmx/mibz2/blob/5507ed396403d8bf47146302e37820f32499bf94/research/explorations/elimination-chain-production/anneal/receipt.json) on `research/anneal-elimination-chain-v6`.
- Direction notes: [Proofs and performance interfaces](https://github.com/lmmx/mibz2/blob/de164b90c9ef0bcf689b444966916211c3779351/docs/journal/2026-12-19-proofs-and-performance-interfaces.md) and [Two proofs of the elimination step: status, size and direction](https://github.com/lmmx/mibz2/blob/de164b90c9ef0bcf689b444966916211c3779351/docs/journal/2026-12-19-two-proofs-status-and-direction.md).
- Zorich-style acceleration: [Reconstructing text from compact programs](2026-11-12-rauzy-technical-companion.md) and [Lean BWT core notes](https://github.com/lmmx/mibz2/blob/ad79d0f522eee9e6e667fe423f68b7e6cc674e46/docs/journal/2026-12-19-lean-bwt-core.md).
