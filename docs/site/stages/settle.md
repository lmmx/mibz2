---
description: "Stage 8 of mibz2: settle — bzip2 initial run-length expansion (RLE1) and IEEE CRC-32 verification, fused L1-hot settlement vs separate passes, i9 cost decomposition, and levers tried."
---

# 8. Settle: RLE1 expansion and CRC-32

Before the bzip2 encoder applies the Burrows–Wheeler transform, it applies a simple initial run-length encoding (RLE1) that replaces any run of four or more identical bytes with four copies of that byte followed by a single repeat-count byte `0..=251`. And before encoding starts, bzip2 computes a 32-bit IEEE CRC-32 over the raw uncompressed block bytes (and folds every block CRC into a stream-wide combined CRC). Settle is the final stage of decoding: it expands every RLE1 quartet back to the original bytes and verifies the block's CRC-32 before returning a single verified byte to the caller.

<!-- stages:begin settle-summary -->
| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
|---|---|
| **Abstract count** | `n` — 209,697,662 total (mean 899,990/block, CV 0.000) |
| **Fitted unit price** | VM 0.83 RLE1 + 0.10 CRC ns/B (constant $n$) |
| **i9 cycle share (1T)** | **20.5%** (1231.8 M cycles, 1.468 cyc/B, IPC 1.37) |
| **i9 cycle share (10T stream / direct)** | **0.1% separate + inside 22.4% fused `spell_settle`** / **4.5%** |
| **i9 Top-Down L1 (1T default)** | Ret 39.0% · BadSpec 4.8% · FE 13.4% · BE 42.8% |
| **i9 planner headroom** | **265.7 ms** 1T / **106.5 ms** 10T CPU (combined `spell_settle_bundle`: 3.59→1.09 ns/row 1T, 2.19→1.18 ns/row 10T; [#3759](https://github.com/lmmx/mibz2/pull/3759)) |
| **Atlas role** | **None** |
| **Throughput (Wikidata x4)** | **8.29 GB/s** recycled-buffer path (`par_fused`, with the worker stack); **5.77 GB/s** fresh-buffer `decode_parallel` (0.5.33). The fresh-buffer path is bounded by page provisioning ([#3709](https://github.com/lmmx/mibz2/issues/3709), [#3628](https://github.com/lmmx/mibz2/issues/3628)) and is not changed by `par_fused`. |
<!-- stages:end settle-summary -->

## What the stage does

On real text such as Wikidata JSON, four consecutive identical bytes are rare (only ~52 quartets per 900 KiB block on average), so more than four fifths of 8 KiB chunks contain no RLE1 run at all. How much settle costs depends dramatically on *when* it touches those bytes:

- **Fused L1-hot settlement (`10t_stream`, `PageSettlement::settle`):** every time [spelling](spelling.md) completes an ~8 KiB chunk (median 9,158 bytes), while those bytes still sit hot in private L1 data cache, `clmul_update_clean_rle1_avx2` scans 64 bytes per iteration with AVX2 quartet comparisons *while simultaneously folding those same 64 bytes into four PCLMULQDQ CRC-32 lanes*. On 84.6% of calls, no quartet is found and both RLE1 and CRC finish in a single L1 pass. Only when a quartet hits (15.1% of calls) does settle fall back to `find_runs`, run-length expansion, and `crc::update_with`.
- **Separate cold passes (`1t`, `decode_block_compact`):** on the single-thread calling path in v0.5.33, `decode_block_compact` finishes spelling the whole 900 KiB block first and then calls `finish` (`rle::unrle` followed by `crc::crc32`) as two separate sweeps over an L3-resident buffer. That single architectural gap makes `rle1` + `crc` the costliest pair of stages at one thread (**20.5% of all 1T cycles**), costing 2.03 G cycles together with `spelling` against 1.14 G cycles for fused `spell_settle` at ten threads.
- **Deferred length discovery (`10t_direct`, `interval_rle::edited_length`):** before direct placement can write straight into a worker's slice of a contiguous destination buffer, it needs the block's exact post-RLE1 length. `interval_rle::edited_length` computes that length directly from the chased tour pages and long-word quartet flags, and `Program::emit` then expands any rare runs inline and folds the CRC in 32 KiB L1-resident tiles.

<aside class="il-gloss" markdown>**Why 1T settle is the single largest machine-only gap in mibz2.** In `#3718`, `rle1` alone took 16.9% of single-thread i9 cycles (40.9% BE, IPC 1.26) and `crc` took another 3.6% (51.7% BE). Bringing the streaming workers' fused 8 KiB `spell_settle` path to single-thread `decode_block_compact` touches zero abstract counts—$m$, $N_{\text{steps}}$, and $n$ are completely unchanged—yet cuts spell + RLE1 + CRC cycles by roughly 44% (worth ~12–15% on single-thread decode).</aside>

## The mathematics

**Initial run-length decoding (RLE1).** Let $t \in \Sigma^n$ be the pre-RLE1 block recovered by BWT inversion. RLE1 parses $t$ greedily from left to right as a sequence of non-quartet literals and five-byte run frames $(x, x, x, x, k)$ where $x \in \Sigma$ and $k \in \{0, \dots, 255\}$ (standard encoders emit $k \le 251$, while bzip2 decoders must accept any byte $0 \le k \le 255$):

$$
\mathrm{unrle}\bigl(x, x, x, x, k\bigr) = x^{\,4 + k}.
$$

Notice that a five-byte frame with $k = 0$ actually *shrinks* the stream from 5 bytes to 4, whereas $k \ge 2$ expands it by $k - 1$ bytes (so on a 900 KiB block of all-zero quartets, `out_bytes` can expand well past $n$). Across the 233 Open Wikidata blocks, total pre-RLE1 bytes $n = 209{,}697{,}662$ expand slightly negatively to `out_bytes` $= 209{,}691{,}304$ because $k = 0$ quartets outnumber long runs.

**bzip2 CRC-32.** Unlike zlib/Ethernet's LSB-first reflected CRC-32, bzip2 computes an MSB-first (non-reflected) polynomial remainder over $\mathbb{F}_2[x]$ with the IEEE 802.3 generator polynomial

$$
\begin{aligned}
G(x) &= x^{32} + x^{26} + x^{23} + x^{22} + x^{16} + x^{12} + x^{11} \\
&\quad + x^{10} + x^8 + x^7 + x^5 + x^4 + x^2 + x + 1
\end{aligned}
$$

(`0x04C11DB7`). Interpreting the decoded message of $N$ bytes as a bit polynomial $M(x)$ of degree $< 8N$ (MSB first), with initial all-ones seed $I(x) = \sum_{j=0}^{31} x^j$ and final complement:

$$
\mathrm{CRC}_{\text{block}}(M) = \Bigl(\bigl(x^{32} M(x) + x^{8N} I(x)\bigr) \bmod G(x)\Bigr) \oplus I(x).
$$

Carry-less multiplication (`pclmulqdq` on x86-64, `pmull` on aarch64) exploits linearity over $\mathbb{F}_2[x]$ to fold four 128-bit lanes in parallel by multiplying each 64-byte stride by precomputed powers $x^{512} \bmod G(x)$ and $x^{576} \bmod G(x)$, reducing 64 bytes per iteration to 14 Skylake port-5 µops in the fused clean-RLE1+CRC loop (12 µops in standalone `clmul_update`). Across a multi-block stream with block CRCs $c_1, \dots, c_B$, bzip2 checks the stream CRC via left rotation by one bit:

$$
C_0 = 0, \qquad C_i = \mathrm{rotl}_{32}(C_{i-1}, 1) \oplus c_i.
$$

## Formal statements in Lean

[`research/lean-bwt/`](https://github.com/lmmx/mibz2/tree/master/research/lean-bwt) ([Proving what unsafe Rust takes on trust](../blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust.md)) proves exact recovery of the pre-RLE1 block $t$ (`invertBWT_bwt` and `tourReadout_bwt`) and fixes the byte count $n$ entering RLE1 (`spelledLength_bwt`). As documented in [`docs/journal/2026-12-19-lean-bwt-core.md`](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-lean-bwt-core.md), RLE1 decoding and CRC-32 compose strictly outside `LeanBwt/Inversion.lean` without altering any BWT theorem.

<!-- stages:begin settle-lean-table -->
| Declaration | Kind | Source | Role |
|---|---|---|---|
| [`LeanBwt.invertBWT_bwt`](https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.invertBWT_bwt) | `theorem` | [Inversion.lean:478](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L478) | Formal boundary: Lean proves recovery of the pre-RLE1 block `t`; RLE1 decoding and CRC-32 compose strictly outside it. |
| [`LeanBwt.spelledLength_bwt`](https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.spelledLength_bwt) | `theorem` | [Cost.lean:546](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L546) | Fixes the input byte count `n` entering RLE1 expansion. |
| [`LeanBwt.CertifiedInterior.triple_iff`](https://lmmx.github.io/mibz2/lean/LeanBwt/CertifiedInterior.html#LeanBwt.CertifiedInterior.triple_iff) | `theorem` | [CertifiedInterior.lean:52](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CertifiedInterior.lean#L52) | Prove that masking only certified equalities preserves every four-byte run test. |
| [`LeanBwt.AdditionalFacts.tail_bytes`](https://lmmx.github.io/mibz2/lean/LeanBwt/AdditionalFacts.html#LeanBwt.AdditionalFacts.tail_bytes) | `theorem` | [AdditionalFacts.lean:152](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/AdditionalFacts.lean#L152) | Combining two clean CRC remainders needs at most one extra complete vector. |
| [`LeanBwt.CertifiedInterior.reached`](https://lmmx.github.io/mibz2/lean/LeanBwt/CertifiedInterior.html#LeanBwt.CertifiedInterior.reached) | `def` | [CertifiedInterior.lean:77](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CertifiedInterior.lean#L77) | Count groups reached before the first four-byte run, excluding the prologue and retaining the readable lookahead byte. |
<!-- stages:end settle-lean-table -->

## Rust implementation

Fused 8 KiB settlement lives in `PageSettlement::settle` (`src/open/out_tail_tour.rs`) calling `clmul_update_clean_rle1_avx2` (`src/crc.rs`); standalone RLE1 and CRC live in `src/rle.rs` and `src/crc.rs`; deferred length calculation lives in `src/open/interval_rle.rs`.

<!-- stages:begin settle-rust-table -->
| Function | Source | Role |
|---|---|---|
| [`PageSettlement::settle`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L151) | [src/open/out_tail_tour.rs:151](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L151) | Fused 8 KiB L1-resident settlement trying single-pass clean-RLE1+CRC before falling back to expansion. |
| [`clmul_update_clean_rle1_avx2`](https://github.com/lmmx/mibz2/blob/master/src/crc.rs#L280) | [src/crc.rs:280](https://github.com/lmmx/mibz2/blob/master/src/crc.rs#L280) | AVX2 + PCLMULQDQ kernel folding 64 bytes per iteration into 4 CRC lanes while checking for 4-byte quartets. |
| [`rle::unrle_avx2_2load`](https://github.com/lmmx/mibz2/blob/master/src/rle.rs#L105) | [src/rle.rs:105](https://github.com/lmmx/mibz2/blob/master/src/rle.rs#L105) | Standalone 2-load AVX2 RLE1 expander used on the 1T calling-thread path and fallback blocks. |
| [`interval_rle::edited_length`](https://github.com/lmmx/mibz2/blob/master/src/open/interval_rle.rs#L387) | [src/open/interval_rle.rs:387](https://github.com/lmmx/mibz2/blob/master/src/open/interval_rle.rs#L387) | Computes exact post-RLE1 block length directly from tour pages and long-word flags for `10t_direct`. |
| [`crc::clmul_update`](https://github.com/lmmx/mibz2/blob/master/src/crc.rs#L136) | [src/crc.rs:136](https://github.com/lmmx/mibz2/blob/master/src/crc.rs#L136) | Standalone 4-lane PCLMULQDQ CRC-32 kernel (12.0 Skylake port-5 cycles per 64 B). |
| [`decode_block_compact`](https://github.com/lmmx/mibz2/blob/master/src/lib.rs#L630) | [src/lib.rs:630](https://github.com/lmmx/mibz2/blob/master/src/lib.rs#L630) | 1T calling-thread path that still calls `invert_runs` followed by separate `finish` (`rle::unrle` + `crc::crc32`). |
| [`interior::skip`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/interior.rs#L152) | [research/composition-probes/carried-facts/trials/interior.rs:152](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/interior.rs#L152) | Research overlay. Check that each skipped group and its surrounding bytes contain no quartet. |
| [`interior::audit_call`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/margins/audit.rs#L29) | [research/composition-probes/carried-facts/margins/audit.rs:29](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/margins/audit.rs#L29) | Untimed check. Compare each vector call against a scalar search on the original bytes and verify every skipped comparison group. |
<!-- stages:end settle-rust-table -->

## Cost decomposition

Across the 233 Open Wikidata blocks, `rle1` and `crc` show near-zero cross-block $R^2$ (`0.0002` and `0.0047`) for a purely statistical reason: every full Wikidata block has $n \approx 900{,}000$ (`CV = 0.000`), so there is no cross-block variance in the denominator for a linear regression to explain. Their *level* scales directly with $n$, and their *price per byte* is pure memory hierarchy: re-streaming a cold 900 KiB buffer from L3/DRAM at 1T takes 1.232 G cycles (`rle1` 1.014 G + `crc` 0.217 G), whereas folding them inside L1-hot 8 KiB tiles in `10t_stream` drops the combined cost of `spelling + rle1 + crc` from 2.032 G to 1.139 G cycles (−44%). Inside `m3`'s physical i9 settled-walk fit, each RLE1 quartet adds **31.7 ns** at 1T (`26.6 ns` at 10T).

<!-- stages:begin settle-cost-table -->
### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
|---|---:|---:|---:|---:|---|
| 1T `decode`: `rle1` | 1014.3 M (16.9%) | 1.53 | 1.26 | 0.38 | 37.3 / 5.8 / 16.1 / 40.9% |
| 1T `decode`: `crc` | 217.4 M (3.6%) | 0.49 | 1.90 | 0.04 | 47.2 / -0.1 / 1.1 / 51.7% |
| 1T `decode`: `rle1 + crc` | 1231.8 M (20.5%) | 2.02 | 1.37 | 0.42 | 39.0 / 4.8 / 13.4 / 42.8% |
| 10T stream (fused `spell_settle`) | 1138.7 M (22.4%) | 2.98 | 2.19 | 16.78 | 52.2 / 25.8 / 4.0 / 18.0% |
| 10T direct (`rle1 + crc`) | 324.7 M (4.5%) | 0.69 | 1.79 | 1.72 | 45.0 / 8.5 / 12.0 / 34.5% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | $R^2$ | RMSE / Int | Fitted slopes |
|---|---|---:|---|---|
| rle1 (VM 1T direct) (745.0 µs) | `out_bytes` | **0.0002** | 106.8 µs (14.3%) · -2058.8% | `out_bytes` 17.9 ns |
| crc (VM 1T direct) (89.1 µs) | `out_bytes` | **0.0047** | 4.5 µs (5.1%) · -3418.2% | `out_bytes` 3.48 ns |
| settled_walk (i9 1T min, #m3) (358.1 µs) | `m + long_spells + rle1_runs` | **0.9883** | 9.6 µs (2.7%) · +0.2% | `m` 2.11 ns, `long_spells` 15.7 ns, `rle1_runs` 31.7 ns |
| settled_walk (i9 10T min, #m3) (404.2 µs) | `m + long_spells + rle1_runs` | **0.9838** | 13.1 µs (3.2%) · +1.4% | `m` 2.58 ns, `long_spells` 14.1 ns, `rle1_runs` 26.6 ns |
<!-- stages:end settle-cost-table -->

### Inside the stage

<!-- stages:begin settle-substage-table -->
From `#3718` (comparing 1T separate `rle1` + `crc` against 10T fused `spell_settle`) and the 19 December settle/CRC screen across 22,406 `PageSettlement::settle` calls (233 Open Wikidata blocks, 209,786,291 bytes).

| Sub-stage / component | Count or share | Measured cost / mechanism |
|---|---|---|
| Fused clean path (`clmul_update_clean_rle1_avx2`, no quartet found) | 18,963 of 22,406 calls (84.6% of calls and bytes) | 48 insns / 50 uOps / 14.0 Skylake port-5 cycles per 64 B (~4.6 B/cyc); 12.6 GB/s overall on VM |
| Quartet hit fallback (`find_runs` + RLE1 expansion + `update_with`) | 3,392 of 22,406 calls (15.1% of calls, 15.3% of bytes); 12,026 RLE1 runs total | Re-folds 37.6% of hit-call bytes already processed before the hit; 31.7 ns/rle1_run on i9 `m3` |
| Seam & short calls (<129 B or quartet across chunk boundary) | 21 seam calls + 30 short calls (0.23% of calls) | Handled safely by scalar/fallback path |
| 1T separate vs 10T streaming fused gap (`#3718`) | 1T separate: `rle1` 1.014 G cyc (16.9%) + `crc` 0.217 G cyc (3.6%) = 1.232 G cyc (+ `spelling` 0.800 G = 2.032 G) | 10T stream fused `spell_settle`: 1.139 G cyc combined (−44% cycles vs 1T separate; ~12–15% 1T whole-decode gap) |
<!-- stages:end settle-substage-table -->

## Permutation atlas role

**Atlas role: None.** No permutation appears in RLE1 expansion or CRC-32. Settle is a strictly linear streaming pass over the decoded output bytes—which is why keeping it fused inside L1 cache right behind [spelling](spelling.md) is the dominant machine lever.

## Levers tried

The 2-load AVX2 RLE1 expander (`unrle_avx2_2load`) and L1-hot fused `PageSettlement::settle` are kept. The 19 December settle/CRC screen confirmed that the fused fold loop already has zero spills, zero partial STLF, and zero reloaded state, running at Skylake's 14-µop port-5 floor (~4.6 B/cycle). Two clean per-call wins—replacing the 64 B table finish with CLMUL reduction (`V2`, −9.5%) and reusing the pre-hit CRC prefix on quartet hits (`V6`, −11.5%)—were killed only because settle's fused CPU share is so small (~3.9%) that they project to just ~0.45% of whole decode.

<!-- stages:begin settle-levers-table -->
| Lever | Status | Change | Measured outcome | Record |
|---|---|---|---|---|
| 2-load AVX2 RLE1 expander (`unrle_avx2_2load`) | **Kept** | Halves vector loads to spot 4-byte quartets and expands runs inline without libc `memset` calls. | Nearly halved standalone RLE1 stage time; −7% on ordinary text. | [Leaner run-length expander](../blog/2026-11-30-leaner-run-length-expander.md) |
| Fused L1-hot clean-RLE1 + PCLMULQDQ CRC (`PageSettlement::settle`) | **Kept** | Checks for RLE1 quartets while folding CRC on 8 KiB pages hot in L1 straight after spelling (84.6% hit clean path). | Drops spell+RLE1+CRC from 2.03 G cyc (1T separate) to 1.14 G cyc (10T stream, −44%); settle is ~3.9% of decode CPU. | [Settle/CRC hot-loop journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-settle-crc.md) |
| CLMUL finish + hit-prefix CRC reuse (V2 / V6) | **Killed** | Replaced 64 B table finish with CLMUL reduction (saving ~70 ns/call) and reused pre-hit CRC prefix (saving ~104 ns/hit). | −9.5% (V2) and −11.5% (V6) on settle in both builds, but only ~0.45% of whole decode (<1.0% i9 noise floor). | [Settle/CRC hot-loop journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-settle-crc.md) |
| 256-bit `VPCLMULQDQ` (V5) | **Killed** | Halved port-5 work per 64 B (14→~6 uOps) using YMM `vpclmulqdq`. | −21.4% on settle (−9–11% on 64 KiB plain CRC), but unavailable on i9-10900K (Comet Lake lacks VPCLMULQDQ). | [Settle/CRC hot-loop journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-settle-crc.md) |
| 256-bit `vpshufb` inside fused loop (V1) and 8-slot AVX2 CRC ring | **Killed** | Attempted to cut byte-reversal port-5 uOps inside CRC folding. | V1 −1.2–1.5% (noise); 8-slot ring hit 1.0025x on i9 1T (`frontier/dead-ends.tsv`). | [Settle/CRC hot-loop journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-settle-crc.md) |
| Standalone single-pass RLE1+CRC & `unrle_in_place` up-shift elision | **Killed** | Tried fusing standalone RLE1+CRC on L3-warm blocks or avoiding in-place shift. | Single-pass missed 35% 1W gate; out-of-place/late up-shift ran 0.994x–1.061x. | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Certified word interiors | **Stopped** | R1 certifies clean LONG words at seal and omits comparisons on aligned groups. CRC still covers every vector. | Of 1,658,882 ideal groups, 1,222,365 reached the filter. Held workers regressed 5.13% and 6.39%. Marker production and filter dispatch both cost time. | [Interior comparison](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c10--r1-settle-clean-word-interiors) |
| Carry a committed table tail | **Stopped** | R4 pairs clean CRC calls without changing the RLE1 commitment point. Leave just the table bytes for the next update. | 8,404 eligible pairs leave 4,223 extra vector folds. At measured table prices the modeled ten-thread wall saving is 0.017 ms. | [Handoff screen](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs) |
<!-- stages:end settle-levers-table -->

## External primitive catalogue

<!-- stages:begin settle-catalogue-table -->
Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `c7772c120512`). Full catalogue: [`primitive-catalogue.json`](https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json).

| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |
|---|---|---|---:|---:|---:|---|
| `b2i_bmi1` (`simdjson_bitmask_to_index_tzcnt`) | `bmi1_tzcnt_blsr` | simdjson (Apache-2.0) | 26.265 (6.22) | 26.505 (6.27) | 44.893× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `b2i_ref` (`simdjson_bitmask_to_index_tzcnt`) | `scalar_ref` | simdjson (Apache-2.0) | 35.694 (8.45) | 32.918 (7.79) | 61.014× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp8_ref` (`dp_stream_compact_vpshufb_u8`) | `scalar_ref` | data-parallel / Lemire (public literature) | 0.763 (11.56) | 0.797 (12.06) | 2.142× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `cmp8_ssse3` (`dp_stream_compact_vpshufb_u8`) | `ssse3_pshufb_lut` | data-parallel / Lemire (public literature) | 0.175 (2.64) | 0.180 (2.73) | 0.489× (`psum_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `count0_avx2` (`avx2_vpsadbw_byte_hist_reduce`) | `avx2_popcnt` | AVX2 idiom (clean-room idiom) | 0.050 (10.40) | 0.050 (10.40) | 0.142× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `count0_ref` (`avx2_vpsadbw_byte_hist_reduce`) | `scalar_ref` | AVX2 idiom (clean-room idiom) | 0.117 (24.45) | 0.116 (24.35) | 0.333× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `crc_pclmul` (`avx2_pclmul_crc32_barrett`) | `pclmulqdq_sse4.1` | Intel CLMUL 2009 (public literature) | 0.062 (13.09) | 0.063 (13.21) | 0.036× (`crc_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `crc_ref` (`avx2_pclmul_crc32_barrett`) | `scalar_ref` | Intel CLMUL 2009 (public literature) | 1.743 (365.53) | 1.734 (363.69) | 1.000× (`crc_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `nib_avx2` (`simdjson_nibble_vpshufb_classify`) | `avx2_vpshufb` | simdjson (Apache-2.0) | 0.062 (13.12) | 0.062 (12.94) | 0.178× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `nib_ref` (`simdjson_nibble_vpshufb_classify`) | `scalar_ref` | simdjson (Apache-2.0) | 0.403 (84.55) | 0.403 (84.47) | 1.152× (`mtf_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pxor_clmul` (`simdjson_prefix_xor_clmul`) | `pclmulqdq_sse2` | simdjson (Apache-2.0) | 0.273 (0.07) | 0.280 (0.07) | 0.468× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `pxor_ref` (`simdjson_prefix_xor_clmul`) | `scalar_ref` | simdjson (Apache-2.0) | 0.585 (0.14) | 0.586 (0.14) | 1.000× (`pxor_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `repeat_ref` (`libdeflate_pshufb_repeat_copy`) | `scalar_ref` | libdeflate (MIT) | 2.458 (515.33) | 2.270 (476.03) | 1.409× (`crc_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `repeat_ssse3` (`libdeflate_pshufb_repeat_copy`) | `ssse3_pshufb` | libdeflate (MIT) | 0.025 (5.27) | 0.025 (5.25) | 0.014× (`crc_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `rle1_avx2` (`avx2_rle1_quartet_scan`) | `avx2_bmi1` | AVX2 idiom / repo (clean-room idiom) | 0.529 (110.91) | 0.537 (112.71) | 0.303× (`crc_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `rle1_ref` (`avx2_rle1_quartet_scan`) | `scalar_ref` | AVX2 idiom / repo (clean-room idiom) | 0.952 (199.55) | 0.944 (197.94) | 0.546× (`crc_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `wildcopy_avx2` (`zstd_wildcopy_16_32`) | `avx2_wildcopy32` | zstd (BSD-3-Clause) | 0.059 (12.48) | 0.061 (12.77) | 0.034× (`crc_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `wildcopy_ref` (`zstd_wildcopy_16_32`) | `scalar_slice_copy` | zstd (BSD-3-Clause) | 0.057 (11.87) | 0.058 (12.10) | 0.033× (`crc_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
<!-- stages:end settle-catalogue-table -->

## Open questions

1. **Porting fused `spell_settle` to single-thread `decode_block_compact` (Rank 2 in [#3759](https://github.com/lmmx/mibz2/pull/3759)).** This is the single largest pure-machine 1T gain visible in the `#3718` stage counters (~0.9 G cycles) and touches no abstract algorithm or parallel path: the `#3759` planner predicts **−169 ms (−15.1%, 0.75 → 0.88 GB/s)** (`0.8502×`, matching `m3`-anchored `0.8473×` within `0.29 pp`).
2. **256-bit `VPCLMULQDQ` on newer CPUs.** Arm `V5` cut fused settle time by 21.4% (and plain 64 KiB CRC by 9–11%) by halving port-5 work per 64 bytes from 14 to ~6 µops. The i9-10900K (Comet Lake) lacks `VPCLMULQDQ`, so it was excluded for the i9 target, but runtime dispatch for Ice Lake / Zen 4+ hosts remains an easy portable follow-on.
3. **Composable RLE1/CRC summaries on repeated words.** An open encounter conjecture (`2026-12-02-adaptive-assemblage`) asks whether repeated long words on the flat tape can carry precomputed CRC and RLE1 boundary summaries that compose algebraically across spelling, avoiding re-folding the same long bytes on repetitive inputs.

---

Previous: [7. Spelling return words](spelling.md) · Back to [Decoder stages](index.md)
