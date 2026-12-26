# Prior STOPs, slice a: `frontier/dead-ends.tsv` rows 2-96

Mapping worker for `explore--paid-inversion-climb`. Read-only; no timings, no builds.

- **Source.** `/home/user/mibz2/frontier/dead-ends.tsv` lines 2-96 (header line 1 is `claim`, `verdict`,
  `what it showed`, `evidence`; the file has 285 lines), read in full at origin/master `10ffe9de`
  (2026-12-24). `Lnn` below means dead-ends.tsv line nn. Evidence files were opened where a row was
  ambiguous about its binding cost; they are cited as `path:line`.
- **Verdicts in the slice (95 rows).** 80 STOP, 5 KILL, 1 STOP/KILL, 2 DO NOT ADOPT, 1 NOT ADOPTED,
  2 closed, 1 refuted, 1 null, 1 not supported, 1 lost. **[INV]** (exact inversion: Pass 1 through
  spelling, inversion-route choice, or an alternative inversion/representation) marks 50 rows.
- **Stage legend** (`docs/journal/2026-11-24-algorithm-level/briefs/character.md:42-53`): A1 scanner buffer
  maintenance, A2 header/tables, A3 Huffman decode, A4 dispatch, A5 MTF/RLE2 + run records (`runs::front`),
  A6a Open first pass (classification, admission), A6b Open setup + induction + dictionary, A6c
  retained-edge wiring, A7 emission (walk + spelling), A8 non-Open inversion, A9 RLE1/CRC, A10 output.
  Campaign stages (README stage table, x1 CPU ms, `direct`, 0.5.35): scan+Huffman (A2+A3) 41.6; MTF+RLE2
  (A5) 32.5; Pass 1 (A6a) 34.5; arena 9.8 + eliminate 32.7 + seal 10.8 (= A6b-like 53.3); wire (A6c) 13.3;
  chase 42.6 + spell+check 127.8 (A7+A9; first touch 41.3, CRC 10.1, stores 3.6 inside). Bar 10.58 ms x1.
- **x1 Open counts** (sum over the 233 `is_open=1` rows of `research/cost-map/results/block-costs.tsv`):
  n 209,697,662; huff_syms 24,970,771; mtf_runs 16,320,934; m = tour_len 26,567,581; strips 755,021;
  steps 2,668,970; bands 827,858; long_spells 1,707,792; pages 115,382; rle1_runs 12,026. Derived (not
  measured): chase 42.6 ms / 26.57 M visits = **1.60 ns/visit**; spell+check minus its three floors
  (72.8 ms) = 2.74 ns/visit or 0.347 ns/byte.
- **Era warning.** Rows 4-96 date 2026-11-22..2026-12-01 (L2 2026-11-27, L3 2026-12-15) and price kernels
  the 0.5.35 default no longer ships: default features now `retained-ranks` (direct retained-rank arena
  construction replacing "Pass 1 + elim_construct", `Cargo.toml:96-99`), `atlas-elim-bm8`,
  `atlas-settle-v6`, `atlas-magic-avx2`, `out-scratch-flat` (flat spelling + out-tail paged tour,
  `Cargo.toml:91-95`), `par-fused` (parallel magic scan + parallel Huffman + L1-tiled fused spell_settle,
  `Cargo.toml:73-80`), `worker-kernel-stack`. The out-tail tour uses `LANES = 8`
  (`src/open/out_tail_tour.rs:14`); the older forward lanes use `LANES = 4` (`src/open/lanes.rs:43`).
  Binding-cost lessons transfer; absolute ms do not. VM numbers are Haswell/Broadwell or Xeon VMs, i9
  numbers physical i9-10900K, CI numbers EPYC Zen 3/4/5 unless stated.

Entry template: **Lnn · [INV]? · id · verdict** / mechanism / decisive numbers / binding cost (what consumed
the gain) / what a genuine rescue must change. "id (inferred)" = no explicit id in the row; taken from
the evidence path or `frontier/claims/*.toml`.

---

## 1. Huffman / scan (A1-A3; 41.6 ms x1, 11.8%)

The shipped `par-fused` already pools magic scanning and Huffman decoding across admitted cores, so the
"serial scanner station" framing of L38, L39, L61 no longer describes the shipped route directly.

**L18 · id `multi-symbol-huffman-table` · STOP**
- Mechanism: multi-symbol root LUT, B=10 bits, K=3 symbols packed in 4 B (24 KiB), gated `n_sel>=64`.
- Numbers: root lookups -12.4%; A3 +1.09..+2.64% baseline x86-64, -1.08..-0.82% native (overlapping) vs
  an 8% gate; zero-store ceiling -6.1%; 3-symbol stores +31% store/extract uops (+0.124 ns/sym); Pass-3
  builds +1.7 ms; K=4 in 8 B (48 KiB > 32 KiB L1d) +14.6..+19.0%.
- Binding cost: selector-group tails: K=3's unrolled loop stops at k>35 and 97.3% of 50-symbol groups
  enter the branch-checked tail (43.9% for K=2) (`docs/journal/2026-11-26-explore/multi-symbol-huffman-table.md:99-104`);
  then store/extract uops and table build; L1d capacity at K=4.
- Rescue: a tail-free group boundary and stores in the consumer's final format; tables <=32 KiB for six
  active groups (see L69).

