# Round 2 Projected Ideas: Compute, Front End, First-Touch, and Exact Deliverables

*Research-only ideation session (Round 2), 18 December 2026. No `src/` changes, no production gates,
no release work. Builds directly on what Round 1
([`2026-12-18-neon-projected-ideas.md`](2026-12-18-neon-projected-ideas.md)) and the parallel
session's list (`docs/journal/2026-12-18-projected-ideas/README.md`, PR #3661) established.*

## 1. Compute Projector (`research/projectors/src/compute.rs`) and Validation

Round 1 showed that memory shaping alone rarely clears the 8.5% branch-alignment bar because most
of the walk's fixed per-byte cost is compute (~100 µs of ~131 µs/block) and single- to six-core
execution is issue-rate bound rather than cache-miss bound. Before generating Round 2 ideas, we
added a generic, `mibz2`-free compute projector (`projectors compute`) in
[`research/projectors/src/compute.rs`](../../research/projectors/src/compute.rs).

### Model
- Reads instruction counts from `meta instructions` / `meta stage_insns` (Lackey or Cachegrind) or
  CLI overrides (`--stage-insns`, `--insns-per-rec`, `--scale-insns`), honouring `--only`,
  `--drop-stage`, and `--thin-stage`.
- Per stage: computes `t_issue_us = insns / (ipc × ghz)`, AGU port floor `t_port_us`, latency-replay
  `t_mem_us`, `t_max_us = max(t_issue_us, t_mem_us)`, and dominant bound (`compute` / `mem` / `port`).
- Whole log: reports optimistic full-overlap `t_whole_max_us`, zero-overlap ceiling `t_upper_us`,
  and disjoint-phase sequential `t_phase_sum_us` (merging interleaved stages whose active record
  intervals overlap by >50% of the shorter stage so memory-bound `chase+page` and compute-bound
  `spell+long+evac+settle` are summed sequentially without double-counting interleaved streams).

### Validation
1. **Instruction counts vs Cachegrind `Ir`:** on single-block whole-worker trace `block85.bz2`
   (decoded twice with one warm `Scratch`), Cachegrind `Ir` = `23,705,049` vs Lackey `I` =
   `23,707,293` (**+0.0095%**).
2. **Walk timing vs Step 4 VM measurements (`research/distillate/results/walktime-vm.tsv`, 233 Open
   blocks):** Step 4's uniform 4.0-IPC whole-log `max(t_mem, t_ins)` under-predicted the VM walk by
   `1.300×` (233-block mean `275.7 µs` predicted vs `354.6 µs` measured; block 85: `242.0` vs
   `310.6 µs`). Separating memory-bound `chase+page` from compute-bound `spell+long+evac+settle`
   via `t_phase_sum_us` at 4.0 IPC yields a 233-block mean **`measured / predicted = 1.028`**
   (range `0.85–1.26`, zero fitted parameters); on block 85 at 3.0 IPC, `t_phase_sum_us = 326.7 µs`
   vs `310.6 µs` measured (`0.951×`).
3. **Whole-worker compute vs memory crossover on i9 (`master-81..99.dstl`, warm `--passes 2`, 3.5 IPC):**
   - `1W`: `t_issue = 590.8 µs` vs `t_mem = 368.1 µs` (**compute-bound**).
   - `6W`: `t_issue = 590.8 µs` vs `t_mem = 501.3 µs` (**still compute-bound**).
   - `7W`: `t_issue = 590.8 µs` vs `t_mem = 611.6 µs` (**crosses over to memory-bound**).
   - `10W`: `t_issue = 590.8 µs` vs `t_mem = 911.5 µs` (**L3-spill memory-bound**).

### Hot-Path Instruction & Spill Audit (Block 85, Cachegrind `Ir` + `objdump -d`)

One full Open decode of block 85 executes `~11.55M Ir` (worker `10.13M` + Huffman scan `1.37M`):

| Stage / Function | `Ir` per decode | Share | Code size | `insns` | `%rsp` ld / st | `ymm` / `vzu` | Calls |
|---|---:|---:|---:|---:|---:|---:|---:|
| Endpoint induction (`induced_out_scratch_flat_with::<Narrow>`) | 2,685,112 | **23.2%** | 14,353 B | 3,060 | 461 / 171 | 0 / 0 | 132 |
| Walk spelling + evac (`spell_direct_no_settle` + `spell_evac`) | 1,856,067 | **16.1%** | 4,856 B | 1,126 | 138 / 33 | 0 / 0 | 52 |
| MTF / RLE2 front (`runs::front_avx2`) | 1,779,764 | **15.4%** | 4,032 B | 806 | 51 / 38 | 256 / 4 | 5 |
| Construction Pass 1 (`process_chunk_slot8_avx2` + `take_thick`) | 1,713,634 | **14.8%** | 464 B | 111 | 23 / 11 | 6 / 3 | 2 |
| Huffman scan (`decode_runs_bmi2` + `fill_lut` + `read_item`) | 1,369,329 | **11.9%** | 15,585 B | 3,354 | 791 / 302 | 0 / 0 | 82 |
| Walk chase (`run_out_u16_v2_fast`) | 855,449 | **7.4%** | 2,738 B | 521 | 57 / 96 | 0 / 0 | 9 |
| RLE1 + CRC (`unrle_avx2_2load` + `clmul_update`) | 843,033 | **7.3%** | 931 B | 246 | 8 / 6 | 26 / 4 | 4 |
| Zero-fill (`__memset_avx2_unaligned_erms` in `decode_block`) | 633,357 | **5.5%** | — | — | — | — | — |
| Wiring (`wire_fwd_edges`) | 360,498 | **3.1%** | 2,104 B | 451 | 67 / 42 | 0 / 0 | 9 |

