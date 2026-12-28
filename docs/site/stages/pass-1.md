---
description: "Stage 3 of mibz2: Pass 1 symbol counting, BWT column layout, thick-vs-thin run splitting, per-byte rank queues, Lean LF theorems, i9 cost decomposition, and levers tried."
---

# 3. Pass 1: column layout and queues

With the run records of the Burrows–Wheeler last column $L$ in hand, the decoder enters Open's inversion pipeline. A classical bzip2 decoder would now write out a full $4n$-byte navigation table assigning every single row $i \in [0, n)$ its Last-to-First successor $\mathrm{LF}(i)$. Open refuses to pay that cost on compressible text. Instead, Pass 1 makes a single linear sweep over the run records, splitting the column into two classes: short ("thin") runs of at most sixteen rows, whose retained rank coordinates are appended to per-byte queues inside the block's own output buffer, and long ("thick") runs wider than sixteen rows, which are recorded as compact strips for [induction and elimination](induction.md).

**Since 0.5.38, `decode_parallel` usually skips this stage.** With AVX2, at least eight physical cores and at least as many threads as cores, its [move-to-front stage](mtf-and-runs.md) queues the ranks and lists the strips itself, because it already knows each run's byte, width and position when it would have written the record. There is then no run record to write and no sweep to read it back. On an i9-10900K with ten threads, four Wikidata copies took 0.96 of the time against the same source without it ([#3940](https://github.com/lmmx/mibz2/pull/3940)). Since 0.5.39 the readers skip it too, with AVX2, whatever the number of threads or cores ([#4027](https://github.com/lmmx/mibz2/pull/4027)). Blocks the new front declines still run Pass 1 as described here, and the measurements on this page are of that separate stage.