**L38 · id `scanner-seam-window` (#1031) · NOT ADOPTED**
- Mechanism: seam window in scanner buffer maintenance (A1), 8-worker production default, Wikidata x4.
- Numbers: 10T 0.9811 FASTER; 12T 0.9898 [0.9726, 1.0073] inconclusive; both were required; median window
  maintenance -29.93%; one scored attempt, final for this mechanism under that production.
- Binding cost: small station share; the 12T wall did not resolve.
- Rescue: none for this mechanism; succeeded by the adaptive seam (L61).

**L39 · id (inferred) explore `in-maint-residual-dissection` · STOP**
- Mechanism: non-adaptive lazy (want=1) or fixed 128 KiB lookahead with the seam window.
- Numbers: Wikidata x4 in_maint -95..-98% (2.75/1.59 vs 53.02 MiB moved), but 12-16 full-block
  `br.overran()` retries on incompressible multi-chunk corpora (7.0-9.4 MiB re-scanned): serial S
  +25.1..+28.5% random_18m, +23.3..+39.6% records_18m (base, base_jcc32b, nat_jcc32b; 100% exact).
- Binding cost: fallback re-execution (retries) on incompressible inputs.
- Rescue: adaptive per-block sliding lookahead (`seam_adaptive`: 0 retries, random -6.5..-7.4%, records
  -4.5..-8.6%) is not closed.

**L41 · id `scanner-coalesced-u8-decode` (#1034) · STOP (frozen i9 gate)**
- Numbers: 10 paired rounds, 0 parity failures; serial scan phases/wikidata/1 -10.50% (0.8950 [0.8923,
  0.8978]); C/wikidata/8 -7.80%; C/10 -5.76%; real/wikidata/8 -1.93% (0.9807 [0.9626, 0.9991]); real/10
  -4.02% (0.9598 [0.9457, 0.9742]); 0/30 guard regressions; RSS <=1.012x; missed real/10 upper CI <=0.970
  by 0.0042.
- Binding cost: gate strictness at 10T, where other stations dilute a scan cut; not the mechanism.
- Rescue: none needed (row: keep-vs-revert deferred to owner; DECODER.md:56 records it kept by override).

**L43 · id (inferred) explore `scanner-a3-post1034-dissection` · STOP**
- Mechanism: A3 root-width changes (B=9 K=3, B=11 K=2), split 24 KiB hot/cold LUTs, a 15th hot-loop GPR.
- Numbers: 9 arms exact (431 wikidata + 5 guards + alpha=258), 4 builds; B=9 K=3 (12 KiB) +1.84/+0.85/
  -0.27/-0.59% wikidata (+7.8% lookups), runs +19.9..+24.9% (6.98% slow-path rate); B=11 K=2 (48 KiB,
  82.8 KiB scratch) +4.04/+2.08/-1.27/-0.02% wikidata, records +20.7..+22.7%, random +4.0..+6.4%; split
  hot LUTs trail inline LUTs by 1.9..3.1%; deferred `sum_e` / runtime `max_k` +2.1..+3.5 ms (15th GPR in a
  14-GPR loop spills `data_len`/`r.buf`).
- Binding cost: lookups vs L1d capacity; slow-path rate; GPR pressure.
- Rescue: the passing C6_k3hi_pipe4 (B=10 K=3 single-u32 u8-chunk + pipelined 4-step refill,
  -5.64..-7.65%) was the direction; a width change must cut lookups without raising tables or slow exits.

**L49 · id (inferred) explore `huffman-self-sync` (FSM-composition lead (b)) · STOP**
- Mechanism: within-block parallel Huffman by speculative self-synchronisation.
- Numbers: bit sync is cheap (p50 3, p99 43 codewords, mean 25 bits on 431 blocks; text p99 34) but the
  state includes the symbol index: re-lock within 5,000 syms d=-1 82%, +25 0.29%, +50 0.05%; selectors +
  code lengths locate a bit to +-8 groups p50 (text +-62); 801 index hypotheses leave ~131 states after
  16 kbit, 0/699 collapse to one: ~30x a block's serial scan in redundant decoding.
- Binding cost: redundant speculative decoding (selector-index ambiguity); dominated by the cross-block
  magic-candidate scan, which knows each block's start state exactly.
- Rescue: an index-resolving synchronisation, which bzip2's format does not provide.

**L61 · id `scanner-adaptive-seam-window` (PR #1144 at 0fda2381) · STOP**
- Numbers: exact; in_maint 10.358 -> 0.413 ms (-96.0%), window cap 0.274x, peak RSS 0.908-0.931x; wall
  faster only at 9T 0.966 [0.943, 0.989] (scanner binds); 10T 1.002 [0.987, 1.017], 12T 0.984 [0.967,
  1.002]; RSS misses the memory rule (needs 95% interval below 0.90).
- Binding cost: wrong station: at the judged counts the 8 workers bind on Wikidata.
- Rescue: re-test where the scanner binds (`scanner-adaptive-seam-composed`).

**L69 · id (inferred) explore `post-a3-u8-scanner` · STOP**
- Mechanism: wide post-A3 roots: B=10 K=4 (u64, 8 KiB/table) and unconditional B=11 K=3 (u32, 8 KiB).
- Numbers: 100.0% of real symbols on 5 corpora are in 6-active-group blocks -> 48 KiB > 32 KiB L1d
  (`active_groups<=4` gating reaches 0.0%); B=10 K=4 +4.48..+6.64% wikidata, +7.21..+12.06% text,
  +12.38..+14.41% records despite -2.74..-4.22% lookups; B=11 K=3 flat wikidata (+0.27% JCC-32B), +3.27..
  +4.50% text, +4.06% runs despite -6.41..-6.71% lookups; hybrid top-2 hot-group B=11 (32 KiB) -1.73%
  wikidata, -1.33% text, dominated by B=10 + direct SymBuf + inline SubLut + single-write AVX2 K=3.
- Binding cost: L1d capacity (six tables).
- Rescue: a six-group layout inside 32 KiB that keeps K-packing.

**L84 · id `scanner-two-lane-interleave` step 1 (82ddf946) · STOP**
- Numbers: exact on 7 corpora, Miri 3/3, 0 critical-chain spills; inline finder +3.0..+6.6% CPU; helper
  finder B=10 wikidata 0.949x/0.950x (bar <=0.92x), text 1.013x/1.025x (bar <=0.94x); B=9 (28 KiB) random
  0.880x, records 0.942x, wikidata 0.988x, text 1.063x, runs 1.48x (+4.6..+7.8% lookups, slow exits up
  to 24x).
- Binding cost: two lanes' 6-table roots (48 KiB) overrun L1d; the pipelined refill already hides part of
  the latency the second lane was to hide.
- Rescue (untested scope): inline slow path without batch abort; per-block B=9 when min_len >= 6; a
  two-lane root layout in ~28 KiB that keeps K-packing.

## 2. MTF / RLE2 (A5) and the A5+A6a fold (32.5 ms x1, 9.2%)

**L2 · [INV] · id `mtf-fold-l1-batch-redesign` gates 2-3 (PR #1132) · STOP**
- Mechanism: L1d-batched MTF fold ([u32; 512] packed maximal runs) feeding OutQ16 1008/1024 with a guard
  zone (fuses A5 into A6a).
- Numbers: 233/233 Open blocks folded, 0 bailed, Miri 3/3; `fill_batch_avx2` clean; gate 2 fails (native
  `QueuesOf<1008,1024>::push_slow` keeps 11 vzeroupper); gate 3 fails (k=1 spreads overlap on the 4-vCPU
  VM, paired ratios 0.67-1.13 a repeat) although medians favour it: wkr_cpu_ms -7.9% base / -4.3% native,
  A5 62 -> 1 ms.
- Binding cost: codegen hazard on a cold path + VM noise; mechanism not refuted.
- Rescue: zero-vzeroupper push_slow (done in L59 gate (a)).

**L3 · [INV] · id `decoder-composition--dated-mtf` (PR #3510) · STOP**
- Mechanism: chronological MTF occupancy select (AVX2 cumulative ends + BMI2 PDEP over reserved-slot
  occupancy) combined with the #3509 LF distance reader, on dense non-Open blocks.
- Numbers: exact (1,962 differentials, 48 SHA-256, Miri, fuzz, 8/8 mutants; B5 no objection); dense
  MTF+RLE2 stage CPU vs #3505 held-out 0.790 [0.739, 0.844] random, 0.894 [0.828, 0.965] records; 1T wall
  with #3509 0.660/0.711 of stock; frozen 4T Wikidata guard 1.105 [1.005, 1.213].
- Binding cost: code layout, not work: Wikidata 4T 195.8 -> 212.55 ms with **zero** chronological decodes
  and zero distance walks; Open's flat induction (0x3172 B) and u16 spell (0x81a B) kept their sizes but
  moved by 0x34b0, changing alignment mod 32 (`research/composition-probes/dated-mtf/README.md:92-106`).
  On Wikidata Open blocks the mechanism has no entries, so its value on the target is ~0.
- Rescue: layout-isolated guard (same-binary dispatch) and a changed mechanism; PDEP unmeasured on Zen 1/2.

**L31 · id (inferred) explore `mtf-column-front-dissection` · STOP**
- Mechanism: standalone AVX2 Column-route front (`src/mtf.rs`) redesign.
- Numbers: 9 corpora, 70 Column blocks, 20 arms, 4,520/4,520 exact; 49.5% of prose (20.0 ms) and 37.4% of
  elf (40.1 ms) is unpredictable s<=1/run!=0 RLE2 branching; branchless RLE2 +5.7..+57.1%; in-register
  8xYMM +5.7..+46.7% (12c mux v-extract + Port-5 saturation vs 5c scalar `tail[t]`); moving-base/variable-k
  loops +15.2..+84.6%; unmitigated JCC swings 13-20%; best JCC-clean -8.45%/-9.36% and -6.32%/-10.36%
  (gate >=15%); elf -2.8..-3.9%, prose -0.9..+2.6%.
- Binding cost: data-dependent RLE2 branches whose branchless forms cost more (stores, STEPS[0], counts);
  shuffle latency / Port 5.
- Rescue: AVX-512 `vpermb` or Huffman+MTF fusion (not closed). Column has 0 Wikidata blocks (L71).

**L34 · id (inferred) explore `cooperative-decoder-dissection` · STOP**
- Mechanism: `mtf_avx2`'s register list (f0,f1) + branchless 7-row `second()` ported to
  `mtf_checkpoints_avx2` on Column blocks.
- Numbers: records +42.2..+42.6% (64.51 vs 45.37 ms native); random +24.7..+42.4% (60.38 vs 42.40 ms);
  87.5% of indices nn>=32; only prose_src -8.7%.
- Binding cost: rank distribution: deep indices make `second()` scan all 224 B vs PagedList's ~112 B copy.
- Rescue: rank-distribution dispatch (L46's 3-way dispatch).

**L46 · id (inferred) explore `mtf-nonopen-dissection` · STOP**
- Mechanism: non-Open `mtf_checkpoints_avx2` / `mtf_avx2` redesign, gate wiki_nonopen+text >=10%.
- Numbers: 3,959/3,959 exact (16,499/16,499 over 18 arms); shipped `mtf_checkpoints_avx2` has 10
  vzeroupper + 18 calls (1.24-1.33x slower than `mtf_avx2`); XMM spills from any cold call; 12-arg leaf
  spills; +-15-23 ms JCC swings; T_zerocall_adapt (0 hot calls, vzeroupper=1, 3-way dispatch) text
  -9.8..-13.4% (-11.9..-17.0% newer Xeon), records -10.3..-18.3% (-19.7..-28.0%); fails wiki_nonopen
  (-0.57..-8.88% Haswell/Broadwell; -2.3..-11.2% newer Xeon): 198 blocks avg 45 B / 42 syms (0.004% of
  wikidata, 0 checkpoints) with a 2.3 KiB/blk setup floor; plain inlining +9..+39%.
- Binding cost: fixed per-block setup on runt blocks; ABI hazards (vzeroupper, calls, spills).
- Rescue: i9-gated large-block checkpointed redesign; irrelevant to Wikidata Open bytes.

**L58 · id (inferred) explore `runs-front-and-fill-dissection` · STOP**
- Mechanism: `runs::front_avx2` (A5) variants; "Pass 1/Pass 2" here are front's own passes (P1 64-symbol
  bitmaps with an EOB fast path, P2 literal MTF via STEPS + [u32; 256] counts, `src/runs.rs:618,732`), not
  Open's Pass 1.
- Numbers: 160/160 synthetic + 300/300 corpus blocks exact, 8 corpora; s<17 1-vpshufb branch +10..+18% S
  (15-17.5% misprediction); any `#[inline(never)]` cold call in Pass 2 +25..+80% (YMM spills); tiered
  `second()` +9..+16%; backward vmovdqu +10..+17% (store forwarding); L1d-tiled bitmaps save 88-304 KiB
  but spill `c` (-9.5% JCC / +51.5% base) or repeat 6x vmovdqa + vzeroupper 12k times (-10.7% vs -17.7%
  non-tiled); u16 record store +6..+9%; `while w!=0` +8..+15%; direct `f.counts` +4%; 32-sym P1 +5.5% JCC /
  +15% base; `fill_avx2_trusted` length branching L2_singleton +31..+84%, L3_len2_u64 +18..+63%,
  L5_len4_xmm +6..+27%; L1_vbcast +5..+32%.
- Binding cost: mispredicted length/rank-class branches; ABI spills; store-forwarding stalls.
- Rescue: the passing U1_u32 drop-in (64-sym u64 vptest P1 + branchless YMM_STEPS + [u32; 256] stack cnt;
  wikidata -17.3..-19.7%) -> L62.

**L59 · [INV] · id `mtf-fold-batch-measure` · STOP**
- Mechanism: L2's fold as gated by `fold::refused` (0.28*max_len) + `decode_folded` s.ll swap.
- Numbers: gate (a) PASS: 4-rank unrolled push_slow clears all 11 vzeroupper; Wikidata passes all 3 builds
  (n=31): wkr_cpu_ms 0.9662x [0.9612, 0.9713] base, 0.9242x native, 0.9224x JCC-32B (A5+A6a -13.2..-28.1%,
  A5+A6+A7 -9.1..-15.2%); guard gate (<=1.02x) fails: text +47.43% / +37.16% / +35.84% (1.3584x
  [1.3236, 1.3941], not_open 28/28); runs +8.14..+31.93% (A9 +51.04%).
- Binding cost: late refusal: all 28 text blocks run full Pass 1 + Pass 2 + OutQ16 before `f.m>cap.m`
  rejects them and replays `runs::front` + LazyCells (wasted fused work + fallback); an output-buffer swap
  on 20 MiB RLE1 expansion (runs).
- Rescue: early not_open refusal (aligned with `post-1080-open-admission`) + fix the runs A9 swap.

**L62 · id `runs-front-and-fill-build` (PR #1238) · STOP**
- Mechanism: L58's U1_u32 front (d5e95794, 256-bit YMM_STEPS) / zero-vpermq XMM STEPS (791ee415).
- Numbers: 100% green CI, 21/21 same bytes, 0 B extra heap; attempt 1 Intel VM -3.9..-4.5% wikidata 1t,
  -7.2..-7.8% workers-lazy 1t, but Zen 3 (EPYC 7763) wikidata 1t +0.4%, 2t CPU +0.7% / RSS +4.4%, text 2t
  CPU +3.2%, pattern 2t +3.0% (`vpermq $0x4e` 3-cycle cross-lane stall, 2 -> 5 cycles); attempt 2 Intel
  -2.86..-5.04%, Zen 5 text 1t -2.2% (-4.6%, +0.2%), text 4t -4.6%, wikidata 1t -0.1%; missed exclusion of
  zero by 0.2% (front <10% of Zen 5's 276 ms wikidata 1t wall) and <=1.005x RSS (text 2t +3.6%).
- Binding cost: cross-vendor shuffle latency, then small share against CI noise.
- Rescue: `runs-front-i9-rescue` (Intel measurement).

**L73 · [INV] · id (inferred) explore `a5a6a-residual-dissection` · STOP**
- Mechanism: residual A5+A6a micro-optimisations on mtf-fold+F8+u8 (`runs/fold.rs`, FoldSink).
- Numbers: 233 blocks, 15,141,602 runs, 70/70 SHA parity; 87-89% of residual A5+A6a is P2_mtf (62.0-62.6
  ms JCC) and P2_sink (69.6-73.0 ms JCC); two-tier s<17 LUT16 +10.62 ms (+17.3%, 61.41 -> 72.03) because
  13.65% (2.07 M) of literals fall in 17..=32 mixed with 84.83% <17; width-store narrowing mispredict
  cliff (w<=16 4.99% fail -> w<=8 8.49% flat -0.31 ms -> w<=4 11.98% +6.48 ms, +7.8%); OutQ16 chunks
  1008/1024 (40,597 push_slow) -> 496/512 (67,001) or 240/256 (123,408) regress P2_sink +1.47..+8.47 ms
  and A6bc +4.5..+12.8 ms.
- Binding cost: data-dependent class branches; more slow pushes with smaller chunks.
- Rescue: u8 SymBuf into the fold (#1373: P1_bm -39.5%, 9.39 -> 5.68 ms) passed; AVX2 `flush_batch_fast`
  (P2_sink -4.75..-4.99 ms ~ 0.5% i9 W) is below a standalone bar.

## 3. Pass 1 (A6a) and admission (34.5 ms x1, 9.8%)

**L32 · [INV] · id (inferred) explore `mtf-l1-batch-and-outq32` · STOP**
- Mechanism: run-encoded OutQ32 `((m<<4)|(w-1))` in Open construction (2x3 factorial, 233 Open blocks + 27
  synthetic stress cases, JCC-aligned control).
- Numbers: A5+A6a -20.7%, but A6c +94..+118 ms; net +40.6% bidi / +34.6% forward on A5+A6a+A6c.
- Binding cost: downstream: destroys the SIMD `vpmovzxwd` sequential `Reader::wire` in A6c.
- Rescue: keep the queue consumable by vectorised wiring (the hoisted single-branch OVF_BIT f+w<=C
  OutQ16<496,512> passed).

**L68 · [INV] · id `block-size-route-i9-probe` (Step 1 of `open-admission-block-size`) · STOP**
- Numbers: i9 (256 KiB L2/core, 20 MiB L3), 6 sweeps, 7/7 SHA parity; Open/Seg >=1.05 fails in every
  <400k bin (max 1.0321 text -1); wikidata -1 1.0149, -2 0.8795, -3 0.8457, -5 0.8685, -9 0.8276; Open/Seg
  flat across 100k..900k rows inside each r/n band, crossing 1.0 at r/n ~0.10; best (N0, t0) rule -2.72%
  inverse-only.
- Binding cost: none to remove: #1355's 1.17-1.20x -1 loss was an artefact of the VM's 2 MiB L2.
- Rescue: none; route by r/n, not n.

**L79 · [INV] · id `unit-price-drift--rows-per-record-admission` · STOP**
- Mechanism: admit Open up to 0.31 n retained rows when <=2 rows a record.
- Numbers: right on all 70 admitted Wikidata JSON/RDF blocks (Open 0.45-0.65 of Segmented); `runs` CI 4T
  1.405 [1.358, 1.452], RSS +14%; prize 1.6% on 3,532 distinct blocks, 7.5% on the first chunk, ~0.3% on
  x1 ("does not move the 10 GB/s benchmark", `research/composition-probes/unit-price-drift/README.md:67`).
- Binding cost: settle: `runs` keeps 1.57 rows/record but expands ~40x in RLE1; 1-worker block time
  11 -> 61 ms; 59% of instructions in the fused settle's RLE1 run search (README.md:83-92).
- Rescue: an admission test that also bounds RLE1 expansion (or build-once refusal).

**L80 · [INV] · id `unit-price-drift--counted-admission` · STOP (owner, 24 Dec 2026)**
- Mechanism: one branch-free vectorised count of retained rows and strips instead of `within_cap`.
- Numbers: exact, safe; 0.23 ns/record vs 2.07 standalone; callgrind 0.944 first distinct chunk, 0.963
  text, 0.995 x1; wall within noise at 1 and 4 workers and in CI (x1 1T -0.1% [-0.5, +0.3]); x1 scans only
  5/233 blocks (0.3-0.4% of decode time) (README.md:21-28,101-108).
- Binding cost: small share on Wikidata (the scan barely runs there).
- Rescue: only inside #3935/#3940 with a composed, material incremental gain.

## 4. Construction (A6b: arena / elimination / induction / seal / strips / bands; plus whole-inversion and contracted-map constructors) (53.3 ms x1, 15.1%)

**L4 · [INV] · id (inferred) algorithm-level thread 2 `rauzy-census` (#933) · STOP**
- Mechanism: alternative Rauzy-Veech induction orders (left, two-sided, Zorich, monodromy free-first,
  online_flat) on Open's auxiliary interval exchange.
- Numbers: best order -16.69% steps (2,668,970 -> 2,223,511; proved floor r2_E 1,831,217); A6b steps
  51.13% of A6b; ceiling 1.41% of 1-worker wall (0.1654 x 0.5113 x 0.1669) at zero overhead, 2.65% at the
  floor; production 24.6 ns/step, break-even <= +4.9 ns/step; monodromy_1279 831 ns/step (17.4x A6b),
  online_flat 159.6 ns/step (3.79x); cheap endpoint orders 1.014-1.110x A6b; band count 827,858 under all
  ten orders (`docs/journal/2026-11-24-algorithm-level/rauzy-census/results/README.md:16-24,151-168`).
- Binding cost: per-step scheduling bookkeeping (6-8 random boundary-map probes at ~15-20 ns each) far
  above the step it saves; small share; bands invariant, so A6c/A7 cannot gain.
- Rescue: an order computable at <= ~5 ns/step from data A6a already holds; it still cannot cut bands.

**L13 · [INV] · id (inferred) `neon-teamwork-paradigm` (2026-11-22) · lost**
- Mechanism: replace both strip induction and the serial LF walk: BWT-space grammar recompression
  (Lazard-BWT, 1Cut-BWT, BDMR SLP), multi-frontal bucket-order Schur elimination (MF-BSE), tunnel
  memoisation (LazyTunnel, ZeroRV-Tunnel), Open x BDMR hybrid.
- Numbers: every full replacement 3.1-15x slower at n <= 900k (OpenCells 1.3-2.9 ms/block, v0.5.11):
  Lazard-MAX Q 2.18-2.76x m16 (2.81-4.43x 1T); BDMR Q 4.49-5.70x (12.35x 1T); MF-BSE hybrid 3.27x (6-21
  MiB), standalone 13.16x (50.6-58.9 MiB); LazyTunnel Q -30.7% yet 1.280x (6.73 vs 1.86 ns/step budget);
  ZeroRV Q -11.5% yet 1.140x (`docs/journal/2026-11-22-neon-teamwork-paradigm.md:30,40-56`).
- Binding cost: Q (irregular accesses) 2.2-5.7x m, 17-299 MB read-write streaming, 6-59 MiB scratch, or
  SLP expansion alone (1.5-3.6 ms) exceeding all of OpenCells; Open's edges (351-798 KiB) already fit L2/L3.
- Positive residues in the same record (`neon-teamwork-paradigm.md:32-34`): BSAC(256, K=8) anchor
  contraction (exactly 1.000 m random edge loads, 0.93x emit 1T, 0.751-0.765x at 4W on a 2 MiB-L2 Xeon);
  uncapped maximal runs (Pass 1 -19.1%, 72.42 -> 58.56 ms); XB-SLP cross-block hash-consing (91.16% of
  `join` rules repeat their parenthesisation in the next block; 0.954x 1W, 0.979x 4W, capped by +564-896
  KiB/worker and spelling's 4-9% share). Proven obstructions: L-completeness under uniform TC0; read-only
  streaming S = Omega(r/(L p^4)).
- Rescue: any replacement must keep random accesses <= m and the working set <= Open's L2 footprint.

**L14 · [INV] · id `rauzy-output` Idea 1 (LIMIT sweep, adaptive rules) · STOP**
- Numbers: LIMIT 16 -> 2: m -47.1% but lit% stays 81.6-82.2%, strips 3.56x, steps 3.38x, spelling 6.6x
  (42.4 -> 281.3 KiB/blk, spills L2); A6b 3.6x; LIMIT=16 is the C+E minimum under bidi and forward;
  zero-cost per-block oracle 0.9660x (2.78%) / 0.9794x fixed-forward (1.45% of 1W wall); any pre-pass over
  records +0.19-0.20 ns/row in A6a (`.../rauzy-census/results-2/README.md:54,84-88`).
- Binding cost: construction (A6b, spelling footprint) grows faster than m falls; literals stay literal.
- Rescue: not a width rule: retained sets chosen by phrase anchors (ideal-permutation-structures Part A:
  width LIMIT cannot pick repeated phrase boundaries inside thin runs).

**L16 · [INV] · id `rauzy-output` Idea 3 (induction-step prefetch/interleaving/compaction) · STOP**
- Numbers: 50.3-51.3% of step time is `join()` (`ablat_no_join` 23.76 -> 11.67 ns/step); prefetch +14%,
  hoist +22%, 2/4-way interleave +23%/+65% even inside 256 KiB L2; 8 B SLP rules -33.7% steps but A6b-dict
  0.203 -> 0.385 ns/row (1.110x A6b); inline7 20 B node: steps -17.4..-18.4%, A6b -12.5..-13.3%, +2.26..
  +2.48% 1W wall; 3% from steps alone needs a >35.5% step cut (`results-2/README.md:192-199`).
- Binding cost: rule creation (`join`) ALU + branch-mispredict + L1/L2 throughput, not load latency.
- Rescue: fewer or shared rules (remove `join` work), not latency hiding.

**L21 · [INV] · id `ideal-permutation-structures` (`mat_f3b_post_open`) · STOP**
- Mechanism: one linear O(m) contraction pass over Open's forward row edges after A6c.
- Numbers: 394-408 ms VM over 13.53 M edges (3.26-3.42x the baseline Open constructor, 3.6x the forward
  consumer) (`.../ideal-permutation-structures/results.md:36`).
- Binding cost: the pass is itself a random edge chase, dearer than emitting directly.
- Rescue: build contracted maps in BWT/run/bucket/band space before A6c row wiring.

**L24 · [INV] · id `bwt-digram-return-map` (#1013) · STOP**
- Mechanism: nine contracted return-map constructors in F-bucket / digram-interval space (whole F-bucket
  elimination, Edge16, 1-hop digram, selective F-bucket LIMIT).
- Numbers: 6,071/6,071 exact; fb_elim_75_L16 m -75.7%, A7 113 -> 43.8 ms (0.387x), contr 108-113 ms ->
  C+E 1.138-1.147x vs 1-lane fwd, 1.289-1.329x vs 4-lane oracle; Edge16 1.179-1.206x; 1-hop 1.169-1.179x;
  free-oracle selective LIMIT 1.030-1.063x base / 0.983-1.023x native; bare chase floor 51-53 ms (1w),
  37.5-38.0 ms (4w) + A7 43.8-45.8 ms already >= the 4-lane A7, before +55-62 ms of word/dict/spelling.
- Binding cost: construction: post-A6c contraction is a pointer chase over m ("Pointer-Chase Conservation
  Law"); pre-A6c, 76.45% of thin runs (42.54% of m) are w=1 singletons and bands do not know target ranks
  (`.../bwt-digram-return-map/results.md:22-31,54`). Derived: contr ~8.0-8.4 VM ns per retained row.
- Rescue: shared words obtained without a per-row chase: sublinear in m or fused into A6a/A6b.

**L26 · [INV] · id `computational-permutation-structure` (O2) · STOP**
- Mechanism: word-capped labelled doubling J(J(x)) of Open's T by independent gathers (no chase, no
  hashing, no renumbering).
- Numbers: one round 66-78 ms over 13.53 M rows = 4.9-5.8 ns/row ~ one 4-lane visit (4.9 ns); visits
  0.555/0.342/0.246x at r=1/2/3; held-out C+E4 152.6-325.9 ms vs ctrl4 66.5 ms (147.8-298.5 vs 62.2
  native), disjoint; J_3's 24 ms consumer gain is 12x below its build; J_0's 16 B records (1.8 MB/block)
  spill L2 (1.9-2.0x); break-even <= ~0.6 ns/row per round
  (`.../computational-permutation-structure/results.md:73-77`).
- Binding cost: construction: an independent gather costs what a visit costs, since the 4-lane walk
  already has that MLP; record format spills L2.
- Rescue: sublinear in m or fused into a pass that touches every row group anyway, yielding shared words.
  Named missing primitive: frequent code digrams (w(x), w(Tx)) as O(1)-describable row intervals at
  O(B + #digrams) (`results.md:92-99`); falsified by P_1(T)/m <= 0.25 or a gather round <= 0.15 of a
  4-lane visit (`results.md:120-127`).

**L28 · [INV] · id `bwt-contraction-constructor-rescue` · STOP**
- Mechanism: two pre-registered redesigns of L24 (r1_clean1_2part; r2_mlp4_buf_bump), plus A6c fusion.
- Numbers: 8,406/8,406 exact; removing 72.4% (27.3 MiB) redundant c0==LONG spelling copies + stack
  [u8; 16] + 4,096-slot L1d dm_cache + O(1) guard cuts contr -9.0% / -13.9% (108.7 -> 98.9; 111.4 ->
  95.9 ms), fixes runs (1.015-1.018x), still loses 1.142x (-135.6 ms i9) / 1.079x (-78.9 ms i9) vs 1-lane,
  1.299x / 1.261x vs 4-lane oracle, text 1.327x / 1.257x; r2 1.177x / 1.140x (67.7% of iterations have a
  terminating lane, flushing OoO MLP); A6c fusion: wire_dual_space 2.20x, fused_elim +3.66 ms; bare
  prep_tag + chase4 30.6 ms > the ~24-25 ms budget.
- Binding cost: construction (chase floor) + variable-length chain termination killing MLP + breaking the
  SIMD `Reader::wire`.
- Rescue: a non-edge-chasing operator (explicitly not closed).

**L37 · [INV] · id (inferred) explore `a6b-v2-dissection` · STOP**
- Numbers: 2,682/2,682 exact, 7 rounds; `gen_cache.pairs` hits 1.06% (1,134/106,866); empty joins 38.26%
  of 2.67 M steps; x==y 0%; 97.37% bands whole-node; len==2 digrams 22.79% (100% ASCII); 64 KiB digram
  (D4) and 32 KiB Short8 (D3) lose to 16 KiB contents_4k (L1d/L2 thrash); Node16 inline-5 -1.5..-8.2%
  worse; register (wx,wy) +1.8..+4.2 ms (spills); best V3_i7_lazy -16.05..-16.39% JCC-32B (dict -29..-35%,
  setup -33%) but -11.70% base / -11.15% native against a >=15% standalone gate; V2_u128 -12.22..-13.61% (C+E_cpu -2.0..-3.8%, ~+19..21 ms
  1W / +2.7..3.0 ms/w 8W i9).
- Binding cost: share (a -12..-16% A6b is -2..-4% of C+E); cache capacity of bigger tables; spills.
- Rescue: structural rule/join reduction; the ~80 LOC V2 cleanup only opportunistically.

**L42 · [INV] · id `a6b-endpoint-build` (#1053) · STOP/KILL**
- Numbers: i9, 15 rounds, 431/431 + 6 guards exact; wikidata/1 -1.76% (0.9824 [0.9776, 0.9872], gate
  <=0.965); /8 1.0072 [0.9916, 1.0231]; /10 1.0091 [0.9783, 1.0410]; wikidata/8/S worker-busy 1.0106;
  fixed 64K slabs +524-546 KiB/worker (+4.19 MiB 1.0374x at 8W, +5.46 MiB 1.0488x at 10W).
- Binding cost: as recorded, per-worker footprint against the 20 MiB L3 at 8-10W; L45 re-attributes the
  1W/8W collapse to JCC alignment + L2 eviction, and DECODER.md:58 restates the invariant as the hot
  per-worker working set, not peak RSS.
- Rescue: compact n-sized A6b (L45, L83, L93).

**L45 · [INV] · id `a6b-compact-footprint-rescue` · STOP**
- Numbers: 4,160/4,160 exact (`forbid(unsafe_code)`); n_nodes p50 7,996 / max 12,836; calloc already
  demand-paged #1053; Vec +550.0 KiB/w (1.0342x), tiered u128 +493.0 (1.0306x), tiered u64 inline-7 +413.5
  (1.0257x) fail <=1.00x; edges-overlay C4 -15.5 KiB/w (0.9990x), C5 packed 8 B links -219.0 KiB/w
  (0.9864x); JCC-32B alone speeds shipped A6b -11.5% (124.73 -> 110.38 ms) and reproduces #1053's i9 1W/8W
  pattern; best JCC-clean A6b -20.78% / -20.37% (cold8 -1.44% / -1.75%; gates >=30% A6b, >=4% cold8);
  safe C5 -16.45% A6b / -0.70% cold8.
- Binding cost: A6b's small 8W share; alignment confound; safe Rust cannot reinterpret `&[u32]` as
  `&[NodeLinks]`.
- Rescue: closes standalone safe-Rust A6b as a >=3-4% 8W lever; overlay needs unsafe (-> L83).

**L70 · [INV] · id (inferred) explore `post-1328-a6b-dict-dissection` · STOP**
- Mechanism: packed-link `elim_aos` node layouts (16 B inline-5 AoS; 32 B packed-u16-link inline-15).
- Numbers: 16 B cuts L3-cold setup -3.0..-4.0 ms but elim_aos +8.3..+10.5 ms (46.42 -> 56.53 base; 43.53
  -> 51.81 JCC warm; 44.06 -> 53.61 JCC cold); 32 B packed +4..6 ms despite removing 266K inline 8..15
  rules.
- Binding cost: pack/unpack RMW and width shifts on the serial elimination pointer chain; tag 6..7 spills.
- Rescue: keep unpacked 32 B u64 AoS; pair with per-ch L1d dict + O(1) long hash (-> L93).

**L78 · [INV] · id (inferred) explore `opencells-text-rn-dissection` · STOP**
- Mechanism: OpenCells LIMIT in {2..32} to beat Segmented on text or r/n 0.10-0.21 Wikidata.
- Numbers: 0/15 text-L9, 0/27 text-l6a, 0/128 text-L1 blocks run Open; text [0.15, 0.21) m/n 0.43-0.50
  (1.94x Wikidata's 0.241), 100% refused by within_cap after a 0.25-0.45 ms/blk wasted scan (-> i9 text -9
  1.0359x); forced text: LIMIT=16 global minimum 10.97 ms (1.98x Seg) JCC / 11.96 ms (2.08x) base; 7Loop
  7.01 ms at 16.7 ns/step vs Seg 4.72 ns/row (inline16 50.5 KiB spills L1d beside 16 KiB slabs);
  LIMIT<16: ns 6,636 -> 54,328, A6b 1.35 -> 25.26 ms, words 3,156 -> 17,186, Wide 6-word links; LIMIT>16:
  A7 7.44 -> 10.17 ms; Wikidata [0.15, 0.21): 67% of retained rows are len<=2 runs, LIMIT 8 trims m/n -11%
  while doubling ns and A6b.
- Binding cost: construction explodes below 16, emission grows above; wasted admission scan.
- Rescue: OPEN_BAND 0.21 -> 0.15 to drop the within_cap tax (not closed); LIMIT is not a lever.

**L83 · [INV] · id `a6b-zero-rss-endpoint-build` (#1328) · STOP**
- Mechanism: edges-overlaid 32 B AoS + inline-7 u64 overlay_aos.
- Numbers: i9, 12 rounds, 40/40 parity; lazy wikidata/1 0.9737 [0.9703, 0.9771] (rule 1 PASS); mibz2 /4
  0.9703, /6 0.9754, /8 0.9778, /10 0.9617; CPU -2.4..-3.0%; rule 3 fails: lazy/1 RSS 1.0154 (+510 KiB),
  /4 1.0053, /6 1.0055; lazy/8 wall 1.0009 [0.9744, 1.0281].
- Binding cost: RSS rule in noise regimes (not a k x delta_w slab).
- Rescue: changed candidate under an ex-ante calibrated RSS rule (-> L93).

**L93 · [INV] · id `a6b-overlay-dict-rescue` (PR #1795) · STOP**
- Mechanism: overlay_aos + per-ch disjoint L1d dictionary tables + O(1) sampled long-word hash +
  zero-bounds-check setup.
- Numbers: i9, 12 rounds, 38/38 parity; lazy /1 0.9609 [0.9486, 0.9734]; mibz2 /4 0.9667, /6 0.9659, /8
  CPU 0.9709, wall 0.9790, /10 0.9818, lazy/8 0.9536; RSS inside calibrated bars (worst GM 1.0053); STOP on
  rule 3 points: runs/8 1.0102, pattern/1 1.0139, onebyte/8 1.0106 (CIs straddle 1), on corpora with 0
  Open-kernel blocks.
- Binding cost: a flat 1.010 point bar on cells the code never reaches (layout/noise).
- Rescue: `a6b-overlay-dict-route-scoped-rescue`.

**L95 · [INV] · id `permutation-constructor-golf` v7 · STOP**
- Mechanism: 128-row destination directory (instead of 32) in the BandBipartite sampled-cut labelled
  first-return constructor.
- Numbers: v6 product kept (FullShort 10.642 M visits, 425.0 KiB/block; LitOnly 11.033 M, 437.0 KiB);
  >=5% sort+census cut in 1/8 primary cells; seven 1.0-10.0% slower; three baseline C+E >1.02 (baseline
  EVICT64 FullShort 1.0641); sort/directory -2.6..-3.6 ms but census +2.1..+7.4 ms; scratch -18-19 KiB
  (`frontier/atlas/constructors/2026-12-01-band-bipartite-v7-coarse-directory.md:22-43`).
- Binding cost: coarser directory moves work into census; the constructor stays ~240-280 ms C.
- Rescue: cut v6's rank/materialisation allocations and passes.

**L96 · [INV] · id `permutation-constructor-golf` v9 · STOP**
- Mechanism: 1-bit B x A bitset register-buffered elimination + zero-`elim_fc16` pre-shifted wiring.
- Numbers: 4,550/4,550 vs v8; scratch -83.2..-89.2 KiB/b; native rank+wire 0.7545-0.8388, C 0.8811-0.9350
  (B4_lit_only C 249.64-250.08 ms); baseline B4 rank+wire 0.9361/0.9542, C 0.9770/0.9882; B2 WARM C 0.9506;
  native Delta C +105.35 ms over ctrl_fwd 144.73: rank 32.52 (30.9%), census+cut 31.78 (30.2%), wire
  excess 29.55 (28.0%), bsort 11.86 (11.3%); C+E 354.24 vs ctrl_fwd_4lane 259.96 ms
  (`.../2026-12-01-band-bipartite-v9-bitmask-elim-preshifted-wire.md:25-58`).
- Binding cost: construction (+105 ms over the uncontracted control); baseline %cl variable-shift
  contention (no BMI2) + JCC swing +10.9 ms. Derived: ~7.8 VM ns per retained row over control.
- Rescue: fixed shifts and a JCC control; the constructor must shed ~105 ms before visit savings pay.

## 5. Wiring / links (A6c and alternative link representations) (13.3 ms x1, 3.8%)

Cross-references: L32 (OutQ32 broke the SIMD wiring reader), L28 (A6c fusion 2.20x), L96 (pre-shifted wire).

**L23 · [INV] · id `permutation-patterns` · STOP**
- Mechanism: permutation-pattern encodings of the unchanged T.
- Numbers: 0/117 separable; flat 55.1% giant prime core; corr(h1/m) +0.989; LDS(T) > sigma on 112/117;
  2413/3142/4321/1234/2143 witnessed on 117/117; held-out P1_strict_run (274.7 KiB/b) 1.60-2.32x fwd /
  1.08-1.65x 4-lane (+74-93 ms mat); P2_mono_B16 (nLRuns/m 0.0158, 357.0 KiB/b) 1.02-1.44x / 1.14-1.40x
  (direct A6c 2.08-2.10x fwd).
- Binding cost: extra lookup latency/branches on the same 13.53 M visits; T has no exploitable pattern.
- Rescue: visit-reducing contraction only.

**L25 · [INV] · id `computational-permutation-structure` (O1) · STOP**
- Mechanism: labelled powers of LF or T as interval maps.
- Numbers: P_k/n 0.064 (k=1) .. 0.250 (k=32); visit parity needs k >= 9, where the piece table is ~5x
  Open's bytes (0/117 fit); on T, P_k(T)/m 0.552-0.736 for k=1-8 (pieces ~1.8 rows)
  (`.../computational-permutation-structure/results.md:25-49`).
- Binding cost: representation size: on T the pieces are rows; composition only adds pieces.
- Rescue: excluded at LIMIT=16 on Wikidata; reopens only if P_1(T)/m <= 0.25.

**L94 · [INV] · id (inferred) `return-bands-census` (registration 5a757dd8) · STOP**
- Mechanism: labelled first-return bands replacing the per-anchor edge table at width-rule anchors.
- Numbers: exact on 431 blocks x 6 widths; d = r - 1 proved; B = 0.83-0.98 r at every width while m
  triples; w=16: B = 0.544 m (14,438,638; OBSTRUCTION line m/3; no block below 0.436 m); 16 B/band = 2.17x
  the 4 B/anchor table (1.63x without navigation); singleton bands 10.9 M of 14.4 M; pays only once
  m >~ 4r (m/n >~ 0.29) (`frontier/atlas/products/2026-11-30-return-band-census.md:24-36`).
- Binding cost: bands track runs of L, so the table scales with r; contraction pulls the other way.
- Rescue: anchors whose walks re-anchor together (B << r at sparse m); or value a dense-anchor
  move-structure FL (B ~ r, ~1.15 B/row vs 4 B/row) as a different product.

## 6. Chase / tour (A7 walk) (42.6 ms x1, 12.1%)

**L20 · [INV] · id `ideal-permutation-structures` (Family 2) · STOP**
- Mechanism: row-renumbering conjugation of Open's return map (frequency/code order; cycle-order oracle).
- Numbers: F2a 1.001-1.017x fwd (null); offline F2b 0.621-0.710x fwd warm, beaten 2.4-2.7x by F1b
  contracted maps; 81.2% literal visit fragmentation.
- Binding cost: visit count, not vertex locality.
- Rescue: reduce visits. (Offline F1a: visits -66.5%, lit% 81.2 -> 6.5%, write amplification 2.75x ->
  1.37x, consumer 0.33-0.37x of 1-lane fwd and 0.49-0.53x of 4-lane; F1b: -79.5%, 0.24-0.26x of 1-lane fwd; i9-projected in
  2026-11 units (x4, 1 worker) F1a left +239..+267 ms of constructor headroom over the forward control,
  +163..+178 ms of consumer gain even vs 4-lane, `.../ideal-permutation-structures/results.md:17-28`.)

**L36 · [INV] · id (inferred) explore `w4-v3-mlp-layout-probe` · STOP**
- Mechanism: K>4 lanes, decoupled batch chase, 1-step pipelining, arena hoisting, Inline15Len (unchanged m).
- Numbers: 233/233 exact, 3.38-3.49 MiB scratch; coupled K=4 S=16 SLAB=32 KiB wins all 3 profiles
  (609.70 / 646.98 / 551.46 ms cold CPU); K=6/8/10 (eff_K 5.07 -> 7.68) +4.8..+14.4% (+10.8..+45.4%
  A6c+7+9); batch chase +56 ms at K=4, +8.2..+14.7% at K=8; all_fast hoisting fails on 23.3%/41.2% of
  rounds (6.43% LONG; +4.1..+20.7%); 1-step pipelining +3.8..+15.3%; S 16 -> 32 flat; Inline15Len neutral.
- Binding cost: register pressure (4K = 24..40 live scalars on 15 GPRs) + 4x segment closes; batch chase
  fills the 192-entry ROB and adds store-forwarding stalls; LONG words break fast paths.
- Rescue: less live state per lane (K=8 later wins with prefetch, L66).

**L64 · [INV] · id `forward-emission-adopt` · DO NOT ADOPT**
- Mechanism: unbounded Arena::pool disjoint-slab four-lane walk as default OpenCells.
- Numbers: i9 C6 n=16, 100% parity, 12/12 guards clean; wikidata/1 -15.38%, /6 -13.52%, /10 -3.51%;
  wikidata_rss_ok fails on all 5 counts (1W +1.72 MiB 1.0541x; 6-12W +4.89..+6.94 MiB 1.0890-1.1081x);
  wikidata/8 t_ci95_hi 0.9859 > 0.965 (13/16 wall median 0.9553; CPU -7.8%; 3 SMT scanner outliers).
- Binding cost: retained scratch: #1217 Arena::pool keeps ~32 x 32 KiB slabs per worker beside `out`.
- Rescue: bounded slabs (L74).

**L66 · [INV] · id `forward-lanes-mlp-and-prefetch` · STOP**
- Numbers: 4,680/4,680 exact; scratch 80/88/92 KiB; K=6/8 without prefetch +3.70..+5.61% (LLVM rolls
  K>=6); inline16 prefetch dominated (16.5 KiB L1d-resident); K=8 + 1-step `edges[next]` prefetch (92
  KiB/w, rld 70 -> 57): JCC L3-cold A7 -16.57%/-17.12% (-14.59/-15.03% E2E), JCC warm -18.49%/-15.69%,
  base warm -11.17%/-11.03%; base L3-cold -5.49%/-6.19% [0.908, 0.969] misses the >=12.0% gate.
- Binding cost: gate calibration + ~20% of A7 invariant 4 KiB chunk permutation/stitch; edges (avg 445.4
  KiB) sit in L3 after warm-up.
- Rescue: calibrated gate or zero-stitch streaming (`zero-stitch-k8-prefetch-lanes`). Shipped tour now has
  LANES = 8.

**L72 · [INV] · id (inferred) explore `walk4-spills-and-mlp-dissection` · STOP**
- Mechanism: 34 `Walk::run<4>` variants (spill cuts, cold/zero-memcpy LONG, batch guard, pipelined
  lookahead, T0/T1/T2 prefetch), <= 80 KiB/w.
- Numbers: 63/63 exact; W0 = 2,111/2,209 B, 81 rld / 33 rst; its 37 L1d stack ops/step hide in the 14-45
  cycle edges-load shadow; W1 spills 114 -> 139 (+1.18..+4.03%); cold LONG 1.71 M calls (+1.89..+4.49%);
  batch guard 23.3% mispredicts (+3.49..+8.45%); rolled zero-memcpy spills 62..67 but +5.01..+9.27%;
  unrolled spills 166 (+2.39%); pipelined spills 138..180 (+0.71..+4.15%); best W4a_t2 beats W0 in 0/4
  JCC cells, DISJ SLOWER base 8W (+2.58%, +4.63%).
- Binding cost: latency-bound on edges loads; any extra work outside the shadow (calls, mispredicts,
  spills) shows.
- Rescue: change visits or representation, not the loop body.

**L74 · [INV] · id `forward-emission-bounded-slab-rescue` (#1312) · DO NOT ADOPT**
- Numbers: i9 22f2d7d6, n=16, 34/34 + 544/544 exact; 10/11 clauses pass: wikidata/1 0.8773 [0.8751,
  0.8795] (-12.27%, instructions 18.34 B -> 15.36 B), /6 0.8732, /8 0.9187 (CPU 0.8999), /10 0.9175, /12
  0.9132; 6-12W RSS lower (-972/-722/-132/-462 KiB); fails only the wikidata/1 median-delta sub-clause
  +868.0 KiB > +512 KiB.
- Binding cost: ~900 KiB ready-block pipeline-buffer quantisation (base 11/2/3 vs cand 6/6/4 modes), not
  worker scratch.
- Rescue: quantum-aware RSS rule or composition with RSS savings.

## 7. Spelling / words / dictionary (part of spell+check 127.8 ms x1)

**L15 · [INV] · id `rauzy-output` Idea 2a/2b · KILL**
- Numbers: SLP expansion into `out` via `copy_within` 1.077-1.080x slower than flat L2 spelling (DFS
  1.556-1.562x); trimming 32.3% memo_dedup_slack neutral (0.998-1.012x; 42 KiB fits L2); dropping contents
  dedup caps +0.7-1.0%.
- Binding cost: dependent nested copies at emit time cost more than one flat L2-resident table read.
- Rescue: none for SLP-in-emit (`bidi_pre_shifted` passed, then superseded by forward emission).

**L35 · [INV] · id (inferred) explore `direct-literal-4lane-emit` · STOP**
- Mechanism: direct-literal branches and literal-stripped inline16 in 4-lane forward A7.
- Numbers: 233/233 exact; 26.57 M steps: 81.58% 1 B literals (streak 8.81), 11.99% 2..16 B, 6.43% LONG;
  44.59% all-4-literal iterations (streak 2.66); compact dict 17.58 -> 13.33 KiB/blk; lit_branch_per_lane
  +10.7..+12.4% warm / +6.5..+7.6% cold; lit_all4_fastpath +20.3..+23.5% / +12.6..+14.5%; lit_streak_inner
  +35.6..+39.0% / +27.0..+31.6%; lit_plus_compact_dict +9.5..+12.1% / +7.3..+10.5%.
- Binding cost: mispredictions: shipped `inline16[code]` folds 93.57% of steps into one predictable branch
  in the shadow of the 4-lane edges misses; splitting at code<256 (81.6/18.4%) or all-4 (44.6/55.4%,
  H 0.992 bits) flushes the ROB and kills MLP.
- Rescue: branchless levers (higher K) or visit-reducing contraction (not closed).

## 8. Settle (RLE1 / CRC, A9)

**L19 · id `single-pass-rle1-crc` · STOP**
- Numbers: L1d-hot PCLMULQDQ CRC 61.8 ms + AVX2 scan 42.0 ms = 72.3% of L3-warm A9 (143.5 ms) -> -27.7%
  ceiling (< 35% gate); 726 MiB unavoidable compaction writes (89.4% extra==0, first_mut_run p50 5.5%);
  shift>0 on 59/431 blocks (25.3% B); min_grown>=0 on 12/431; best in-place A9 -3.52% warm / -6.12% cold
  native, writes -20.8% (916 -> 726 MiB), <=0.6-1.7% of 8-10W worker CPU; out-of-place +13.6..+56.1% and
  doubles worker L3 footprint (0.86 -> 1.72 MiB).
- Binding cost: CRC + run-scan floors and compaction writes; out-of-place footprint.
- Rescue: none; settle floor is CRC + scan + stores.

**L30 · [INV] · id `forward-rle1-crc-fusion` · STOP**
- Numbers: 13,360/13,360 exact; 1-lane fused emit+RLE1/CRC -73..-96 ms warm / -180..-186 ms cold i9 vs
  4-lane unfused (4-lane MLP is worth +155-175 ms vs 32-43 ms of removable A9); -11..-23 ms cold even on
  contracted F1b/F4a; inline RLE1 FSM + WordMeta (0.24% run-bearing words, 5.25 ms build) -18..-80 ms
  (1-lane), -126..-205 ms (4-lane); 4-lane stitched fusion moves 74.9% of output (86.4% of lanes change
  length; 598.9 MiB on x4), write cut -18.6% (<50%), timing -23..+11 / -21..+9 ms.
- Binding cost: fusion forfeits MLP or adds per-step FSM work and stitch memmoves.
- Rescue: zero-stitch 4-lane vectored in-place tile fusion (passed as `forward-rle1-crc-vectored-build`).

**L47 · id (inferred) explore `crc32-bzip2-dissection` · STOP**
- Numbers: 740,169/740,169 exact; 256-bit vpshufb + vextracti128 12.0 P5 uops/64 B (-1.6..+8.0%); shallow
  rings 1-slot -0.8..+3.1%, 2-slot +0.1..+2.8%, 512 B strip -1.7..+0.9% (16B-from-32B forwarding);
  `u64::from_be` re-vectorised onto Port 5 (16 P5/64 B, +29..+32%); asm movbe 8.0 P5/64 B but 45 ins/64 B +
  16 scalar stores/128 B (+38.2..+48.0%); hybrid +1.0..+4.0%.
- Binding cost: Port-5 shuffles; store-to-load forwarding.
- Rescue: the passing 8-slot 1024 B vpshufb ring + 8-lane vpclmulqdq + zero-table Barrett (10.0 P5/64 B;
  -16.1..-18.1% isolated, -7.3..-7.9% x4 A9) -> L60, L67.

**L50 · id (inferred) explore `rle1-2load-filter` · STOP**
- Numbers: 101,234/101,234 exact; un-unrolled 32 B m1 +1.0..+7.4% sparse; 1-load vperm2i128+vpalignr 2 P5
  uops/32 B (12.5-13.7 vs 17.3-19.8 GB/s), -0.2..+13.9%; inline small copy (<=64 B) / fill (<=32 B) text
  +6.1..+14.1% (length mispredictions).
- Binding cost: per-chunk carry/branch overhead; Port 5; length-branch mispredictions.
- Rescue: the passing 128 B-unrolled 2-load find_runs + raw-AVX2 unrle (wikidata A9 -9.2..-11.0% warm)
  -> L82, L85, L89, L90.

**L57 · [INV] · id (inferred) explore `open-lanes-spelling-and-b5-dissection` Track A · STOP**
- Numbers: 233/233 + runs exact, 8 arms; scalar safe fused RLE1+CRC over ordered 32 KiB slabs +87.3%/
  +57.9% base, +55.4%/+33.2% JCC vs stitched AVX2 unrle + PCLMULQDQ; `get_unchecked` walk <=0.23% cold
  (-22.10% vs -22.96%; -18.95% vs -18.72%).
- Binding cost: scalar per-byte settle; bounds checks were already free (per-lane Box<[u8; 32768]>).
- Rescue: AVX2 2-load scanning mandatory; L3_disjoint_safe (-17.1..-23.0% walk) admitted.

**L60 · id `crc32-avx2-ring-barrett-build` (PR #1179) · STOP**
- Numbers: 21/21 same bytes, B5 sound; Zen 4 wikidata 4t -2.0%; RSS >1.005x on 5 cells (text 4t +2.2%,
  pattern 1t +0.9%); prefetch variant missed on Zen 5; CI CRC stage -0.6%.
- Binding cost: Intel-only Port-5 gain invisible on Zen + RSS point bounds.
- Rescue: i9 paired with calibrated RSS (L67).

**L67 · id `crc32-avx2-ring-rescue` (PR #1295) · STOP**
- Numbers: i9, 16 rounds; wikidata x4 1W wall 1.0025 [0.9915, 1.0137] vs <=0.985; 1T worker station -1.0%
  [-1.5, -0.5], scanner -0.3%; VM station prices predicted ~-5%; CI wikidata/1 +1.0%, text/2 +3.7%.
- Binding cost: CRC is ~1% of i9 worker time; the VM price overstated the share ~5x.
- Rescue: none ("do not re-run this arm").

**L75 · [INV] · id `lanes-zero-stitch-l6a-build` / explore `lanes-postwalk-fusion-dissection` · STOP**
- Numbers: 233 blocks (199.98 MiB), 84/84 E2E parity; 050acb79's base win (-3.2..-4.3%) was ~90% walk
  mod-32 alignment; held fixed it saves -1.37 ms cold / -2.87 ms warm (49,365x vzeroupper + memcpy@GLIBC on
  4 B seam copies, 40,100 (81.2%, 156.64 MiB) in-place evictions, 6,114 spills, 661 reallocs); clean 126 B
  kernel -15.51% post-walk (67.07 -> 56.46 ms), 2.4 ms from the disjoint floor (49.10 vs 46.70; CRC alone
  20.32 ms) -> headroom ~1.0-1.2% E2E; 5/5 JCC cells fail; SLAB 8/16 KiB +14..+61 ms base walk (L1d).
- Binding cost: residual above the CRC+scan floor is small; alignment luck; L1d for slabs.
- Rescue: none for chunked post-walk fusion; keep SLAB=4 KiB, ANCHORS=16.

**L82 · id `rle1-2load-filter-build` (PR #1567, df6c129a) · STOP**
- Numbers: CI RLE1 stage -56.5% wikidata; text 1T -5.9%, 2T -3.7%; wikidata 1T -1.8%; random +2.6% 1T,
  +5.1% 2T, +3.9% 4T (RLE1 is 0.6% of random); runs 2T RSS +0.6%.
- Binding cost: guard regression of unclear cause (layout suspected).
- Rescue: discriminator (L85).

**L85 · id `rle1-2load-random-discriminator` · STOP**
- Numbers: placebo vs base on EPYC 7763: random +1.9% (+0.2, +3.6) 1T, -1.3% 2T, +1.9% 4T; layout <=~1.9
  points at 1T; placebo also flags records +1.2%/+3.2%, scanner +1.2% with nothing dispatched.
- Binding cost: attributed to the mechanism by rule; CI's layout/noise floor sits near the 2% bar.
- Rescue: split arms (L89, L90).

**L89 · id `rle1-2load-split-arms` arm a (find_runs only) · STOP**
- Numbers: RLE1 stage -0.4% (-1.7, +1.0); RSS 4T random +1.8%, text +3.2%; untouched MTF+RLE2 -7.0%.
- Binding cost: no gain to ship. Rescue: none.

**L90 · id `rle1-2load-split-arms` arm b (raw-AVX2 unrle only) · STOP**
- Numbers: RLE1 stage -56.9% (-57.0, -56.7), stage total -2.3%; text 1T -8.8%; wikidata 1T -2.6%; random
  +2.03% 1T, +2.71% 2T; 0/327 functions keep 64 B alignment vs base.
- Binding cost: guard regression with layout not held fixed.
- Rescue: same-binary run-time switch (`rle1-unrle-runtime-switch`).

## 9. Output memory / first touch / placement / allocator

None of these attacks the fresh-output first touch of today's `decode_parallel` (41.3 ms x1 inside
spell+check). Relevant facts: L56 (clear+resize of an unrecycled buffer 19.7-25.4 ms, 3.1-3.3%), L53 (55-65%
of cold i9 T_fixed is 4 KiB faults), L52 (THP null on the production route, +RSS), L88 (mmap churn).

**L40 · id (inferred) explore `python-binding-dissection` · STOP**
- Numbers: chunked drop RSS 436.2 -> 434.9 MiB (-0.3%), CPU +3.22%; single-buffer writer RSS -37..-46%,
  wall -14..-40%; readinto -0.4..-2.0% CPU, t=4 RSS +13.6%.
- Binding cost: glibc raises M_MMAP_THRESHOLD above 900 KiB after the first free.
- Rescue: single-buffer writer.

**L51 · id (inferred) explore `read-io-and-block-framing-dissection` · STOP**
- Numbers: Seq::read_to_end -8.1% / -6.1% CPU (<10%); zeros_100m -48.7..-50.5% CPU; mremap + demand
  paging make Vec growth zero-copy (reallocs 9 -> 1: VmHWM 227.9 vs 227.9 MiB, minflt 59,853 vs 59,852);
  Vec<Vec<u8>> + concat +45.6..+48.4% wall t=4; 0 restart cost over 50-200 streams; fixed 131072
  threshold: keeping syms cuts multi-stream scan -32.3..-35.6% CPU; framing 0.8-1.5% base.
- Binding cost: nothing material; allocator threshold dynamics.
- Rescue: ~25 + 3 LOC cleanups only.

**L52 · id (inferred) explore `page-layer` · STOP**
- Numbers: pinned 1T W 1.0044 [0.981, 1.027], S 1.0035 (null); t>=8 ~100 mprotects, ~18k faults per
  839 MB; THP 8T RSS 1.019x, 2-4T 1.05-1.07x.
- Binding cost: no fault churn to remove; THP costs RSS.
- Rescue: none on that route.

**L56 · [INV] · id (inferred) explore `open-lanes-spelling-and-b5-dissection` Track B · STOP**
- Numbers: non-A6a/b/c/7/9 overhead 0.64-1.24% of W_open (4.04-8.23 ms); recycled `out.resize` 0.00 ms
  (POOLED_FROM=64 KiB preserves `out.len()`), counterfactual clear+resize 19.7-25.4 ms (3.1-3.3% L3-cold);
  finish() + image_order 4.03-4.22 ms; within_cap 0.00-4.01 ms.
- Binding cost: small share; buffer preservation is load-bearing.
- Rescue: none (inference: fresh output pays the clear/first touch unless placement avoids it).

**L88 · id `input-window-rss-trim` (PR #1660) · STOP**
- Numbers: i9, 16 rounds, 36/36 parity; wikidata RSS 0.491x 1W, 0.607-0.670x 6-12W; no primary slower
  (8W 0.982x); pattern/8 1.0912x [1.0690, 1.1138] fails.
- Binding cost: 512 KiB chunks leave per-block syms/output/tt buffers mmapped and unmapped once per block
  (67/42 mmap/munmap vs 41/16; a fixed 4 MiB threshold restores 39/15).
- Rescue: recycle those buffers (`input-window-rss-trim-rescue`).

## 10. Scheduling / threads / parallel

**L9 · id (inferred) `pooled-scan` (#942) · KILL**
- Numbers: PC/C upper 0.876 (8) / 0.906 (9) vs bars 0.867/0.864; capture 0.52/0.48; P/none 1.052 at 8,
  0.936 at 10; forecast 172-175 ms vs measured 207.5/195.2 ms
  (`docs/journal/2026-11-24-algorithm-level/pooled-scan/results/README.md:16-37`).
- Binding cost: moved ~175 ms of A2+A3 onto workers that were the binding station below the knee.
- Rescue: scan only from slack, or after workers get cheaper; today's `par-fused` pools scanning.

**L10 · id (inferred) `ideal-parts` floor (#931) · not supported**: memory is not a third station at 8-10
workers; with the oracles' copies gone the floor is flat from 8 to 10.

**L11 · id (inferred) `ideal-parts` floor (#931) · closed**: plumbing between parts ~5 ms at every count.

**L17 · id (inferred) explore fold-chain-and-pipeline-edges · null**: drain idle 0.01-0.47 ms summed at
k=6-10; startup ~1.4-1.5 ms a worker (0.70% of 8W wall).

**L27 · id (inferred) explore `eight-worker-coupling` · closed**: ~2.15 ms of the 8-9 ms gap is in_maint
(owned by #857); post-#857 ~7.5 ms gap with ~4.5 ms floor (2.19 ms block variance/drain, 1.22 ms spawn,
~1.1 ms handoff); unowned ~2.5 ms (1.6%): ~1.21 ms runt-exempt slots, ~1.35 ms smaller initial 4 MiB
feeder chunk (`src/read.rs:13`); inline runt decode +1.12 ms.

**L33 · [INV] · id (inferred) explore `cooperative-decoder-dissection` · STOP**
- Numbers: unreachable on <=10 cores (`plan_with` returns Plan::Workers at L3578/L3585); 0.37-0.73x of 1t
  OpenCells on wikidata (3.07 vs 8.22 ms 1-block) because Cooperative never runs Open; non-Open serial
  stages 61.5-80.8% of k=2 wall; parallel LF build + TILE=256 staged walk + AVX2 assemble cut inversion
  -13..-33% but full-block wall only -5.2..-6.2%.
- Binding cost: Amdahl on serial non-inversion stages; no Open.
- Rescue: n/a for Wikidata.

**L53 · id (inferred) explore `parallel-lifecycle-ramp-drain-teardown` · STOP**
- Numbers: progressive first chunk: 4 reallocs, wikidata RSS +7.1..+10.8%, random t=8 +7.68%; uniform
  512K/1M CHUNK mixed (+0.4..+7.2%); async drop ~1.0-3.5 ms; 55-65% of cold single-process i9 T_fixed
  (16.13 ms at 8W, 26.8% of 60.15 ms) is 4 KiB minor faults (13,050-21,063).
- Binding cost: reallocs and page faults.
- Rescue: persistent DecoderPool / sysfs cache (admitted elsewhere).

**L63 · id `delivery-l3-working-set` · STOP**: scanner pinned A2+A3 169-177 ms; ready avg 0.36 -> 1.55
MiB, hwm 6 -> 16.3 MiB; workers idle 5-25 ms; 9-10W inflation is SMT sibling sharing (slowest workers
1.3-1.7x per block); a cap saves <=2.9% of 10W wall vs the 4.0% gate; never binds at 8 (hwm <=8.6 MiB).

**L76 · [INV] · id (inferred) explore `coop-single-block-dissection` · STOP**: Plan::for_threads unreachable
(`src/parallel.rs:3763-3788` then); #1312 1T OpenCells beats Cooperative<2> 2.24-2.67x CPU, 1.58-2.03x
VmHWM (6.60-22.65 vs 17.32-53.06 ms); team_* +11..+49% CPU off Wikidata; C1_lf_safe +34.0..+67.7%,
C2_fused_post +74.6..+121.9% inv+rle. Binding: duplication + safe-walk overhead. Rescue: routing, not coop.

**L81 · id `trim-at-measured-kstar` · STOP**: 10T pinned 8/32 vs 7/28: wikidata-x4 0.9109 [0.9056, 0.9162]
but text 1.0639 [1.0199, 1.1098] and memory 1.066-1.145x on every corpus. Binding: text regression + memory.

**L86 · id `plan-schedule-and-lazy-threshold` (#1282) · STOP**: 20/22 gates; 5T pinned 0.8612x (bar
<=0.85x); unpinned 8T RSS 1.0213x (bar 1.02x) on a dispatch-identical cell; 7T 0.6701x, 9T 0.9154x pass;
dispatch-identical cells span RSS 0.986-1.021x (the noise floor).

**L92 · id `multistream-head-split` · STOP**: split(c=10)/decode_parallel(9) text 1.153 / 1.396; wins only
at c=2 (0.61-0.74); Wikidata 1.30-1.40 at c=10; text piece thread-ms 2.4x from c=2 to 10 (concurrent
fallback walks); Wikidata's serial in-order append 137-147 ms; zero-copy head+decode only ties (0.96-0.98).
Binding: serial output placement + walk contention.

## 11. Fallback routes (Segmented / Column / Cells)

Wikidata x4 has almost no bytes here: x1's 198 non-Open blocks average 45 B (0.004%, L46).

**L29 · [INV] · id `segmented-fallback-dissection` · STOP**: KKP 2-step fused LF2 (u64); 78/78 exact; walk
-15.0..-15.7% (120.9 -> 101.9 ms base) but build_lf2 3.9-4.2x (75.1 -> 289.4; 73.4 -> 308.4 ms) from 256
streams of `ll[s]` reads + 256 KiB ftab2 + 7.2 MiB u64 writes: total +104.5..+121.4%, +3.6 MiB/worker.
Binding: construction. Rescue: a 2-step table built at 1-step cost.

**L44 · [INV] · id (inferred) explore `bwt-segmented-dissection` · STOP**: room_segments<32, PF_L1, true> at
the optimum for 32-bit LF; L in {12,16,24} +10.9..+33.1% (lost MLP); {40,48,64} neutral, pattern
+7.8..+14.9%; PF_L2 +3.6..+15.9%; SEG=256 +0.4..+8.7%; cmov x8 +2.8..+10.9%; transposed tile +4.2..+27.8%;
vpgatherdd +17.4..+41.4%. Binding: MLP saturated on unchanged LF. Rescue: post-walk fusion / build_lf (L65).

**L54 · [INV] · id (inferred) explore `eager-cells-and-seq-open-dissection` · STOP**: pre-#1110 Seq(Cells)
0.8505 s / 28.6 MiB beats Seq(OpenCells) +12.08% and OpenR2Cells +9.21% [+2.38, +16.50]; R2_2tier_m22
footgun: 9 refused blocks allocate a permanent Segmented tt 7.03 MiB + 4.14 MiB per worker. Rescue: after
#1110 + an RSS-safe cap (Open+#1110 -2.0/-5.0/-10.9% at t=1/2/3).

**L55 · [INV] · same evidence · STOP**: run_fed.rs is test-only; EagerCells 1.75-2.4x RSS (17.16 MiB/w);
85-88% of Cells invBWT (~445-485 ms, 20.46 M steps at 22-24 ns/step) in a tight 228-insn loop;
write_owned ~71 ms (GOT memcpy twice per arena leaf over 6.34 M rules) caps gains at ~2.5-3.5% (<5%).

**L65 · [INV] · id `segmented-fused-postwalk` (PR #1183) · STOP**: CI text -4.2/-8.9/-6.7% (1/2/4T),
runs/onebyte -7..-20%, wikidata faster everywhere; blocked by <=1.02x RSS points (pattern 4T +4.3%,
wikidata 2T +3.0%; re-run pattern 4T -0.6%, bimodal queued-output jitter); real cost random 1T +1.5..+2.2%.
Binding: RSS point bound in noise. Rescue: L77.

**L71 · [INV] · id (inferred) explore `column-dissection` · STOP**: 0 Column blocks on wikidata/text/prose/
elf/runs/pattern/onebyte; random 18/18, records 22/22; Column: serial mtf 62.1-66.7%, room_segments
22-26%, build_lf 7.8-8.0%, post-walk 3.8-4.3%; best zero-ll stack -4.21%/-3.25% random, -0.66%/-0.95%
records (3.6 MiB u32 tt RFO inside MTF absorbs ~12-17 ms of build_lf's 25-29 ms); ~-1.5%/-0.4% on i9 1W
under the 0.45x prior, 0% at >=4W. Binding: MTF dominance + RFO. Rescue: vpermb MTF or scanner levers.

**L77 · id `segmented-fused-postwalk-rescue` (PR #1311) · STOP**: one CI run (800 MHz runner): text 1T
-3.7% (-11.0%, +4.1%) not wholly below 1; text 2T -11.1%, 4T -5.7%; runs -6.9/-20.7/-16.9%; random within
noise; B5 never done. Binding: noise on the primary cell. Rescue: `segmented-fused-postwalk-powered`.

**L87 · id `segmented-scratch-rss-trim` gate 3 · STOP**: flat 512 B chunk arena + tt reserve cap; exact,
unsafe -26, no CPU cost; RSS bars fail 4/6 (records/1W 0.883, random/1W 0.885 vs 0.88; text-x4/8W 0.912,
records-x4/8W 0.874 vs 0.86); ~3 MiB/worker saving holds but the control shrank (text/1W 23.3 -> 17.9 MiB).

**L91 · [INV] · id `fallback-walk-footprint` Q2 · STOP (never built)**: i9 text 10 vs 8 pinned cores
task-clock 1.343 [1.243, 1.373], wall 1.108 (6-worker control 1.008); not L3: L3-miss stall 1.218 (11.0% of
the added task-clock); instructions 0.997, L1D misses 1.001, LLC misses 0.967; non-L3 memory stall 1.565
(~64% of added CPU): each L1 miss costs more under ten concurrent walks. Rescue: name the source first.

## 12. Other (modelling, reading, process, build flags)

- **L5 · network-calculus port · KILL**: strict bounds 3.2-3.5x the wall, blind to the k=8 crossover.
- **L6 · uiCA port · KILL**: -28.8% on the Huffman loop; wrong sign on PR 870 (cannot see the L1d spill).
- **L7 · [INV] · surface_dynamics port · KILL**: no induction-order budget to serve (L4).
- **L8 · GRH squeeze as template · STOP**: no move maps onto a quantity mibz2 measures.
- **L12 · log-additive slowdown predictor · refuted**: stage 2b's joint slowdown fit the max model.
- **L22 · lease commits under git's configured identity · STOP**: a cloud global identity can be an AI
  one; repository-local identity required (#996).
- **L48 · `jcc-aligned-release-build` (#1119) · STOP**: i9 (Comet Lake-S stepping 5), .text +2.94%,
  2,254 -> 0 unfused 32 B crossings; wikidata/1 1.0065, /4 1.0045, /8 0.9242 [0.7860, 1.0868] (RSS
  1.0227x), /10 1.0226; pinned 1T W 333.48 -> 342.65 ms (+3.05%): the stepping carries the silicon fix.
  Keep the flag only as a VM measurement control.

---

## Live lessons (recurring cost mechanisms)

| # | mechanism that consumed the gain | rows | sharpest evidence |
|---|---|---|---|
| 1 | **Construction costs about the walk it shortens.** Any extra per-row pass costs ~one visit; contracted maps lose to their constructor | L13, L21, L24, L26, L28, L29, L95, L96 (also L4, L14) | 4.9-5.8 ns/row per gather round = one 4-lane visit (L26); contr 108-113 ms vs 69-72 ms A7 gain (L24); post-A6c pass 394-408 ms (L21); v9 still +105 ms over control (L96); build_lf2 3.9-4.2x (L29) |
| 2 | **Wikidata's literal/singleton structure** caps re-encodings and run/band-space selection | L14, L20, L23, L24, L25, L26, L35, L94 | 81-82% literal visits at every LIMIT (L14); 76.45% of thin runs w=1 (L24); T pieces 1.8 rows (L25); B ~ r (L94) |
| 3 | **Data-dependent branches** (class/length splits) mispredict, flush the ROB and kill MLP; their branchless forms cost more stores | L31, L35, L50, L58, L72, L73, L28, L18 | 93.57% one-branch inline16 vs 81.6/18.4 split (L35); 13.65% literals in 17..32 (L73); 67.7% lane terminations (L28) |
| 4 | **Bookkeeping per step/visit** (hash, heap, FSM, prefetch, pipelining) outweighs the work saved | L4, L16, L30, L36, L72, L26 | 24.6 ns/step vs +4.9 ns budget (L4); inline RLE1 FSM -126..-205 ms (L30) |
| 5 | **Register pressure** (live lane state, 15-16 GPRs) | L36, L43, L72, L37, L58, L66 | K=6/8/10 spill 24-40 live scalars (L36); spills 114 -> 139/166/180 (L72) |
| 6 | **L1d (32 KiB) / L2 (256 KiB) capacity cliffs** for tables, slabs, records | L18, L43, L69, L84, L37, L75, L78, L26, L14 | 6 x 8 KiB roots = 48 KiB (L69); 16 B records 1.8 MB/block spill L2 (L26) |
| 7 | **MLP is the asset**: designs that serialise or flood the ROB lose to multi-lane walks | L16, L30, L36, L44, L72, L26, L28 | 4-lane MLP worth +155-175 ms vs 32-43 ms of A9 (L30); batch chase fills 192-entry ROB (L36) |
| 8 | **Breaking a downstream vectorised kernel** | L32, L28, L59 | OutQ32: A6c +94..+118 ms (L32); wire_dual_space 2.20x (L28) |
| 9 | **Small stage share** (share x cut < bar) | L4, L14, L15, L16, L33, L37, L45, L55, L56, L67, L71, L73, L75, L80, L46, L63, L27 | 1.41% ceiling (L4); CRC ~1% of i9 worker (L67); x1 admission scan 0.3% (L80) |
| 10 | **Late refusal / admission blind to a cost** pays wasted work and fallback | L59, L78, L79, L68, L54 | text +47% from late fold refusal (L59); runs 1.405x from RLE1 blindness (L79) |
| 11 | **Retained footprint / RSS** at 8-10W (hot working set vs L3) and RSS gates | L42, L45, L64, L74, L83, L81, L54, L55, L87, L88, L60, L62, L65, L89 | +524-546 KiB/w (L42); Arena::pool slabs (L64); +868 KiB quantisation (L74) |
| 12 | **Layout / JCC alignment** moves untouched kernels by gate-sized amounts | L3, L31, L45, L46, L48, L75, L85, L90, L93, L96, L82 | guard 1.105 with zero entries (L3); ~90% of a win was alignment (L75); 0/327 functions aligned (L90) |
| 13 | **ABI/codegen hazards**: vzeroupper, cold calls, YMM/XMM spills, GOT memcpy | L2, L46, L58, L75, L72, L55, L47 | any cold call in Pass 2 +25..+80% (L58); 49,365 vzeroupper+memcpy (L75) |
| 14 | **Port 5 / shift ports and vendor divergence** | L31, L47, L50, L62, L60, L96, L3 | vpermq 2 -> 5 cycles on Zen 3 (L62); %cl shifts without BMI2 (L96) |
| 15 | **Store-to-load forwarding stalls** | L47, L58, L36, L96 | 16B-from-32B forwarding (L47); ~35 RMWs/word removed (L96) |
| 16 | **Allocator and page faults** (glibc dynamic mmap threshold, 4 KiB faults, zeroing) | L40, L51, L52, L53, L56, L88, L45 | clear+resize 19.7-25.4 ms (L56); 55-65% of cold T_fixed in faults (L53) |
| 17 | **Work moved onto the binding station** does not shorten the wall | L9, L61, L63, L92, L27 | pooled scan 1.052 at 8 (L9); seam cut only where the scanner binds (L61) |
| 18 | **Gate- or noise-limited STOPs** (mechanism not refuted; advantage unruled out) | L2, L41, L60, L62, L65, L66, L74, L77, L82, L83, L86, L87, L89, L90, L93, L96 | missed by 0.0042 CI (L41), 0.0006 (L96 baseline), one RSS sub-clause (L74) |

**What this implies for an inversion round on today's direct route (derived, screening only).** The chase
costs ~1.60 ns per visit over 26.57 M visits. A visit-reducing contraction at F1a's offline cut (-66.5%)
removes ~28 ms x1 of chase at today's per-visit price; part of the 72.8 ms non-floor spelling may also fall
(F1a halved write amplification, `.../ideal-permutation-structures/results.md:18`), unpriced here. On the
chase alone, clearing the 10.58 ms bar leaves the constructor
<= ~17.7 ms x1, i.e. <= ~0.67 ns per retained row, or <= ~1.0 ns per removed visit. Every constructor
priced in this slice costs 4.9-30 VM ns per retained row (L26 4.9-5.8 per round, L24 ~8.0-8.4, L96 ~7.8
over control, L21 ~29-30); even at a 0.45x VM-to-i9 compute prior (L71) that is 2.2-13.5 ns. A credible
body therefore has to be sublinear in m or fused into a pass that already visits each run or band (L26
rule), produce shared words (L26, L13 XB-SLP), keep random accesses <= m (L13), keep the tour's MLP (lessons
3 and 7 above), and not break vectorised wiring (L32, L28). The budget shrinks as the tour gets cheaper:
L26's own falsifier (a gather round <= 0.15 of a 4-lane visit, 4.9 VM ns then) becomes <= ~0.24 ns per row
per round if the ratio carries to today's 1.60 ns/visit, i.e. a streaming pass, not a gather. L13's XB-SLP
(0.9540x whole decoder at 1W, 0.9789x at 4W) shares rules between consecutive blocks, which `decode_parallel`
places on different workers; that dependency is unpriced.

## Pricing errors recorded in this slice (forecast vs measured)

- L67: VM station prices forecast ~-5% of worker time for the CRC ring; i9 measured -1.0% [-1.5, -0.5].
- L9: pooled-scan design forecast 172-175 ms at 8/9 workers; measured 207.5/195.2 ms.
- L68: the VM's 2 MiB L2 manufactured a 1.17-1.20x block-size loss (#1355) absent on the i9.
- L42 -> L45: #1053's 8W collapse first priced as an L3/RSS cliff, re-attributed to JCC + L2 eviction.
- L75: a -3.2..-4.3% base win was ~90% mod-32 alignment.
- L3: a 1.105 guard regression on code that never ran (layout).
- L48: a JCC flag that helps Haswell VMs costs the i9 +3.05% worker time (silicon fix present).
- L60, L62: Intel Port-5 / shuffle gains invisible or reversed on Zen.
- L80: callgrind instruction cuts (0.944-0.995) invisible in wall time.
- L85: a placebo shows CI's layout/noise floor ~2%, the width of the gates.
- L13: BSAC's i9 benefit projected from L2-size ratios, never measured in this slice.

## Not covered

- Rows 97-285 of dead-ends.tsv (slice b and beyond).
- Evidence opened only where the row was ambiguous: neon-teamwork-paradigm (L13), rauzy-census results and
  results-2 (L4, L14-L16), dated-mtf README (L3), bwt-digram-return-map, computational-permutation-structure,
  ideal-permutation-structures, bwt-contraction-rescue (L20-L28), return-band census (L94), constructor v7/v9
  receipts (L95, L96), unit-price-drift README (L79, L80), pooled-scan results (L9), multi-symbol Huffman
  (L18). All other entries rest on the row text alone.
- No number was reproduced; no timing or build was run; claim ids marked "inferred" were not checked
  against each claim's toml.
- Current-code relevance was checked only through Cargo.toml feature comments and two lane constants; I
  did not verify which rows' mechanisms have since shipped, except where the row or DECODER.md says so.