Three immediate structural discoveries drove our Round 2 list:
1. **`induced_out_scratch_flat_with` is the #1 compute sink (23.2% Ir)** — safe-Rust `FlatSlice::put`
   does two bounds-checked 16-byte loads and stores to scratch RAM per step, even though **60.0%**
   (`988,409 / 1,647,746`) of concatenations across all 233 Open blocks are `≤ 7` bytes!
2. **Single-threaded Huffman scanning is an Amdahl wall at 10 cores:** `1.37M Ir/block × 431 blocks
   = 590M Ir` (~40.1 ms floor at 3.0 IPC / 4.9 GHz on the i9-10900K; `111.64 ms` measured on VM),
   sitting directly under the shipped 49.8 ms 10T decode.
3. **`out_tail_tour::spell_direct_no_settle` is still 100% scalar (`ymm = 0`)** despite
   `Program::spell` already demonstrating auto-vectorized 16-code literal masking, and
   `decode_runs_bmi2` is `15.6 KB` (48% of L1i) with 1,093 stack accesses from inlined slow paths.

## 2. Overlap Check with Round 1 and PR #3661 (`docs/journal/2026-12-18-projected-ideas/`)

Before ranking, we read both Round 1 (`A1–A10`, `B1–B8`, `C1–C8`) and the parallel session's 21-idea
list (`a1–a9`, `b1–b6`, `c1–c6` in PR #3661). None of those ideas are rescreened here. Where a
Round 2 idea touches an adjacent surface, the relationship is named explicitly:
- **R2-A4** (zero-`memset` uninit `out`/`edges`) overlaps PR #3661 `a8`/`b6` on the construction fill
  target, re-evaluated strictly on its `Ir` compute share (3.6% warm) and PR #3501's 1.006× null
  result — and killed for full decode.
- **R2-C3** (exact `Program`/`links` post-RLE1 newline index & random-access `slice_lines`) directly
  solves the RLE1 `0x0A` count-byte bug that killed PR #3661 `c6` (37/431 wrong blocks → **0/431**).
- **R2-C4** and **R2-C5** (fused 8 KiB L1-tile streaming SHA-256 and JSON entity-ID projection with
  cross-block seam carry) instantiate PR #3661 `c1` / Round 1 `C4`'s generic worker-consumer concept
  as concrete, byte-exact, full-CRC deliverables verified end-to-end against `libbzip2`.
- **R2-C1** (exact Program-tape NDJSON record extractor) tests PR #3661 `c3` / Round 1 `C1` end-to-end
  with real RLE1, non-wrap, and cross-block seam verification — and kills it honestly (`0.899×`).
- Of the 22 new ideas below, **17 of 22 (77%) originate outside `frontier/dead-ends.tsv`**; all 22
  name their closest dead end and exact difference.

## 3. Screening Table (22 Fresh Round 2 Ideas)

*Honest units throughout: wall-time ratios (`< 1.00×` faster) are measured or projected against the
shipped baseline producing the **exact same answer**. No "GB/s equivalent" is reported for any
deliverable that does not materialize the decoded bytes; what the caller actually receives (and
whether bzip2 CRC-32 is verified) is stated explicitly. Resolution bar: **8.5%** (branch-alignment
noise floor). L3-contention-dependent projections remain provisional until `bench-distillate-i9`
returns the i9 latency-vs-cores curve.*

| Idea | Lane | Closest past attempt / dead end | What's new (and how it differs) | Memory change | Compute effect | Screen | Projected effect (honest units) | Confidence | Keep or kill |
|---|---|---|---|---|---|---|---|---|---|
| **R2-A1** 16-code branchless SIMD literal-mask speller + zero-evac tail margin in `out_tail_tour::spell_direct` | a | Row 174 (`deferred-tour-writer-cost`, tested scalar/tile edits ON `Program::spell`, never ported its 16-code loop to `out_tail_tour`) | Ports branchless 16-code `vpackuswb`+`vpmovmskb` literal fast path to shipped scalar `spell_direct_no_settle` (`ymm=0`) and removes `spell_evac` (3.7% Ir) via tail slack | Dictionary reads in `spell` ~3–5× fewer; `evac` stage dropped; walk `t_mem` 1W `295→262 µs` (-11.1%), 10W `311→278 µs` (-10.4%) | Walk `t_issue` `207.3→125.4 µs` (-39.5%); compiled `kernel_r2_a1_spell_avx2` 80 insns, 1/1 `%rsp` ld/st, 0 calls (vs 513 insns, 76/19); micro-bench: branched `if mask==0` **+78.2% slower**, branchless **-24.0%** on bursty literals (**+39.7%** on i.i.d.) | run, measured (asm + micro-bench) | Walk `-16..18%` (`phases` 1W `319→262 µs`, 10W `331→278 µs`), but Row 174 real-stream parity (`Q::spell` vs `spell_codes_until_long`) + zero-evac nets **~5–6% whole decode** (under 8.5% standalone; stacks in A1+A2+A10) | high | **kill** (standalone <8.5%; bundle with A2+A10) |
| **R2-A2** In-register `u64` inline `≤ 7 B` words + hoisted bounds + direct-`u16` `Narrow` links in `induced_out_scratch_flat` | a | Row 169 (`endpoint-direct-tie`, safe Narrow/Wide tie-break) & Row 155 (`open-strict-phase-loop`); **outside dead-ends** | Stores all `≤ 7 B` intermediate elimination words inline in a `u64` node field (shift+OR, zero `FlatSlice` RAM touches) and replaces packed-`u32` `Narrow` RMW links with direct `u16` fields | Eliminates **60.0%** (`988,409 / 1,647,746`) of `FlatSlice::put` scratch-tape loads & stores on 233 Open blocks; zero extra RSS (`out` tail already allocated) | Induction is **23.2% of decode Ir**; compiled `kernel_r2_a2_elim_u64_inline` = 252 insns, 32/17 `%rsp`, 2 cold calls (vs 3,060 insns, 461/171 `%rsp`, 132 calls); worker `t_issue` **-12.0%** (`590.8→519.9 µs`); stacks with A1+A10 to **-40.5%** (`351.5 µs`) | run, measured (431-blk census + asm) | **1W–6W whole worker `-12.0%` wall (`0.88×`)** directly (compute-bound); 10W neutral (`0%`) until L3 spill is relieved, then full `-12%` applies (`-23%` 6W / `-40.5%` compute in A1+A2+A10 combo) | high | **keep (Top #1)** |
| **R2-A3** Direct-`u16` `Narrow` links alone (without `u64`-inline words) | a | Row 169 (`endpoint-direct-tie`, kept packed `u32` `Narrow`); **outside dead-ends** | Replaces `(prev \| next<<16)` RMW masking in `endpoint.rs` (`6.4% Ir`) with plain `u16` fields (`movzwl`/`movw`, same 8 B/node) | Identical working set and cache lines | Cuts ~40–50% of `endpoint.rs` link ALU (~2.5–3.2% of total decode Ir); zero spills | measured (asm) | **~2–3% whole decode** (well under 8.5% bar standalone) | high | **kill** (fold into R2-A2) |
| **R2-A4** Zero-`memset` uninitialized `out` + `edges` (`MaybeUninit`) for full decode | a | PR #3501 (uninitialised output, `1.006×` i9); overlaps PR #3661 `a8`/`b6` | Re-prices `decode_block`'s `__memset_avx2_unaligned_erms` (`5.5% Ir` in cold `kernel_trace`, `~3.6%` per decode) in compute + ERMS bandwidth terms | Removes ~900 KiB zero-fill stores on fresh `out` (`rep stosb` ERMS); same lines written moments later by `outq`/`spell` | `-3.6% Ir` (~15 µs warm ERMS at 60 GB/s = ~2% of a block); PR #3501 already measured `1.006×` null on i9 | measured (Callgrind + prior i9) | **~0–2% full decode** (below 8.5% bar; only pays off at 10W when combined with consumer delivery `b6`/`c1`) | high | **kill** |
| **R2-A5** `LIMIT` Pareto sweep (`LIMIT ∈ {4, 8, 12, 16, 24, 32, 48}`) under joint compute + memory model | a | Row 138 (`residual-elimination-margin-price`, tested `LIMIT 1→0` only) | Sweeps full `LIMIT` frontier on 20 Open blocks measuring exact `(m, ns, steps, dict, longB)` and projecting joint compute + memory at 1W and 10W | `LIMIT=8`: `m` `-23.4%` (`346 KiB`, still >256 KiB L2), `longB` `2.04×`; `LIMIT=24`: `m` `+17.0%` (`528 KiB`), `longB` `-35%`; `LIMIT=32`: `m` `+28.2%` (`579 KiB`) | `LIMIT=8`: `steps` `+66.9%` → worker `t_issue` `+4.5%` (`590.8→617.4 µs`); `LIMIT=24`: `steps` `-26.5%` offsets `+17%` walk Ir → net `t_issue` `-1.0%` (`584.9 µs`) | run, measured (20-blk sweep) | **`LIMIT=16` is already on the Pareto knee**: `LIMIT=8` 1W `+4.5%` / 10W `-2.6%`; `LIMIT=24` 1W `-1.0%` / 10W `0%` (more L3 spill) | high | **kill** |
| **R2-A6** Un-capped `(byte, u32 len)` run stream + AVX-512VBMI `vpermb` 256 B in-register MTF | a | Rows 30 & 101 (explicitly left AVX-512 `vpermb` open); Row 58/57 (`mtf-fold`) | Removes `CAP=127` run splitting/re-stitching and holds 0..255 MTF state in 4 `zmm` registers with 1-insn `vpermb` for `s < 64` | `CAP=127` splits are only **7.23%** (`1.18M / 16.33M`) of records; `zmm` eliminates 224 B stack `AlignedRows` | Compiled `kernel_r2_a6_mtf_avx512_vpermb` (`icelake-client`): **71 insns, 20 `zmm`, 12 `vpermb`, 0 hot spills** (vs 806 insns AVX2); cuts MTF (15.4% Ir) ~35–45% (~5–7% decode), `CAP=127` ~1.1% | measured (431-blk census + asm) | **Unavailable on i9-10900K** (no AVX-512); even on Zen 4 / Ice Lake, ~5–7% standalone (<8.5% bar) | high | **kill** (for i9; note for Zen 4+) |
| **R2-A7** Out-of-line `#[cold]` slow path + split `multi`/`single` in `decode_runs_bmi2` | a | Row 164 (`budgeted-multilane-entropy`), Row 171/172; **outside dead-ends** | Fixes `15,585 B` (48% L1i) bloat and `791/302` `%rsp` ld/st in shipped `decode_runs_bmi2` by outlining `slow_call!` and splitting `multi`/`single` loops | Shrinks L1i footprint ~15× (`3,354→217` insns); unchanged data cache traffic | Compiled `kernel_r2_a7_huff_outlined`: **217 insns, 11/8 `%rsp` ld/st** (57× fewer stack ops); however, Huffman is 11.9% of total Ir and most spills sit on cold slow paths (~2–4% net decode) | measured (asm) | **~2–4% whole decode** (nice L1i cleanup, below 8.5% bar standalone) | medium-high | **kill** |
| **R2-A8** Direct `u8` `SymBuf` streaming 64-symbol register-mask MTF front (no `lit`/`one` heap bitmaps) | a | Row 140 (`run-record-handoff`), Row 141 (`run-streak-swar-parse`); **outside dead-ends** | Consumes 64 `u8` symbols via 2 `ymm` loads directly into register `(l64, o64)` masks and MTF without writing/re-reading `f.lit` and `f.one` (~25 KiB) | Removes ~25 KiB `lit`/`one` writes+reads (already 100% L1d-hot) | Compiled `kernel_r2_a8_stream_u8_front`: **146 insns, 2/1 `%rsp`, 13 `ymm`, 1 `vzu`**; real VM micro-bench (104k syms, exact): `170.5→167.2 µs` (**-1.9%** on MTF = **-0.3% full decode**) because 2-cycle `(f0, f1)` MTF latency chain dominates | measured (asm + micro-bench) | **-0.3% whole decode** (`0.997×`) — MTF is serial-chain bound, not bitmap-load bound | high | **kill** |
| **R2-A9** Intra-block speculative self-synchronizing parallel Huffman decode (Klein–Wiseman / `pugz` style) | a | Row 164 (`budgeted-multilane-entropy`), Row 172 (2-lane across blocks); **outside dead-ends** | Attempts 2-way mid-block Huffman decode inside a single block by guessing selector & bit offset and converging | None (extra speculative reads) | Measured on 10 Wikidata blocks: mean `2,082` 50-sym groups, **718 selector switches/block** (mean run **2.90 groups = 145 symbols**; longest run **1.84–3.45%** of block) — table changes before sync can converge | measured (10-blk header parse) | **Impossible** on bzip2 (selector switches every ~145 syms at symbol-count boundaries) | high | **kill** |
| **R2-A10** Early-32-KiB-gated L1d-batched MTF+OutQ16 fold (fixing Row 57's late-refusal guard regression) | a | Row 57 (`mtf-fold-batch-measure`: won **-7.76% JCC-32B** on Wikidata, killed solely by `text` +35.8% late refusal & `runs` swap) | Gates MTF+OutQ16 fusion on thick-row fraction (`w > 16`) over just the **first 32 KiB of rows** (3.5% of a block) before allocating `OutQ16`, plus fixes `runs` A9 swap | Eliminates `runs.runs` write+reload (`~220 KiB` L2 traffic); `t_mem` 1W `368→346 µs` (-5.9%), 10W `912→875 µs` (-4.0%) | Measured on all 383 `takes_runs` Wikidata blocks: `thr ∈ [0.35, 0.45]` gives **`TP=233, FN=0, FP=0, TN=150` (100.0% exact separation!)**; Row 57 proved 0 `vzeroupper` and `-7.76%` JCC-32B worker CPU (`A5+A6a -28.1%`); compute projector `t_issue` **-17.2%** (`590.8→489.2 µs`) | run, measured (431-blk gate + prior Row 57) | **-7.8..10% worker CPU on Wikidata** with **<1% overhead on non-Open (`text`)**; stacks cleanly with R2-A2 (`-23%` 6W wall in A1+A2+A10) | high | **keep** (strong runner-up; stacks with #1) |
| **R2-A11** Skip `unrle_avx2_2load` on quartet-free blocks/tiles using `rle_meta` certificate | a | Row 151 (`forward-fibre-summaries`), PR #3661 `a1`; **outside dead-ends** | Uses `rle_meta` (already computed in `out_scratch_flat`) to bypass RLE1 quartet scanning on blocks/tiles certified quartet-free | Saves L1d read pass on `86.3%` (`22,293 / 25,828`) of 8 KiB tiles (`45.5%` of blocks) | `unrle_avx2_2load` is only 3.5% of total Ir; walk `t_issue` `207.3→182.7 µs` (-11.9% walk = **-2.0% whole decode**); walk `t_mem` unchanged | run, measured (431-blk tile census) | **~2.0% whole decode** (well under 8.5% bar) | high | **kill** |
| **R2-B1** Intra-block parallel spelling & RLE1/CRC across Open's anchored segments (with `crc32_combine`) | b | Row 131 (`in-block-cut-glue-species`), Row 167 (`grammar-cut-emission`); **outside dead-ends** | Uses idle workers at stream tail to spell + RLE1 + CRC Open's already-anchored `N=8` segments in parallel, combining CRCs via GF(2) | Shares `slots`/`widths`/`long` read-only across cores; splits `out` writes by segment | Simulated 10W schedule on real 431-block Wikidata times: ideal `48.7 ms` vs makespan `50.2 ms` — **tail straggler overhead is only 3.05%** | measured (431-blk 10W sim) | **≤ 3.0% on 431-block stream** (only helps 1–4 block latency niche) | high | **kill** |
| **R2-B2** Pipelined chunk-strided AVX2 48-bit magic-header block splitting (parallel Huffman scanning across all 10 workers) | b | Row 139 (`pooled-division-equal-cores-i9`: lost `1.138×` due to unoverlapped pre-pass + 1.50× RSS) | Each worker scans its own 1.2 MB compressed slice with a 2-nibble `vpshufb` 8-shift magic filter (`0x314159265359`), then decodes Huffman+MTF+Open locally (zero pre-pass, zero cross-core `SymBuf` handoff!) | Eliminates cross-core `SymBuf` (`~25 MB` total) L3/DRAM transfer between scanner and workers; compressed input is only `11.85 MB` | Single-thread `Scanner::next` on 431 blocks = **`111.64 ms` VM** (`590M Ir` = **`~40.1 ms` serial floor on i9** vs `49.8 ms` 10T decode!); compiled AVX2 magic scanner finds all 431 blocks in **`1.302 ms` on 1 core (9.11 GB/s compressed; ~0.13 ms across 10W!)** | measured (VM scan + AVX2 magic bench) | **Removes the ~40 ms serial front-end wall on 10 cores** (front-end span `~40 ms → ~4.5 ms`); standalone gain modest until worker mem/compute drops, **mandatory enabler** for any path past ~5 GB/s | high | **keep (Top #2)** |
| **R2-B3** 2 MiB `MADV_HUGEPAGE` worker arenas (`edges` + `links` + `out`) to eliminate DTLB misses | b | Row 50 (`glibc hugetlb=1 THP`: 1W `1.0044×` null, RSS `+1.9%` breach), Row 166 (`prefault`) | Targets L1 DTLB overflow on `links` (`232/233` Open blocks >256 KiB L1 DTLB, 38.9% random L1 DTLB miss prob) and checks 10W STLB behavior | STLB on i9-10900K is **private per core** (`1,536 × 4 KiB = 6 MiB/core > 1.75 MiB/worker`), so 10W has **0% STLB overflow**; only 7-cycle L1 DTLB penalty remains | Walk `t_mem` with `-7 cyc` L3 (`65→58 cyc`): `295→273.5 µs` (-7.3% walk mem, `-5.3%` walk phases = **~1.5% decode**); Row 50 already null + breaches RSS law | run, measured (233-blk census) | **~1.5% whole decode** (well under 8.5% bar; RSS breach confirmed in Row 50) | high | **kill** |
| **R2-B4** Persistent cross-stream `DecodeSession` worker pool & warm `Scratch` reuse | b | Row 142 (`pooled-buffer-affinity-i9`), Row 166 (`prefault`); **outside dead-ends** | Keeps threads and worker `Scratch` warm across back-to-back `decode_parallel` calls, avoiding thread spawn + `mmap`/`munmap` TLB shootdowns | Eliminates per-call ~20 MiB `Scratch` fault/unmap churn | Measured `decode_parallel(4T)` on `wikidata.bz2`: run 1 `257.6 ms`, run 2 `259.5 ms`, run 3 `252.7 ms` (**~2% delta** on a 210 MB stream) | measured (VM) | **~1–2% on 210 MB streams** (only worthwhile for many tiny `<5 MB` files) | high | **kill** |
| **R2-B5** Shrink inflight output queue depth (`4n = 40 → n+2 = 12`) to keep recycled output buffers L3-resident | b | Row 142 (`pooled-buffer-affinity-i9`), Row 144 (`staggered-phase-pool`); **outside dead-ends** | Caps inflight output buffers to `10.8 MiB` (`< 20 MiB` L3) instead of `36 MiB` (`40 × 900 KiB`) via backpressured ordered drain | Shrinks live output-buffer footprint `36 → 10.8 MiB` | Simulated ordered drain on real 431-block Wikidata Open/Fallback times at 10W: `Q=12` causes **`+41.31%` makespan regression** (`50.24→70.99 ms`) from head-of-line stalls behind slow Fallback blocks (`Q=16`: `+15.68%`; `Q=20`: `+7.21%`) | measured (431-blk 10W sim) | **`1.41×` slower at `Q=12`** (`1.07×` slower even at `Q=20`) — HoL stalls overwhelm L3 savings | high | **kill** |
| **R2-C1** Exact RLE1-aware + seam-safe NDJSON record extractor (`filter_lines`) directly on `Program` tape | c | Row 157 (`delimiter returns`), PR #3661 `c3`/`c5`, Round 1 `C1`; **outside dead-ends** (first verified exact impl) | Uses `Program`'s post-RLE1 dictionary + selective line spelling + cross-block seam carry; returns exact matching NDJSON lines | Skips spelling non-matching lines on 233 Open blocks; zero 210 MB output buffer | **100% EXACT vs `libbzip2`** on all 431 Wikidata blocks + `rle1_trap` + `wrap_trap` (`0 B` false match) + `seam_trap` + `rle_seam`. Honest 1T VM wall (`"type":"property"`, `17.7 KB` matched): `1,492.1 ms` vs `1,660.4 ms` (**`0.899×`**, only `-10.1%`, waives CRC on skipped lines) | measured (VM exactness + timing) | **`0.90×` wall time** (10% faster) for exact matching lines without full CRC — too small because Huffman + MTF + construction + chase + 198 Fallback blocks still run | high | **kill** |
| **R2-C2** Exact `Program`-direct LZ4 transcoding (`.bz2 → .lz4`, dictionary back-references, zero hash table) | c | Row 127 (`cross-block-return-word-reuse`); **outside dead-ends** | Emits valid LZ4 blocks straight from `Program` tape: first occurrence of a `≥ 4 B` code emits literals, repeats within 64 KiB emit O(1) LZ4 `(offset, len)` | Skips 210 MB raw materialization and LZ4 4-byte hash table on 233 Open blocks | **100% EXACT round-trip LZ4 decode vs `libbzip2`** on all 431 Wikidata blocks + all 4 synthetic traps. Honest 1T VM wall: `1,169.0 ms` vs `1,290.8 ms` (`0.906×`), **but LZ4 output is `2.025×` larger** (`59.29 MB` vs `29.28 MB` greedy LZ4) because Open words are shorter/fixed-boundary | measured (VM exactness + timing) | **`0.91×` wall time at `2.03×` worse LZ4 size** — unacceptable size penalty for a 9% speedup | high | **kill** |
| **R2-C3** Exact post-RLE1 NDJSON line-offset index & random-access `slice_lines(lo..hi)` from `Program`/`links` (no `chase` or `spell`!) | c | PR #3661 `c6` (killed: `\n` wrong on 37/431 blocks from RLE1 `0x0A`); **outside dead-ends** | Runs `construct + interval_rle::edited_length` to get post-RLE1 dictionary, sums `nl_of[e >> bits]` sequentially over `links[0..m]` (single BWT cycle = exact multiset, **zero `chase`, zero `spell`**!), then decodes ONLY the 1–2 blocks covering `lo..hi` (handling cross-block lines) | Eliminates entire `chase` (random L3 loads), `page`, `spell`, `RLE1`, `CRC`, and 210 MB output on all 233 Open blocks (`1,751 → ~900 KiB/worker`) | **100% EXACT vs `libbzip2`** on **431/431 Wikidata blocks (`0/431` errors, solving PR #3661 `c6`'s 37/431 bug!)** + all 4 synthetic traps (`rle1_trap` `XXXX\x0A` & `\n\n\n\n\x05`, `wrap_trap`, `seam_trap`, `rle_seam`). Honest 1T VM wall vs zero-copy streaming base: **`396.3 ms` vs `609.3 ms` (`0.650×` = 1.54× faster)** even *with* `chase_pages`; dropping `chase_pages` projects **`~281 ms` (`0.46×` = 2.17× faster)**! | measured (VM exactness + fair streaming timing) | **`0.65×` measured (1.54× faster) / `~0.46×` without chase (2.17× faster)** on 1T, scaling cleanly at 10W (no random L3 chase!). Caller gets exact per-block `\n` index + byte-exact `slice_lines`; CRC verified on sliced blocks only | high | **keep (Top #3)** |
| **R2-C4** Fused 8 KiB L1-tile streaming SHA-256 (or parallel BLAKE3 Merkle) inside settlement (zero output allocation, full CRC-32) | c | PR #3661 `c1`, Round 1 `C4`; **outside dead-ends** (first verified end-to-end exact deliverable) | Feeds each settled 8 KiB L1-hot tile directly to cryptographic hash while hot in L1d, reusing one 900 KiB worker buffer — never allocates or writes 210 MB output | Eliminates 210 MB output writes + 210 MB hash read-back DRAM traffic and 51k demand-zero page faults | **100% EXACT SHA-256 (`3f075e30f4f8c734…`) vs `libbzip2`** on all 431 Wikidata blocks + all 4 synthetic traps, with **full bzip2 CRC-32 verified on every block**. Honest 1T VM wall: **`1,771.7 ms` vs `2,158.6 ms` (`0.821×` = -17.9%)**; at 10W with parallel BLAKE3 Merkle, avoids 10W DRAM output spill (`3.36→0.89 B/B` per PR #3661 `c1`) | measured (VM exactness + timing) | **`0.82×` wall on 1T VM (`-17.9%`)**, larger at 10W on i9 for BLAKE3 Merkle; caller gets exact cryptographic digest + verified bzip2 CRC-32 (no raw bytes kept) | high | **keep** |
| **R2-C5** Fused 8 KiB L1-tile JSON entity `"id"` projector with cross-block seam carry (full CRC-32 verified) | c | Round 1 `C2` (Program-tape JSON, 13–30% boundary splits), PR #3661 `c1`; **outside dead-ends** | Scans post-RLE1 8 KiB L1-hot settled tiles directly with a 64 B cross-block carry buffer, emitting only extracted `"id"` column bytes (zero 210 MB raw UTF-8 buffer) | Output written shrinks **15.7×** (`209.7 MB → 13.37 MB` of Q-IDs); eliminates 210 MB demand-zero faults + read-back | **100% EXACT Q-ID list vs `libbzip2`** on all 431 Wikidata blocks + all 4 synthetic traps (including IDs split across 100 KB seams in `seam_trap`!), **full bzip2 CRC-32 verified**. Honest 1T VM wall: **`1,286.6 ms` vs `1,597.3 ms` (`0.806×` = -19.4%)**; at 10W on i9 multiplies with DRAM write-bandwidth relief | measured (VM exactness + timing) | **`0.81×` wall on 1T VM (`-19.4%`)**, projected **~1.5–2.2× faster at 10W on i9** (provisional until L3 curve); caller gets exact Q-ID column + verified bzip2 CRC-32 | high | **keep** (strong Lane-c runner-up, full CRC) |
| **R2-C6** Pre-BWT `seq_to_unseq`/MTF ASCII-only & byte-absence classifier (no BWT inversion) | c | PR #3661 `c6` (MTF histograms); **outside dead-ends** | Tests whether `seq_to_unseq` or MTF counts can certify ASCII-only / byte-absence queries without inverse BWT | Skips entire BWT construction, walk, RLE1, CRC | **EXACTNESS FAIL:** on `rle1_trap.bz2` (100% pure ASCII raw text!), a 200-byte `'A'` run encodes pre-BWT as `AAAA\xC4`, poisoning `seq_to_unseq` with non-ASCII (`1/1` false positive); on Wikidata, raw MTF `\n` count fails on **37/431 blocks** (confirming PR #3661 `c6`) | measured (VM exactness trap) | **Wrong answer** — bzip2's pre-BWT RLE1 injects arbitrary count bytes `0x00..0xFB` into `seq_to_unseq` and MTF | high | **kill** |

---

## 4. Top Three Survivors and Fold-In Experiments for `bench-distillate-i9`

All three experiments below are designed to fold directly into the already-queued
`bench-distillate-i9` recipe (`research/distillate/i9/run.sh`, PR #3660, currently ~12 min inside a
20 min budget), adding **~60 seconds total** across both `default` and `jcc32` builds without
registering a separate workstation run.

### Survivor #1: `R2-A2` — In-Register `u64` Inline `≤ 7 B` Words + Direct-`u16` `Narrow` Links in `induced_out_scratch_flat` (Lane a)
- **Why it survives:** Endpoint induction is the **single largest compute sink in the entire
  decoder (`23.2%` of total `Ir`)**, and our 431-block census proved that **60.0%** of all
  `FlatSlice::put` concatenations fit in `≤ 7` bytes (register shift+OR, zero scratch-tape RAM
  loads/stores, zero bounds checks). Our compiled kernel shape (`kernel_r2_a2_elim_u64_inline`)
  shrinks from `3,060` instructions / `632` stack accesses / `132` calls to `252` instructions /
  `49` stack accesses / `2` cold calls. The compute projector projects **-12.0% whole-worker wall
  time at 1–6 cores** (`590.8 → 519.9 µs`), and stacking `R2-A2` with `R2-A10` (early-32-KiB-gated
  MTF+OutQ16 fold, `100.0%` gate accuracy on Wikidata) and `R2-A1` (branchless 16-code SIMD spell)
  cuts total worker compute by **-40.5%** (`590.8 → 351.5 µs`) once 10-core L3 spill is relieved.
- **i9 experiment (folded into `bench-distillate-i9` as `M4-ind`, +25 s):**
  - Inside `run.sh`'s throwaway worktree (after Measurement 3), apply a clean patch replacing
    `FlatSlice::put` + packed-`u32` `Narrow` with `u64`-inline `≤ 7 B` + direct-`u16` `Narrow`.
  - Reuse Measurement 1's exact `open_load.rs` harness (`default` + `jcc32`, `BLOCKS=(81..93)`,
    pinned 1W and 6W, 1 s per cell, `perf stat` recording `cycles`, `instructions`, `llc_miss`)
    comparing baseline `master` vs patched worktree, asserting byte-exact SHA-256 `3f075e30…`.
  - **Pass criterion:** `instructions` down ≥ 10% and 1W/6W decode wall time down ≥ 8.5% on both
    `default` and `jcc32` builds, with zero LLC-miss regression.

### Survivor #2: `R2-B2` — Pipelined Chunk-Strided AVX2 48-Bit Magic-Split Parallel Huffman Scanning (Lane b)
- **Why it survives:** Our Cachegrind + VM audit proved that single-threaded Huffman scanning
  (`590M Ir` across 431 Wikidata blocks; `111.64 ms` on VM, **`~40.1 ms` floor at 3.0 IPC / 4.9 GHz
  on i9**) sits directly beneath the shipped `49.8 ms` 10-worker decode. No worker-side compute or
  memory improvement can push full-file decode past ~5.2 GB/s while Huffman remains serial. Our
  compiled 2-nibble `vpshufb` 8-shift magic scanner finds all 431 bzip2 block headers in
  **`1.302 ms` on 1 core (9.11 GB/s compressed; ~0.13 ms across 10 cores)**, completely removing
  Row 139's unoverlapped pre-pass penalty while also eliminating ~25 MB of cross-core `SymBuf` L3
  transfers.
- **i9 experiment (folded into `bench-distillate-i9` as `M4-scan`, +15 s):**
  - Run a standalone throwaway example binary in both `default` and `jcc32` builds on
    `corpora/wikidata.bz2` (3 reps each, pinned 1 core vs 10 spread cores via `bench/counters.py`):
    1. Single-threaded `Scanner::next` over all 431 blocks (measures exact i9 serial scanner wall
       time, `instructions`, `cycles` to confirm the ~40 ms wall).
    2. 10-core chunk-strided AVX2 magic scan + parallel `Scanner::next` (each core owns 1/10 of
       the compressed byte range and verifies exact EOB-to-next-magic bit continuity across chunk
       seams, asserting identical `(431 blocks, total symbols, block CRCs)`).
  - **Pass criterion:** Serial scanner confirmed ≥ 30 ms on i9 AND 10-core pipelined magic+Huffman
    scan finishes in ≤ 7 ms (`≥ 5×` front-end speedup) on both `default` and `jcc32`.

### Survivor #3: `R2-C3` — Exact Post-RLE1 `Program`/`links` Line-Offset Index & Random-Access `slice_lines` (Lane c)
- **Why it survives:** Unlike pre-BWT MTF histograms (PR #3661 `c6`, wrong on 37/431 blocks due to
  RLE1 count byte `0x0A`), scanning `links[0..m]` sequentially after `interval_rle::edited_length`
  gives **100% exact post-RLE1 newline counts** (`0/431` errors on Wikidata; `0/4` errors across
  adversarial `rle1_trap`, `wrap_trap`, `seam_trap`, and `rle_seam` tests) with **zero pointer
  chasing, zero spelling, and zero 210 MB output allocation** on all 233 Open blocks. Even *before*
  dropping `chase_pages`, honest 1T VM wall time beat a fair zero-copy streaming baseline by
  **`0.650×` (`396.3 ms` vs `609.3 ms`, 1.54× faster)**; skipping `chase_pages` projects
  **`~0.46×` (2.17× faster)** on 1 thread and eliminates Open's entire L3-miss chase phase at 10
  workers. Caller receives exact per-block post-RLE1 `\n` counts + byte-identical
  `slice_lines(lo..hi)` (bzip2 CRC-32 verified on sliced blocks; unsliced blocks unverified).
  *(Note: where full-file CRC-32 verification is mandatory, kept runner-up **R2-C5** — fused 8 KiB
  L1-tile JSON `"id"` projection with cross-block carry — delivers `0.806×` wall on 1T VM, `15.7×`
  smaller output, and full per-block CRC-32.)*
- **i9 experiment (folded into `bench-distillate-i9` as `M4-links-index`, +20 s):**
  - Inside Measurement 3's throwaway worktree (`default` + `jcc32`, 1W and 10W pinned, 5 reps),
    compare:
    1. Fair zero-copy streaming baseline (`StreamDecoder` counting `\n` per block + extracting
       lines `1000..1050` = `211,340 B`, full decode).
    2. `R2-C3` index+slice (`construct + interval_rle::edited_length + sequential links[0..m]` scan
       with **no `chase_pages` and no `spell`** on Open blocks, fallback decode on non-Open blocks,
       plus full decode of only the target blocks covering lines `1000..1050`).
  - Record wall time, `cycles`, `instructions`, and `llc_miss`; assert `0/431` newline-count
    mismatches and exact SHA-256 parity on the sliced `211,340 B`.
  - **Pass criterion:** `0/431` exact parity AND `≤ 0.55×` wall time (`≥ 1.8×` faster) at 1W and
    `≤ 0.45×` (`≥ 2.2×` faster) at 10W on both `default` and `jcc32` builds.