<!-- stages:begin pass-1-summary -->
| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
|---|---|
| **Abstract count** | `mtf_runs` — 16,320,934 total (mean 70,047/block, CV 0.305) |
| **Fitted unit price** | 1.53 ns/run + 22.5 ns/strip ($R^2=0.714$) |
| **i9 cycle share (1T)** | **10.6%** (637.0 M cycles, 0.759 cyc/B, IPC 2.66) |
| **i9 cycle share (10T stream / direct)** | **11.9%** / **9.4%** |
| **i9 Top-Down L1 (1T default)** | Ret 64.4% · BadSpec 17.6% · FE 2.7% · BE 15.3% |
| **i9 planner headroom** | **54.5 ms** 1T (1.82→0.98 ns/mtf_run) / **52.7 ms** 10T CPU (1.87→1.07 ns/mtf_run; [#3759](https://github.com/lmmx/mibz2/pull/3759)) |
| **Atlas role** | **Edge (defines the permutation implicitly)** |
<!-- stages:end pass-1-summary -->

## What the stage does

Every byte value $c \in \{0, \dots, 255\}$ owns a contiguous bucket in the sorted first column $F$ of the BWT matrix, starting at the cumulative count of all bytes strictly smaller than $c$. As Pass 1 walks the run records of $L$ in order, it tracks two running positions: the global row coordinate in $L$ and the compressed rank $m$ counting only rows that belong to thin runs.

Whenever Pass 1 meets a thin run `(c, w)` with $w \le 16$, it broadcasts the current retained rank $m$ plus the offset vector $(0, 1, \dots, 15)$ in a single 32-byte AVX2 store (`vmovdqu`) straight into byte $c$'s queue chunk inside the block's output buffer, advancing byte $c$'s queue cursor by $2w$ bytes and incrementing $m$ by $w$. That single branchless store—[Sixteen at a stroke](../blog/2026-11-21-sixteen-at-a-stroke.md)—eliminates per-row branching across 95% of loop iterations. Whenever Pass 1 meets a thick run ($w > 16$), it calls the outlined `take_thick` handler, which merges any width-127 continuation records and appends one strip entry recording the byte, start offset, and width for the elimination arena.

<aside class="il-gloss" markdown>**Why Pass 1 borrows the output buffer.** Storing 256 variable-length rank queues in separate heap allocations would inflate every worker's working set and evict shared L3 cache lines. By carving 512-entry `OutQ16` chunks directly out of the block's already-allocated output buffer, Pass 1 keeps worker scratch small—and [wiring](wiring.md) drains those chunks before [spelling](spelling.md) writes decoded text over the same memory.</aside>

## The mathematics

For a non-empty block $t : \mathrm{Fin}\,n \to \Sigma$, let $\pi_{\mathrm{bwt}} = \mathrm{Tuple.sort}(\mathrm{rotation}\,t)$ be the stable permutation sorting the $n$ cyclic rotations of $t$ in lexicographic order. The last column is $L(i) = t(\pi_{\mathrm{bwt}}(i) - 1)$, and the unrotated block sits at row $\mathrm{origPtr} = \pi_{\mathrm{bwt}}^{-1}(0)$.

The **Last-to-First permutation** $\mathrm{LF}_L \in \mathrm{Perm}(\mathrm{Fin}\,n)$ is defined in `LeanBwt/BWT.lean` directly as the inverse of the stable sort of $L$:

$$
\mathrm{LF}_L := (\mathrm{Tuple.sort}\,L)^{-1}, \qquad \Psi_L := \mathrm{LF}_L^{-1} = \mathrm{Tuple.sort}\,L.
$$

Its defining order property (`lf_lt_lf_iff`) states that $\mathrm{LF}_L(j) < \mathrm{LF}_L(i)$ if and only if $L(j) < L(i)$, or $L(j) = L(i)$ and $j < i$. Counting the rows satisfying that condition gives the explicit bucket-offset formula (`lf_val_eq_count`):

$$
\mathrm{LF}_L(i) = \bigl|\{j : L(j) < L(i)\}\bigr| + \bigl|\{j < i : L(j) = L(i)\}\bigr|.
$$

From this follows the structural theorem that makes run-compressed inversion possible (`lf_const_run_translate`): on any contiguous equal-byte run $[a, a + w)$ where $L(a + d) = c$ for all $0 \le d < w$, $\mathrm{LF}_L$ acts as a rigid translation:

$$
\mathrm{LF}_L(a + d) = \mathrm{LF}_L(a) + d \qquad (0 \le d < w).
$$

Grouping $L$ into its maximal equal-byte runs therefore expresses $\mathrm{LF}_L$ as a discrete **weighted [interval exchange](../blog/2026-11-10-rauzy-veech-reconstruction.md)** (`WordIET.ofColumn`), with domain order `top` listing runs in column order and image order `bot` stably sorted by byte value. Pass 1 refines that picture for Open: thin runs ($w \le 16$) are kept in the retained prefix $[0, m)$ via per-byte rank queues, while thick runs ($w > 16$) become the strips handed to right-end elimination.

## Formal statements in Lean

[`LeanBwt/BWT.lean`](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/BWT.lean) ([Proving what unsafe Rust takes on trust](../blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust.md)) proves the counting formula, rigid run translation, and cyclic rotation identity for $\mathrm{LF}_L$, and `LeanBwt/IET.lean` proves that constructing the run-based interval exchange `WordIET.ofColumn` evaluates identically to $\mathrm{LF}_L$ on every row.

<!-- stages:begin pass-1-lean-table -->
| Declaration | Kind | Source | Role |
|---|---|---|---|
| [`LeanBwt.lf`](https://lmmx.github.io/mibz2/lean/LeanBwt/BWT.html#LeanBwt.lf) | `abbrev` | [BWT.lean:56](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/BWT.lean#L56) | Defines the Last-to-First permutation `LF = (Tuple.sort L).symm`. |
| [`LeanBwt.lf_val_eq_count`](https://lmmx.github.io/mibz2/lean/LeanBwt/BWT.html#LeanBwt.lf_val_eq_count) | `theorem` | [BWT.lean:85](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/BWT.lean#L85) | Proves `LF(i)` equals count of smaller bytes plus earlier occurrences of `L[i]` — the bucket-offset rule Pass 1 accumulates. |
| [`LeanBwt.lf_const_run_translate`](https://lmmx.github.io/mibz2/lean/LeanBwt/BWT.html#LeanBwt.lf_const_run_translate) | `theorem` | [BWT.lean:140](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/BWT.lean#L140) | Proves every equal-byte run translates rigidly under `LF`, justifying strip compression. |
| [`LeanBwt.WordIET.ofColumn`](https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.ofColumn) | `def` | [IET.lean:280](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L280) | Builds the initial discrete interval exchange from maximal equal-byte runs of L. |
| [`LeanBwt.WordIET.ofColumn_eval_eq_lf`](https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.ofColumn_eval_eq_lf) | `theorem` | [IET.lean:533](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L533) | Proves evaluating `ofColumn L` reproduces `lf L` at every row. |
| [`LeanBwt.AdditionalFacts.checkpoints`](https://lmmx.github.io/mibz2/lean/LeanBwt/AdditionalFacts.html#LeanBwt.AdditionalFacts.checkpoints) | `def` | [AdditionalFacts.lean:22](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/AdditionalFacts.lean#L22) | Capture the last thin ordinal known to end by each 65,536-row fence. |
| [`LeanBwt.AdditionalFacts.dispatch`](https://lmmx.github.io/mibz2/lean/LeanBwt/AdditionalFacts.html#LeanBwt.AdditionalFacts.dispatch) | `def` | [AdditionalFacts.lean:35](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/AdditionalFacts.lean#L35) | Count actual burst dispatches and slow checks including landings exactly on a fence. |
<!-- stages:end pass-1-lean-table -->

## Rust implementation

Pass 1 lives in `src/open.rs` (`construct_first_slot8`, `process_chunk_slot8_avx2`, and `take_thick`), backed by the chunked queue allocator in `src/open/outq.rs`.

<!-- stages:begin pass-1-rust-table -->
| Function | Source | Role |
|---|---|---|
| [`Kernel::construct_capped`](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L696) | [src/open.rs:696](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L696) | Entry point allocating scratch and orchestrating Pass 1, induction, and wiring under the admission cap. |
| [`Kernel::construct_first_slot8`](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L894) | [src/open.rs:894](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L894) | Drives Pass 1 over compact run records using 8-byte `(cur, end)` queue descriptors (`Slot8`). |
| [`process_chunk_slot8_avx2`](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L516) | [src/open.rs:516](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L516) | AVX2 hot loop broadcasting rank `m + iota` via 32-byte unaligned stores for thin runs (`w <= 16`). |
| [`take_thick`](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L398) | [src/open.rs:398](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L398) | Outlined handler merging width-127 continuations and appending thick strips (`w > 16`) for elimination. |
| [`OutQMeta::push_slow`](https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L532) | [src/open/outq.rs:532](https://github.com/lmmx/mibz2/blob/master/src/open/outq.rs#L532) | Allocates a new queue chunk inside the block's output buffer when a per-byte queue fills. |
| [`extra::sparse`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/extension/count.rs#L37) | [research/composition-probes/carried-facts/extension/count.rs:37](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/extension/count.rs#L37) | Research census. Compare certified bursts with width-16 conservative bounds. |
<!-- stages:end pass-1-rust-table -->

## Cost decomposition

Pass 1 is retiring-capable on the i9 (64.4% Retiring at 1T, 66.3% at 10T streaming) and carries the largest unexplained residual in the per-block cost map ($R^2 = 0.714$, intercept $+23.4\%$). That intercept (`pass1_out_zero_byte = 0.045 ns/B`) reflects single-threaded `decode-1t`, where runt blocks shrink `Scratch::ll` and force `out.resize(n + 16, 0)` to refill `170.96 MB` (`0.815 B/B`, `6.38%` Ir), together with queue-chunk management and thick-vs-thin branching. It does not apply as a full-buffer fill to `10t_par_fused`, where pooled buffers keep their length (`0.037 B/B` cold+warm, `0.0016 B/B` steady state; [#3840](https://github.com/lmmx/mibz2/pull/3840)); `research/cost-map/plan.py` now charges `pass1_out_zero_byte` using path-specific counts.

<!-- stages:begin pass-1-cost-table -->
### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
|---|---:|---:|---:|---:|---|
| 1T `decode` (default) | 637.0 M (10.6%) | 2.02 | 2.66 | 6.44 | 64.4 / 17.6 / 2.7 / 15.3% |
| 1T `decode` (`jcc32`) | 637.6 M (10.8%) | 2.03 | 2.67 | 6.45 | 64.1 / 16.0 / 3.5 / 16.4% |
| 10T stream (default) | 607.9 M (11.9%) | 2.02 | 2.79 | 6.49 | 66.3 / 18.4 / 3.4 / 12.0% |
| 10T direct (default) | 677.7 M (9.4%) | 2.05 | 2.54 | 6.48 | 60.2 / 16.2 / 3.8 / 19.9% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | $R^2$ | RMSE / Int | Fitted slopes |
|---|---|---:|---|---|
| pass1 (VM 1T) (258.3 µs) | `mtf_runs` | **0.5726** | 28.7 µs (11.1%) · +57.7% | `mtf_runs` 1.56 ns |
| pass1 (VM 1T) (258.3 µs) | `mtf_runs + m + strips` | **0.7137** | 23.5 µs (9.1%) · +23.4% | `mtf_runs` 1.53 ns, `m` 0.16 ns, `strips` 22.5 ns |
<!-- stages:end pass-1-cost-table -->

### Inside the stage

The 19 December critical-path screen disassembled `process_chunk_slot8_avx2` and established that Pass 1 has no hidden microarchitectural chain: zero spills in the 20-instruction thin path, matched 32-bit cursor stores and loads (zero partial STLF), and all loop state in registers. It runs right at its Skylake issue bound (~4.2 cycles per record).

<!-- stages:begin pass-1-substage-table -->
From the 19 December critical-path screen of `construct_first_slot8` (`process_chunk_slot8_avx2` + `take_thick` + `OutQMeta::push_slow`) on all 233 Open Wikidata blocks (16,320,934 records, 15,141,602 loop iterations).

| Sub-stage / component | Count or share | Measured cost / mechanism |
|---|---|---|
| Thin runs (width ≤ 16, `process_chunk_slot8_avx2`) | 95.0% of iterations (75.3% width 1, 11.1% width 2; mean 1.86 rows) | 20 instructions / 22 uOps / 4.28 Skylake cycles/iter (issue-bound; 0 spills) |
| Thick runs (width > 16, outlined `take_thick`) | 5.0% of iterations (755,015 calls, absorbing 1,179,332 width-127 continuations) | 22.5 ns/strip slope in cost map; call boundary pushes 9 stack args + `vzeroupper` |
| Constant per-block floor (`out.resize(n + 16, 0)` & queue setup) | +23.4% intercept (+60.4 µs/block) on VM 1T; 0.815 B/B in `decode-1t` vs 0.037 B/B cold / 0.0016 B/B steady in `10t_par_fused` | Audit [#3840](https://github.com/lmmx/mibz2/pull/3840): `0.045 ns/B` is a 1T runt-shrink effect (`Scratch::ll`), not a full-buffer 10T fill; `plan.py` now charges it path-specifically (R² = 0.714 on VM 1T) |
<!-- stages:end pass-1-substage-table -->

## Permutation atlas role

**Atlas role: Edge (defines the permutation implicitly).** Pass 1 does not construct an explicit row-to-row permutation table. Instead, it defines the exact partition between the $m$ retained thin rows and the thick strips to be eliminated, and records the per-byte rank queues that [wiring](wiring.md) will later pair with the output of [induction](induction.md) to materialise the compressed permutation $\Psi_m$.

## Levers tried

Sixteen-at-a-stroke AVX2 stores and in-output-buffer `OutQ16` queues are kept. Ten exact codegen variants tested on 19 December—including table-driven `INC[w]` increments, byte loads, two-record unrolling, delta tracking (`d = pos - m`), and inlining common thick runs with a register-only signature (`V12`, `V14`, `V16`)—all missed the frozen bar across both builds because the thin path is already issue-bound.

<!-- stages:begin pass-1-levers-table -->
| Lever | Status | Change | Measured outcome | Record |
|---|---|---|---|---|
| 16-at-a-stroke AVX2 `iota` stores (`process_chunk_slot8_avx2`) | **Kept** | Broadcasts `m + iota` as a single 32-byte `vmovdqu` store for every thin run `w <= 16`, advancing cursor by `2*w`. | −5% whole-decode wall on Wikidata 10T (v0.5.8); 0 spills in thin path. | [Sixteen at a stroke](../blog/2026-11-21-sixteen-at-a-stroke.md) |
| In-output-buffer `OutQ16` chunked queues | **Kept** | Borrows the block's own output buffer as scratch for per-byte rank queues, shrinking worker RSS. | Shipped baseline; cut worker scratch and eliminated separate queue allocation. | [Shrinking worker scratch](../blog/2026-11-28-shrinking-worker-scratch-speeds-the-scanner.md) |
| Inline thick runs + register-only signature (V12 / V14 / V16) | **Killed** | Inlined common thick case and passed loop state in 6 registers (`PTR` + `DLT`). | V14 hit 0.892x default (−10.8%) but only 0.974x JCC-32B; V12 hit 0.916x/0.929x (missed frozen 0.915x bar; <1% whole decode). | [Pass 1 hot-loop journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-pass1.md) |
| Two-record-per-iteration unroll (V6 / P1) and `INC[w]` table (V1) | **Killed** | Loaded two 16-bit records per iteration (V6) or replaced broadcast+add with table lookup (V1). | V6 slowed +0.7%/+4.7% (pairs break on thick runs); V1 slowed +2.0%/+2.2% (address rematerialisation). | [Pass 1 hot-loop journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-pass1.md) |
| Fill-free construction (`reserve` + `set_len`) | **Killed** | Skipped zero-filling the output buffer and links table. | 0.974x–1.018x across 1T/4T default & 32B (every 95% CI crossed 1.0); failed 8.5% bar. | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Thick-strip checkpoints | **Stopped** | P4 samples a thin-record ordinal at thick emission. The last safe sample in each epoch extends a pass-1 burst without touching the hot record format. | 755,015 captures buy only 506 jumps and save 47,740 checks. Even a full misprediction per saved test buys 0.073 ms at ten threads. | [Handoff screen](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs) |
| Pass 1 `out.resize(n + 16, 0)` zero-fill audit (#3840) | **Stopped** | Audited `src/open.rs:703` read-before-write safety and Callgrind-measured `memset` bytes across 1T and 10T routes. | Not overwritten before read (`FlatSlice` over-reads up to 15 unwritten bytes into `[u8; 16]`, making `MaybeUninit`/`set_len` UB). `0.045 ns/B` came from 1T `Scratch::ll` runt-shrinking (`0.815 B/B` in `decode-1t`); pooled `10t_par_fused` keeps buffer lengths (`0.037 B/B` cold+warm, `0.0016 B/B` steady state, `-0.124%` wall). `plan.py` now charges it path-specifically. | [pass1-out-zero-audit report](https://github.com/lmmx/mibz2/blob/master/research/explorations/pass1-out-zero-audit/REPORT.md) |
<!-- stages:end pass-1-levers-table -->

## External primitive catalogue

<!-- stages:begin pass-1-catalogue-table -->
Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `c7772c120512`). Full catalogue: [`primitive-catalogue.json`](https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json).

| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |
|---|---|---|---:|---:|---:|---|
| `b2i_bmi1` (`simdjson_bitmask_to_index_tzcnt`) | `bmi1_tzcnt_blsr` | simdjson (Apache-2.0) | 26.265 (6.22) | 26.505 (6.27) | 44.893× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `b2i_ref` (`simdjson_bitmask_to_index_tzcnt`) | `scalar_ref` | simdjson (Apache-2.0) | 35.694 (8.45) | 32.918 (7.79) | 61.014× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp32_avx2` (`dp_stream_compact_vpermd_u32`) | `avx2_vpermd_lut` | data-parallel / AVX2 (public literature) | 0.281 (4.26) | 0.286 (4.33) | 0.790× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp32_ref` (`dp_stream_compact_vpermd_u32`) | `scalar_ref` | data-parallel / AVX2 (public literature) | 0.854 (12.93) | 0.860 (13.03) | 2.391× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp8_ref` (`dp_stream_compact_vpshufb_u8`) | `scalar_ref` | data-parallel / Lemire (public literature) | 0.763 (11.56) | 0.797 (12.06) | 2.142× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp8_ssse3` (`dp_stream_compact_vpshufb_u8`) | `ssse3_pshufb_lut` | data-parallel / Lemire (public literature) | 0.175 (2.64) | 0.180 (2.73) | 0.489× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `count0_avx2` (`avx2_vpsadbw_byte_hist_reduce`) | `avx2_popcnt` | AVX2 idiom (clean-room idiom) | 0.050 (10.40) | 0.050 (10.40) | 0.142× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `count0_ref` (`avx2_vpsadbw_byte_hist_reduce`) | `scalar_ref` | AVX2 idiom (clean-room idiom) | 0.117 (24.45) | 0.116 (24.35) | 0.333× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `hist_tiled` (`libcubwt_tiled_histogram_scan`) | `portable_4way_tiled` | libcubwt (algo only) (Apache-2.0 (algo)) | 0.354 (74.22) | 0.352 (73.93) | 1.010× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `nib_avx2` (`simdjson_nibble_vpshufb_classify`) | `avx2_vpshufb` | simdjson (Apache-2.0) | 0.062 (13.12) | 0.062 (12.94) | 0.178× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `nib_ref` (`simdjson_nibble_vpshufb_classify`) | `scalar_ref` | simdjson (Apache-2.0) | 0.403 (84.55) | 0.403 (84.47) | 1.152× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `p1_gap_ref` (`pass1_accum_gap_profile`) | `scalar_ref` | mibz2/synthesis (Apache-2.0/MIT) | 0.747 (11.30) | 0.858 (12.99) | 2.094× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `p1_thist_ref` (`pass1_thin_symbol_hist`) | `scalar_ref` | mibz2/synthesis (Apache-2.0/MIT) | 0.739 (11.19) | 0.739 (11.19) | 2.072× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pbig_ref` (`libsais_prefix_bigrams_simd`) | `scalar_ref` | libsais (Apache-2.0 WITH LLVM-exception) | 0.305 (4.66) | 0.306 (4.67) | 1.000× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pbig_sse2` (`libsais_prefix_bigrams_simd`) | `sse2_prefix16` | libsais (Apache-2.0 WITH LLVM-exception) | 0.252 (3.85) | 0.255 (3.90) | 0.827× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pdep_bmi2` (`avx2_pdep_pext_scatter_extract`) | `bmi2_pdep` | Intel BMI2 ISA (clean-room idiom) | 0.443 (0.10) | 0.453 (0.11) | 0.756× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pdep_ref` (`avx2_pdep_pext_scatter_extract`) | `scalar_ref` | Intel BMI2 ISA (clean-room idiom) | 40.455 (9.58) | 40.509 (9.59) | 69.143× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pext_bmi2` (`avx2_pdep_pext_scatter_extract`) | `bmi2_pext` | Intel BMI2 ISA (clean-room idiom) | 0.444 (0.10) | 0.454 (0.11) | 0.759× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pext_ref` (`avx2_pdep_pext_scatter_extract`) | `scalar_ref` | Intel BMI2 ISA (clean-room idiom) | 40.918 (9.69) | 40.942 (9.69) | 69.926× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `psum_avx2` (`fastpfor_simd_prefix_sum_u32`) | `avx2_lane_doubling` | FastPFor (Apache-2.0) | 0.296 (4.49) | 0.301 (4.55) | 0.830× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `psum_ref` (`fastpfor_simd_prefix_sum_u32`) | `scalar_ref` | FastPFor (Apache-2.0) | 0.357 (5.40) | 0.358 (5.42) | 1.000× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pxor_clmul` (`simdjson_prefix_xor_clmul`) | `pclmulqdq_sse2` | simdjson (Apache-2.0) | 0.273 (0.07) | 0.280 (0.07) | 0.468× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pxor_ref` (`simdjson_prefix_xor_clmul`) | `scalar_ref` | simdjson (Apache-2.0) | 0.585 (0.14) | 0.586 (0.14) | 1.000× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `rank512` (`succinct_rank512_popcnt`) | `portable_popcnt_512` | paper (Vigna 2008) (clean-room from paper) | 5.068 (4.84) | 5.060 (4.83) | 1.037× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `segscan_ref` (`dp_segmented_scan_add`) | `scalar_ref` | Blelloch 1990 (public literature) | 0.644 (9.74) | 0.648 (9.81) | 1.805× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `svb_ref` (`streamvbyte_unpack_vpshufb`) | `scalar_ref` | streamvbyte (Apache-2.0) | 4.381 (66.34) | 4.383 (66.36) | 12.290× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `svb_ssse3` (`streamvbyte_unpack_vpshufb`) | `ssse3_pshufb_lut` | streamvbyte (Apache-2.0) | 0.240 (3.64) | 0.251 (3.80) | 0.675× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `zr_avx2` (`avx2_rle2_zero_run_scan`) | `avx2_bmi1` | AVX2/BMI1 idiom (clean-room idiom) | 0.053 (11.07) | 0.053 (11.10) | 0.151× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `zr_ref` (`avx2_rle2_zero_run_scan`) | `scalar_ref` | AVX2/BMI1 idiom (clean-room idiom) | 0.399 (83.70) | 0.399 (83.69) | 1.141× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
<!-- stages:end pass-1-catalogue-table -->

## Open questions

1. **Breaking the per-record iteration cost on width-1 runs.** Three quarters of all thin runs in Pass 1 have width 1, yet each pays a full ~18-µop loop iteration. Only a representation change—either grouping thin runs by byte earlier or encoding singleton runs in a denser form that [wiring](wiring.md) can still drain cheaply—can cut iterations substantially.
2. **Output-buffer zero-filling (`out.resize(n + 16, 0)`) — resolved by [#3840](https://github.com/lmmx/mibz2/pull/3840).** The $+23.4\%$ VM 1T intercept (`pass1_out_zero_byte = 0.045 ns/B`) came from single-threaded `decode-1t`, where runt blocks shrink `Scratch::ll` (`0.815 B/B`, `170.96 MB` ×1, `6.38%` Ir). On `10t_par_fused`, pooled buffers keep their length (`0.037 B/B` cold+warm, `0.0016 B/B` steady state; `-0.124%` wall), and `FlatSlice::put` / `short_array` over-read up to 15 unwritten bytes into `[u8; 16]`, ruling out `MaybeUninit`/`set_len` without rewriting `FlatSlice`. `research/cost-map/plan.py` now charges `pass1_out_zero_byte` path-specifically; any remaining 1T runt-refill belongs to a safe `Scratch::small` buffer rather than `src/open.rs:703` (`pass1` still carries `52.7 ms` 10T / `54.5 ms` 1T total headroom in [#3759](https://github.com/lmmx/mibz2/pull/3759), Rank 6).
3. **Thick/thin threshold (`LIMIT = 16` confirmed by [#3759](https://github.com/lmmx/mibz2/pull/3759)).** The `#3759` 233-block parameter sweep (`LIMIT ∈ {2..64}`) puts the continuous trough at `LIMIT = 16..24` (`L = 20` saves only `0.57%` 10T / `0.69%` 1T on paper before breaking `process_chunk_slot8_avx2`'s single-YMM `w <= 16` store), while lowering `LIMIT < 16` regresses steeply (`L = 8`: `+7.2%`, `L = 4`: `+18.9%`). Choosing `LIMIT` per block adds $< 1\%$ net headroom (`0.78%` 1T / `0.96%` 10T zero-cost oracle over best fixed setting), ruling out dynamic per-block `LIMIT` tuning.

---

Previous: [2. MTF and runs](mtf-and-runs.md) · Next: [4. Induction and elimination](induction.md) · Back to [Decoder stages](index.md)
