---
description: "Stage 1 of mibz2: canonical Huffman decoding, its bit-buffer dependency chain, Rust implementation, i9 cost decomposition, levers tried, and open questions."
---

# 1. Huffman decoding

Every bzip2 block begins with a header declaring which byte values appear in the block, up to six canonical Huffman codebooks, and a sequence of move-to-front-coded *selectors* that choose which codebook governs each group of fifty symbols. Huffman decoding walks the compressed bit stream from left to right, switching tables at selector boundaries and unpacking variable-length prefix codes into move-to-front indices until it encounters the block's end-of-block symbol (`EOB`). Because a block's end in the bit stream is known only after its symbols have been decoded—unless a parallel path speculatively hunts for the 48-bit block magic first—this stage is the one inherently sequential phase of streaming decompression.

<!-- stages:begin huffman-summary -->
| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
|---|---|
| **Abstract count** | `huff_syms` — 24,970,771 total (mean 107,171/block, CV 0.251) |
| **Fitted unit price** | 2.63 ns/sym ($R^2=0.978$) |
| **i9 cycle share (1T)** | **11.2%** (672.2 M cycles, 0.801 cyc/B, IPC 2.00) |
| **i9 cycle share (10T stream / direct)** | **13.9%** / **9.6%** |
| **i9 Top-Down L1 (1T default)** | Ret 48.0% · BadSpec 14.9% · FE 4.9% · BE 32.2% |
| **i9 planner headroom** | **41.5 ms** 1T (1.27→0.85 ns/huff_sym) / **52.2 ms** 10T CPU (1.45→0.93 ns/huff_sym; [#3759](https://github.com/lmmx/mibz2/pull/3759)) |
| **Atlas role** | **None** |
<!-- stages:end huffman-summary -->

## What the stage does

In plain terms, the scanner reads compressed bits into a 64-bit register, peeks at the top ten bits, and indexes a small L1-resident lookup table. Because bzip2's most frequent symbols—especially `RUNA` and `RUNB`, which encode runs of zeros in the move-to-front stream—are often only two or three bits wide, mibz2 packs up to three complete symbols into a single ten-bit lookup entry. On Wikidata, each ten-bit probe decodes slightly more than two symbols on average. Codes longer than ten bits fall through to a cold canonical-length decoder, and consecutive fifty-symbol groups that share the same selector are coalesced so the hot loop runs across a whole selector run before re-checking table state.

Since release 0.5.29, the scanner hands each block's symbols to downstream workers in a compact one-byte-per-symbol buffer (`SymBuf`) accompanied by a sparse list of positions where symbol `256` appears (since `EOB` terminates the block and only alphabet size 258 ever emits symbol `256` before it). Cutting the handover payload in half reduced cache pressure between the scanner and its workers across every thread count.

<aside class="il-gloss" markdown>**Why the scanner sets the streaming ceiling.** Herein sits the serial bottleneck that bounds `StreamDecoder` on ten cores: eight workers decode blocks in parallel, yet one scanner thread must unpack every block's Huffman stream in order so blocks enter the pipeline without false magic matches. Even though Huffman is a modest share of total CPU cycles across all cores, its wall time on that single core directly caps peak streaming throughput.</aside>

## The mathematics

A bzip2 codebook on an alphabet $\Sigma = \{0, 1, \dots, \alpha - 1\}$ (with $\alpha \le 258$: `RUNA` $= 0$, `RUNB` $= 1$, literals $2, \dots, \alpha - 2$, and `EOB` $= \alpha - 1$) is specified solely by its codeword bit-lengths $\ell : \Sigma \to \{1, \dots, 20\}$ satisfying the Kraft–McMillan equality

$$
\sum_{s \in \Sigma} 2^{-\ell(s)} = 1.
$$

Canonical [Huffman coding](https://en.wikipedia.org/wiki/Canonical_Huffman_code){ .il-ref } orders symbols by $(\ell(s), s)$ and assigns each code of length $k$ an integer in $[b_k, b_k + c_k)$, where $c_k = |\{s : \ell(s) = k\}|$ and the first code of length $k$ satisfies the recurrence

$$
b_1 = 0, \qquad b_{k+1} = 2\,(b_k + c_k).
$$

Decoding a bit stream $B \in \{0,1\}^*$ from bit offset $p$ advances a sequential state transition on the remaining bits. Using a $W$-bit root table ($W = 10$ in mibz2) with greedy multi-symbol packing up to $K = 3$ symbols, each table entry at $W$-bit prefix $u = \mathrm{peek}_W(B, p)$ returns a tuple $(s_1, \dots, s_r, d)$ with $r \in \{1, \dots, K\}$ and $d = \sum_{j=1}^r \ell(s_j) \le W$, or a slow-path marker when the leading symbol has $\ell(s_1) > W$. The bit position updates strictly serially:

$$
p_{t+1} = p_t + d\bigl(\mathrm{peek}_W(B, p_t)\bigr).
$$

Because $p_{t+1}$ depends directly on the bits consumed by the lookup at $p_t$, no subsequent lookup in the same stream can compute its table index until the previous load and shift complete. On Skylake-derived cores this recurrence forms an irreducible 7-cycle loop-carried chain (`shr` 1 cycle + L1 table load 5 cycles + BMI2 `shlx` 1 cycle), plus one cycle per four-lookup batch to refill the bit buffer.

## Formal statements in Lean

[`research/lean-bwt/`](https://github.com/lmmx/mibz2/tree/master/research/lean-bwt) ([Proving what unsafe Rust takes on trust](../blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust.md)) formalises BWT inversion starting from the decoded [last column](../blog/2026-12-08-taking-a-bwt-apart.md) $L$. Huffman decoding lies strictly upstream of that boundary: proving canonical Huffman decoding correct against libbzip2's bitstream grammar would compose directly before `WordIET.ofColumn` without altering any existing theorem.

<!-- stages:begin huffman-lean-table -->
| Declaration | Kind | Source | Role |
|---|---|---|---|
| [`LeanBwt.WordIET.ofColumn`](https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.ofColumn) | `def` | [IET.lean:280](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L280) | Formal boundary: Lean begins at the decoded BWT column L; Huffman sits upstream of the proof. |
| [`LeanBwt.CarriedFacts.coissued`](https://lmmx.github.io/mibz2/lean/LeanBwt/CarriedFacts.html#LeanBwt.CarriedFacts.coissued) | `def` | [CarriedFacts.lean:40](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CarriedFacts.lean#L40) | Count fast entries whose first two symbols could share one MTF action. |
| [`LeanBwt.CarriedFacts.signatures`](https://lmmx.github.io/mibz2/lean/LeanBwt/CarriedFacts.html#LeanBwt.CarriedFacts.signatures) | `def` | [CarriedFacts.lean:30](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CarriedFacts.lean#L30) | Compare all root inputs across adjacent blocks and at a ten-block stride. |
<!-- stages:end huffman-lean-table -->

## Rust implementation

The hot path splits across four modules: stream-level orchestration in `src/stream.rs`, header and selector-run dispatch in `src/block.rs`, table construction and the four-lookup batch loop in `src/huff.rs`, and the register-carried bit buffer in `src/bits.rs`.

<!-- stages:begin huffman-rust-table -->
| Function | Source | Role |
|---|---|---|
| [`Scanner::next_compact`](https://github.com/lmmx/mibz2/blob/master/src/stream.rs#L221) | [src/stream.rs:221](https://github.com/lmmx/mibz2/blob/master/src/stream.rs#L221) | Streaming entry point on the dedicated scanner thread (1T and 10T streaming). |
| [`read_item_compact_with_scratch`](https://github.com/lmmx/mibz2/blob/master/src/block.rs#L709) | [src/block.rs:709](https://github.com/lmmx/mibz2/blob/master/src/block.rs#L709) | Reads one block header, selector list, code lengths, and compact 1-byte symbol stream. |
| [`decode_runs_bmi2`](https://github.com/lmmx/mibz2/blob/master/src/block.rs#L256) | [src/block.rs:256](https://github.com/lmmx/mibz2/blob/master/src/block.rs#L256) | BMI2 target-feature wrapper dispatching coalesced selector runs into `Huff::decode_run`. |
| [`Huff::fill_lut`](https://github.com/lmmx/mibz2/blob/master/src/huff.rs#L521) | [src/huff.rs:521](https://github.com/lmmx/mibz2/blob/master/src/huff.rs#L521) | Builds the 10-bit root lookup table packing up to K=3 symbols per entry. |
| [`Huff::decode_run`](https://github.com/lmmx/mibz2/blob/master/src/huff.rs#L735) | [src/huff.rs:735](https://github.com/lmmx/mibz2/blob/master/src/huff.rs#L735) | Hot loop executing the pipelined 4-lookup batch over the register-resident bit buffer. |
| [`BitReader::refill`](https://github.com/lmmx/mibz2/blob/master/src/bits.rs#L32) | [src/bits.rs:32](https://github.com/lmmx/mibz2/blob/master/src/bits.rs#L32) | Refills the 64-bit MSB-first bit buffer from the compressed byte stream. |
| [`facts::front`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/collect.rs#L68) | [research/composition-probes/carried-facts/collect.rs:68](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/collect.rs#L68) | Research census. Recover repaired symbols, actual table transitions and signatures before the worker. |
<!-- stages:end huffman-rust-table -->

## Cost decomposition

Across the 233 Open Wikidata blocks, `huff_syms` alone explains nearly all block-to-block variance in scan time ($R^2 = 0.978$) with an intercept indistinguishable from zero. The small positive residual correlation with `bands_long` reflects blocks with skewed symbol-length distributions that hit the slow table path slightly more often.

<!-- stages:begin huffman-cost-table -->
### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
|---|---:|---:|---:|---:|---|
| 1T `decode` (default) | 672.2 M (11.2%) | 1.60 | 2.00 | 5.61 | 48.0 / 14.9 / 4.9 / 32.2% |
| 1T `decode` (`jcc32`) | 671.8 M (11.3%) | 1.63 | 2.04 | 5.73 | 48.9 / 15.4 / 4.5 / 31.2% |
| 10T stream (default) | 707.9 M (13.9%) | 1.62 | 1.92 | 4.92 | 46.3 / 13.0 / 4.7 / 36.0% |
| 10T direct (default) | 697.9 M (9.6%) | 1.60 | 1.93 | 5.68 | 46.3 / 14.3 / 4.9 / 34.5% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | $R^2$ | RMSE / Int | Fitted slopes |
|---|---|---:|---|---|
| huffman_scan (VM 1T) (277.6 µs) | `huff_syms` | **0.9778** | 10.7 µs (3.8%) · -1.6% | `huff_syms` 2.63 ns |
| huffman_scan (VM 1T) (277.6 µs) | `huff_syms + mtf_runs` | **0.9783** | 10.5 µs (3.8%) · -3.0% | `huff_syms` 2.88 ns, `mtf_runs` -0.32 ns |
<!-- stages:end huffman-cost-table -->

### Inside the stage

The 19 December critical-path screen disassembled `Huff::decode_run` and isolated two distinct regimes inside the stage: the pipelined four-lookup batch running at the hardware latency floor of the serial shift-lookup chain, and a fixed overhead paid at every coalesced selector-run boundary. That screen fitted the overhead by regression. Re-encoding each block with its groups sorted by table, so that only the boundaries go, has since [measured it directly at about 30 ns](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-24-huffman-ceilings-reconciled.md).

<!-- stages:begin huffman-substage-table -->
From the 19 December critical-path screen of `Huff::decode_run` on 431 Wikidata blocks (24,978,868 symbols, 12.0M root lookups) and 52 text blocks (18,443,704 symbols); the boundary price is from the 24 December regrouping control on the same corpora.

| Sub-stage / component | Count or share | Measured cost / mechanism |
|---|---|---|
| 4-lookup pipelined batch (`decode_run` hot loop) | 93.2% of 12.0M root lookups (2.08 syms/lookup); 84.1% of instructions | 7 cycles/lookup (29 cycles/batch of 4); ~1.05–1.15 ns/symbol on VM |
| Selector-run boundaries (entry, 12-sym guard, two scalar tail loops) | Mean 132 symbols per coalesced run; 14–19% of Wikidata Huffman time | About 30 ns per coalesced run on a VM (27.5–30.3 ns by block minima), mostly the loop exit waiting for the lookup chain. Replaces the fitted 43–59 ns. |
| Slow table entries & run tails | 6.8% of root lookups; 15.9% of instructions | Cold `decode_entry_slow` / `decode_slow` path |
<!-- stages:end huffman-substage-table -->

## Permutation atlas role

**Atlas role: None.** Huffman decoding neither defines nor consumes a permutation. It translates variable-length prefix codes into a flat sequence of move-to-front indices and marks the exact end of each block in the bit stream.

## Levers tried

The three kept levers established the register-resident bit buffer, compact one-byte symbol handover, and the 10-bit $K \le 3$ multi-symbol lookup table. Nine subsequent variants tested on the 19 December critical-path screen—six removing off-chain stack traffic and three unifying selector-run boundaries into one loop—all failed to beat the verbatim loop because the register file is already saturated and the 7-cycle serial lookup chain pins throughput. The 24 December round then attacked the run boundary and the chain with new mechanisms, and none made a Wikidata decode measurably faster.

<!-- stages:begin huffman-levers-table -->
| Lever | Status | Change | Measured outcome | Record |
|---|---|---|---|---|
| Bit buffer in a local register (`BitState`) | **Kept** | Moved bit buffer and live-bit count out of `&mut BitReader` into local registers inside `decode_run`. | −13% Huffman stage time on Intel, −5% on AMD. | [Huffman bit buffer post](../blog/2026-11-05-huffman-bit-buffer.md) |
| Compact 1-byte symbol handover (`SymBuf`) | **Kept** | Scanner hands workers 1 byte per symbol plus a sparse list of 256-valued escapes instead of 2 bytes per symbol (v0.5.29). | −2.2% Wikidata 10T wall (0.978x), −4–5% text 8T, lower RSS. | [PR #3399](https://github.com/lmmx/mibz2/pull/3399) |
| 10-bit root LUT with K≤3 multi-symbol packing + BMI2 `shlx` | **Kept** | Packed up to three short symbols into one 32-bit entry of the 10-bit L1-resident table (2.08 syms/lookup on Wikidata). | Shipped baseline; 7 cycles/lookup on Skylake. | [src/huff.rs](https://github.com/lmmx/mibz2/blob/master/src/huff.rs#L521) |
| Wider root LUTs (>10-bit) and larger multi-symbol tables | **Killed** | Enlarged lookup width to cut lookup count. | Spilled L1d cache or failed whole-decoder gate. | [Huffman hot-loop journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-huffman.md) |
| Off-chain spill & tail cleanups (V1–V6) | **Killed** | Outlined slow step, `shrx` index, hoisted refill limit, one-loop tail (cut batch `rsp` refs 3→1). | 0.986x–1.006x across default & JCC-32B; loop is pinned by the 7-cycle serial bit-buffer chain. | [Huffman hot-loop journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-huffman.md) |
| Cross-run unified batch pipeline (V7–V9) | **Killed** | Merged selector-run boundaries into one loop with `c <= left` checks. | 1.010x–1.091x slower: cut per-run tax 59→34 ns, but three extra live values spilled table/batch pointers and raised per-symbol cost 1.05→1.39 ns. | [Huffman hot-loop journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-huffman.md) |
| Crossover roots and shared symbols | **Stopped** | H1–H4 pair adjacent roots, carry same-lookup move tags, expose a sign plane or reuse a previous canonical table. | On the split worker, 6,688 crossover roots cost more than the saved lookups. No full signature matched at either stride. Tags and rebasing also lost on paper. | [Handoff screen](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs) |
| Overrun a run's end, then rewind or bridge it | **Stopped** | Whole batches past the run's end with an exact rewind (#3971); branch-free saturating steps over the end (#3976). | Rewind 0.996x / 1.006x, bridge 1.055x / 1.053x (default / JCC-32B). With the run's batch count supplied free the rewind reaches only 0.973x. | [Reconciled ceilings](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-24-huffman-ceilings-reconciled.md) |
| Exactly two symbols a lookup | **Stopped** | Each 50-symbol group takes 25 lookups: no count, tail or run-end branch. | 1.033x / 1.037x: 2.98 pairs a group miss the 10-bit root, at about 23 ns each. | [PR #3983](https://github.com/lmmx/mibz2/pull/3983) |
| Finding positions off the root-table chain | **Stopped** | Four-codeword jumps by byte shuffle (#3974), a one-byte stride table (#3977), a byte-stepped boundary automaton (#3986). | 1.91x, 1.064x and 1.110x (default build). Free lookup positions would save 46–47% of Huffman time; the automaton gains only on runs far longer than Wikidata's. | [Reconciled ceilings](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-24-huffman-ceilings-reconciled.md) |
| Selectors several to a byte shuffle | **Stopped** | One `pshufb` of the group list opens up to four runs. | Reader 0.50x, whole scan 0.988x / 0.983x against a 0.98 bar; decode level. | [PR #3984](https://github.com/lmmx/mibz2/pull/3984) |
| 11-bit root for tables with many long codes | **Candidate** | A table with at least 4% of its Kraft mass past 10 bits, and at least 256 selectors, gets an 11-bit root. | VM scan 0.89–0.98x on executables and libraries, level on Wikidata and text. Not adopted: safety review and i9 run outstanding. | [PR #3988](https://github.com/lmmx/mibz2/pull/3988) |
<!-- stages:end huffman-levers-table -->

## External primitive catalogue

<!-- stages:begin huffman-catalogue-table -->
_No external catalogue arms mapped to this stage._
<!-- stages:end huffman-catalogue-table -->

## Open questions

1. **Knowing a run's lookup count before decoding it.** Selector-run boundaries take 14–19% of Wikidata Huffman time on a VM, mostly because the loop's exit waits for the lookup chain to deliver the symbol count. Supplying each run's batch count and end state would recover 11–15%, but an oracle that is given the count and still pays for its rewind recovers under 3%. Can the count come from anywhere cheaper than the chain? The [reconciled ceilings](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-24-huffman-ceilings-reconciled.md) give the budget by route. No i9 figure exists yet.
2. **Parallel bitstream scanning without speculative waste (`10t_par_fused`, Rank 1 in [#3759](https://github.com/lmmx/mibz2/pull/3759)).** In shipped `10t_stream`, the single scanner takes `147.4 ms` wall (`5.62 GB/s`), and even at its core-projector floor (`92.5 ms`, `0.93 ns/sym`, `52.2 ms` 10T headroom) a single scanner cannot reach the `83.88 ms` (`10 GB/s`) wall target. Composing `10t_direct`'s parallel `magic_scan` + `huffman_scan` with `10t_stream`'s L1-hot `spell_settle` and recycled buffers is the `#3759` cost planner's #1 lever (**5.62 → 7.62–7.93 GB/s** with zero new per-stage kernels), removing the single-scanner bottleneck so downstream worker gains can reach 10T wall.
3. **Formalising bzip2's canonical Huffman front end in Lean.** Defining `decodeCanonical` and proving exact agreement with the packed $K \le 3$ lookup table would close the upstream gap before [`WordIET.ofColumn`](https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.ofColumn).

---

Next stage: [2. MTF and runs](mtf-and-runs.md) · Back to [Decoder stages](index.md)
