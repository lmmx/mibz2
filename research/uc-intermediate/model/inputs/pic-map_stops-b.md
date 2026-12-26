# Prior STOPs, slice b: `frontier/dead-ends.tsv` lines 97-191

Mapping worker report for `explore--paid-inversion-climb` (map/stops-b). Read-only; no timing, no
builds, no claims.

## Provenance and conventions

- Source: `frontier/dead-ends.tsv` at origin/master `10ffe9de` (2026-12-24 14:26Z), 285 lines.
  Slice = lines 97-191 (1-based, header = line 1): **95 rows**, every one read in full
  (`awk 'NR>=97 && NR<=191'`). `Lnnn` below is the line number in that file; all numbers in a row's
  "Numbers" item come from that line unless another file:line is given.
- Verdicts in the slice: 85 STOP, 5 KILL (L186, L188, L189, L190, L191), 2 FAIL (L117, L119),
  1 SCOPED (L140), 1 UNRESOLVED (L175), 1 `null` (L111).
- **Five rows were added on 24 Dec under the 0.5.35 `10t_direct` model** (the campaign's own price
  frame; git blame): L102 (#4009), L136 (#4013), L137 (#4011), L138 (#4005), L146 (#3993). Every
  other row predates the shallow-clone boundary 063281e5 (2026-12-23) and was priced against older
  routes (four-lane Open, OpenCells, Qbase, Segmented, eager Cells) or older releases.
- Evidence opened to settle the binding cost where the row was ambiguous (paths from repo root):
  L97, L98, L100, L102, L105, L112, L125, L136, L137, L138, L143, L146, L156, L165, L167, L168,
  L175, L176, L180, L187 (follow-up state), plus the `derived column` context page for L114-L128.
- `[INV]` = the row concerns exact inversion (Pass 1 through spelling, or an alternative inversion).
- Units are as in the source. "x1" = one copy of `wikidata.bz2` (431 blocks, 233 Open blocks,
  209.7 MB); "core-ms x4" = the 0.5.35 model's CPU units on Wikidata x4 (3% = 50.63 core-ms net,
  10 GB/s = 723.39 core-ms net; research/composition-probes/ordered-phrase-column/README.md:43-44),
  roughly 4x the campaign's x1 CPU ms. VM = 4-vCPU (sometimes 2-vCPU) Xeon cloud VM; i9 =
  i9-10900K. Ir = retired instructions.
- Binding-cost labels used throughout: CONSTRUCTION (building/acquiring a new intermediate),
  ELIMINATION (the shared n-m row elimination), SPELL-LF (byte-by-byte LF spelling steps),
  INSTRUCTIONS, BOOKKEEPING (per-run/per-visit/per-piece overhead), MISPREDICT, SPILLS, DRAM/FOOTPRINT,
  CAPACITY (L1d/L2), FIRST-TOUCH, NO-HEADROOM (target already cheap or latency-hidden),
  STRUCTURAL (census shows the needed structure is absent), GATE/LAYOUT (bar, alignment or codegen,
  not mechanism), HAND-OFF/SPAN (parallel split moves span, not work), PRICING-ERROR.

### Rows superseded or rescued after the STOP (checked against later records)

| row | later state | source |
|---|---|---|
| L105 A6a fast first pass (gate-bound STOP) | **ADOPTED** as V2 on the i9, 2026-12-07 (Wikidata wall 4T 0.8968, 8T 0.9468, 10T 0.9699, 12T 0.9459); `Slot8` now in `src/open.rs:406` | frontier/deltas/2026-12-07-default-a5a6a-v2-adopt.md:10-12 |
| L175 CompactFlat (UNRESOLVED, tape DRAM) | rescue **OSF** (scratch placed in memory the block already owns) **ADOPTED** 2026-12-13 | frontier/deltas/2026-12-13-osf-adopt-readback.md:1-8 |
| L187 12/16-lane chase (killed by spills) | const-`BITS` spill-free 12-lane scalar chase ("rank 7b", 0 `%rsp` lane spills, 1-uop `shr $0x11`) kept in worker-kernel-stack; production calls `run_out_u16_const_bits::<17|18, 12>` | frontier/deltas/2026-12-19-worker-kernel-stack.md:14; src/open/out_tail_tour.rs:997-1009 |
| L176 helper-thread prefault | successor `whole-output-parallel-placement-production` (`src/whole.rs:1-8`, copier threads take the faults; readback verdict OWNER); later prefault variants STOP at L198, L255, L256 (slice c) | frontier/deltas/2026-12-14-whole-output-parallel-placement-readback.md:1-8 |
| L98 SegScratch | its rescue L101 also STOP | L101 |
| L169 fold | corrected twice (L170, L171); verdict unchanged | L170-L171 |

## Summary by operation (campaign stage table, x1 CPU ms, `direct`, 0.5.35)

| operation | stage ms x1 | rows | [INV] | what the slice closes | dominant binding cost |
|---|---:|---|---:|---|---|
| Huffman / scan | 41.6 | L99 L110 L112 L113 L149 L150 L174 L181 L182 | 0 | u16 multi-symbol LUTs, speculative phase, two cursors, SIMD multi-block lanes, run records, SWAR streaks, small-B LUT budgets, direct-compiled operands, RLE2-in-LUT | INSTRUCTIONS per symbol (shipped 2.08-2.09 sym/lookup, ~11.9 Ir/sym); packing loss; BOOKKEEPING |
| MTF / RLE2 | 32.5 | L109 (+L182 A2, L149) | 0 | two symbolic MTF chains in one thread | BOOKKEEPING; kernels branch/memmove-bound, not latency-bound |
| Pass 1 | 34.5 | L105 L146 (+L173 acquisition) | 2 | (L105 later adopted); pre-Open phrase-column translations | CONSTRUCTION (translation ns per maximal run 2x allowance) |
| construction: Open constructor | arena 9.8 + eliminate 32.7 + seal 10.8 = 53.3 | L102 L103 L104 L125 L136 L147 L152 L155 L165 L166 L168 L172 L179 | 13 | first-exit tables, demand-driven rows, Open^2, A6b, one-sided records, residual elimination, elimination order, splice step, phase loops, tie encodings, descriptor streaming, contact selection | CONSTRUCTION, INSTRUCTIONS (stores are not the cost), ELIMINATION step price |
| construction: context-section return maps (derived column, delimiter) | (alternative inversion) | L97 L114 L115 L116 L118 L120 L121 L122 L123 L128 L159 L167 | 12 | every acquisition of L_D tried (bands, slice projection, chains, wavefront, composition, all-sigma routing), delimiter returns | ELIMINATION of n-m non-anchor rows; SPELL-LF (~24M steps); proven floors |
| construction: Phi / r-index copy routes | (alternative inversion) | L119 L134 L141 L142 | 4 | certificates, self-location, chain steps | certificate source 1.68-1.87 per sample vs 0.424 budget; r literal LF floor 0.072 n |
| construction: synthesis builders, recompression | (alternative inversion) | L126 L157 L162 L163 L178 | 5 | fixed:GF:1:4 interval-cut builders, recompression rounds | CONSTRUCTION 6.5-7.7x budget; removed dependent step worth ~2 ns |
| wiring / links | 13.3 | L117 L137 L138 L145 L180 L186 | 6 | move structures, implicit first link, fenced prefix links, pair composition, seven-edge packing, u16 links | CONSTRUCTION of the wire (1.8-2.5x stock wire); STRUCTURAL |
| chase / tour | 42.6 | L135 L140 L143 L144 L156 L158 L160 L169 L170 L171 L187 | 11 | pair doubling, near-copy/periodicity, wider lanes (K=8 boxed, gather, arena), cycle-order gather, frontier walks, rank fold | NO-HEADROOM (walk latency-hidden), SPILLS, BUILD-DOMINATES |
| spelling / words / dictionary | part of 127.8 | L108 L132 L164 L175 L184 | 5 | PackedWord16, cross-block reuse, birth interning, CompactFlat (rescued), deferred-tour writer rewrites | NO-HEADROOM (cache-resident), CONSTRUCTION (interning), GATE/LAYOUT |
| settle (RLE1 / CRC) | CRC 10.1 (+RLE1) | L106 L107 L111 L124 L127 L161 L173 | 2 | RLE1 shifts, fused post-walk, GF(2) runs, code-keyed and piece CRC summaries, fibre summaries, count seams | CRC fold (0.128 ns/B) unbeatable piecewise; RLE1 negligible |
| output memory / first touch / placement | first touch 41.3, stores 3.6 | L129 L130 L131 L176 L183 L188 | 1 | RLE1 output origin, lent origin, NT stores, helper prefault, Python serial fill, fill-free construction | NO-HEADROOM (L2-hot), FIRST-TOUCH, CPU bound |
| scheduling / threads / parallel | (wall) | L139 L148 L151 L153 L154 L177 L189 | 2 | in-block cut-glue, equal-core pool, buffer affinity, phase gates, walk admission, grammar cuts, producer/emitter split | HAND-OFF/SPAN, DRAM |
| fallback routes | (non-Open blocks) | L98 L100 L101 | 3 | Segmented scratch trims, low-thread Open unification | BOOKKEEPING instructions; admission/fallback work on text |
| other | - | L133 L185 L190 L191 | 1 | run-gcd quotient, the one-model performance model, dictionary line index | STRUCTURAL; PRICING-ERROR |

Stage-level consequence (my arithmetic on the campaign README table, bar = 10.58 ms x1): CRC (10.1)
and arena (9.8) are below the bar and seal (10.8) only 0.2 ms above it even if deleted outright, so
no CRC-only, arena-only or seal-only mechanism can qualify alone; the best measured scanner kernel gains in this slice
(L99 C2L_u32_hlp 0.9156x, L174 m8 0.907-0.929x on held-out Wikidata) are worth at most about
0.093 x 41.6 = 3.9 ms x1 even if they transferred whole.

---

## 1. Huffman / scan (41.6 ms x1)

**L99 - scanner-two-lane-interleave consolidation: compact u16 B=10 multi-symbol root LUTs** - STOP
- Mechanism: shrink two-lane Huffman root LUTs to u16 multi-symbol entries (BMI2 pdep U1/U2/U2K4,
  shared u32 side table U3_side) and share identical code-length tables so both lanes fit 32 KiB L1d.
- Numbers: 14/14 arms bit-exact; identical tables never occur (0/1,845 used: 0/1,606 Wikidata,
  0/90 text). u16 layouts (24-30 KiB) lose on skewed corpora: Wikidata 1.001-1.183x, text
  1.030-1.240x (matched u8 1.008-1.115x / 1.063-1.128x); U2K4 loses despite -1.68%/-4.30% lookups.
  u16 wins only on !multi uniform tables (records 0.873-0.904x, 17/17). Post-#1343 C2L_u32_hlp:
  Wikidata 0.9156x base / 0.9076x JCC-32B (3.73 tables/blk = 29.8 KiB) but text 0.9896x/0.9806x vs
  <=0.940x (6.00 tables/blk = 48 KiB > 32 KiB).
- Binding: INSTRUCTIONS/ports (unpacking 2-4 bytes from u16 doubles load-port traffic 2->4 loads per
  paired step; Port-1 pdep or a dependent L1d load), SPILLS (1-4 GPRs of 15), and on text CAPACITY.
- Rescue (row scope): per-block adaptive two-lane u32 gated to <=4 active tables, or >32 KiB L1d
  targets. Ceiling note: <=8.4% of a 41.6 ms stage, below the bar alone.

**L110 - explore--knuth-phase-evidence-bound: within-block speculative Huffman scan by selector-phase likelihood** - STOP
- Mechanism: recover the selector phase of a mid-block speculative start by likelihood scoring
  (oracle order-0 and order-1 models; 51 and 801 index hypotheses).
- Numbers: all 1,606 referenced Wikidata tables have Kraft sum 1, so every parse has likelihood
  2^-N; phase evidence is only D(P||Q) = 0.0314 bits/sym on disagreeing symbols; exact-frequency
  order-0 ML picks the true phase in 34.1% of 1,352 starts after 5,000 symbols (order-1 oracle 71.6%).
- Binding: STRUCTURAL / information-theoretic (complete prefix codes carry no parse evidence).
- Rescue: none by scoring; the phase must be inherited from a cursor that owns it (L112 does this).

**L112 - explore--two-cursor-same-table-scan** - STOP
- Mechanism: a second interleaved Huffman cursor in one scanner thread inside same-table selector
  runs, started at a Kraft/realised-rate midpoint, index learnt at the first shared lookup start,
  codeword-stepped meeting, 16 records, n/2+n/8 cap, exact checkpoint cut.
- Numbers: exact (431/431 Wikidata, 30/30 text); keeps only 0.958-0.989x of the one-cursor kernel on
  Wikidata runs >=200 symbols and 0.99-1.01x on text, vs oracle split 0.875-0.89x / 0.97x. Runs >=100
  symbols: 1.05 ("bookkeeping per run dominates"); B decodes 9.1% of symbols in vain; A carries 54%
  of kept work (research/explorations/two-cursor-same-table-scan/README.md:95-104).
- Binding: BOOKKEEPING per run (cursor set-up, 16 records, checkpoints, meeting window, exact cut,
  9% wasted symbols, loop exits; README:119-121); the kernel is partly throughput-bound (stores,
  refills, widening), so even the oracle split only reaches 0.82-0.89x, far from the 0.57-0.60x
  chain-link census (README:114-117). Shipped Wikidata is worker-bound, so a scanner-only gain pays
  at 1-2 threads only (README:123-127).
- Rescue (row scope; README:160-163): keep B alive across consecutive same-table runs, gated by a
  transfer-matrix waste estimate, and fuse B into the chunk flush.

**L113 - lane-parallel AVX2 Huffman decoding of 8-24 blocks at once (simd-multiblock-huffman-lanes)** - STOP
- Mechanism: Knuth 7.1.3 broadword/SWAR lifted to vector lanes, one block per lane; single-symbol
  and K<=3 packed; vpgatherdd and emulated gathers.
- Numbers: 21 arms symbol-exact; every arm >=1.23x the shipped scanner on Wikidata (best R2g 1.235x;
  best decode-only K2g 46.0 ms vs shipped A3 ~43 ms) and >=1.27x on text, vs continue rule
  <=0.80x/0.90x, on a VM with fast non-GDS gathers (an upper bound for the i9). Callgrind: lanes
  14.5 Ir/lookup vs shipped ~24.7, but shipped takes 2.08 symbols/lookup = 11.9 Ir/symbol; packed
  lanes 13.0 Ir/symbol (variable per-lane output ~6 Ir per lane-lookup); lane tables 179-477 KiB vs
  32 KiB L1d / 256 KiB L2.
- Binding: INSTRUCTIONS per symbol (shipped multi-symbol packing), per-lane variable output,
  CAPACITY, gather cost (GDS microcode, port-5 inserts on the i9).
- Rescue: "The scanner needs fewer instructions per symbol, not more latency hiding" (row).

**L149 - decoder-composition--run-record-handoff (scanner emits (rank, width) run records)** - STOP
- Mechanism: transfer II-T2: the scanner hands the run builder (rank, width) records instead of
  RUNA/RUNB symbols.
- Numbers (census, x1 431 blocks, K<=3 root LUT emulated at 2.09 syms/lookup): RUN digits 39.4% of
  symbols, 2.29 per streak, 48.8% of streaks one digit, 34.7% in equal-length groups; every
  streak-collapsing producer RAISES dispatch steps (+1.87% / +7.84% / +22.11% for the free
  every-streak ceiling) because 35.5% of lookups already pack RUN digits with literals; downstream
  removal <=78.6 MB u16 and 22.2M run-builder steps per x4 decode (<=144 KB/block, L2-resident, not
  the ~0.93 MB/block pool DRAM excess); consumer oracle (lead 6a SCa0s, i9) 1.88 ms unresolved
  [ratio 0.9441, 1.0101], widths 0.52 ms [-1.42, 2.45]. Rule stated after the census (fitted).
- Binding: STRUCTURAL + NO-HEADROOM: the multi-symbol LUT already packs RUN digits with literals,
  and the removed downstream work is small and L2-resident.
- Rescue: the front's own width step and II-T1's parse are not closed; a producer must not break
  K<=3 packing.

**L150 - decoder-composition--run-streak-swar-parse** - STOP (not built)
- Mechanism: broadword RUNA/RUNB streak parse with no table growth (transfer II-T1).
- Numbers: 34.7% of RUN digits in equal-length groups, 48.8% of streaks one digit; against the
  shipped B=10 K<=3 LUT (2.09 symbols/step) an ideal free-select streak step removes 0.95% of Huffman
  steps, any streak parser at most 3.27% (~0.2/0.7 ms of a 16 ms pool gap) before a select per step.
- Binding: STRUCTURAL (the LUT already takes most streaks).
- Rescue: none on this LUT shape.

**L174 - decoder-composition--budgeted-multilane-entropy (B<10 per-table LUT budgets, 3-lane B=8, RegimeAware)** - STOP
- Mechanism: shrink heterogeneous per-table Huffman LUTs (B=10 -> 9/8 under 14/12 KiB budgets) for
  2-3 lanes; RegimeAware rescue m8 (B=10 on multi tables, B=9 on !multi with >=4 active tables,
  zero-call BMI2 leaf).
- Numbers: Callgrind D1mr -48.4% Wikidata held-out (899,994 -> 464,454), -55.8% text; table-build
  entries -36.3..-50.0%; but Ir +7.8..+14.7% (collapsing K=2/3 packing): m3_b14k_2l_paid 1.028-1.035x
  Wikidata, 1.149-1.167x text, 1.355-1.419x runs; 3-lane 1.575-1.853x. m8: records 0.850-0.862x,
  random 0.785-0.793x, held-out Wikidata 0.907-0.929x vs S0 (0.916-0.917x vs S1, 11/11), 2T scan
  0.911x, but text 0.995x JCC / 1.017x BASE; misses Rule 2 (<=0.920x Wikidata + <=0.940x text +
  <=1.020x guards).
- Binding: INSTRUCTIONS (lost multi-symbol packing outweighs miss savings); text has no room.
- Rescue: keep K packing while cutting misses; reusable: the two-regime Pareto law, F_avx2_5n_64b
  (1.90-2.40x warm, 7.06-8.61 GB/s), zero-call safe BMI2 2-lane leaf.

**L181 - decoder-composition--combined-operand-direct-u8-decode (direct-compiled W=6/7 combined count-and-spelling operand)** - STOP
- Mechanism: compile per block a single-bank W=6/7 Huffman operand that emits symbols straight into
  the u8 SymBuf (vpshufb recurrence), eliminating `population()`.
- Numbers: Rule 0 exact (27.7M exhaustive self-checks); zero-spelling recurrence traverses Wikidata
  at 0.260x (W=7) / 0.301x (W=6) of full S0_stock_u8; fully paid loses everywhere: R1_w7 1.627x
  BASE / 1.586x JCC Wikidata, 1.637x/1.597x x4, 1.561x/1.551x text; R2_w6 1.610x/1.588x; 0/11 wins.
  W=6 cuts D1mr 4.52-5.51x (5.74M -> 1.27M); direct compilation 4.64x S0 build (40.1% of S0); the
  3-indirection spelling step plus 50-symbol selector replay alone 0.978-1.046x full S0 (2.02-2.18x
  Ir, 3.40-3.60x Dr); receipt 1.084x/1.265x larger than the 24.98 MB SymBuf.
- Binding: CONSTRUCTION (per-block compile) + INSTRUCTIONS/loads of the 3-indirection step +
  selector-boundary replay.
- Rescue (inference): an operand needing no per-block compilation and <=1 indirection per emitted symbol.

**L182 - decoder-composition--rle2-executing-huff-front** - STOP
- Mechanism: (1) RLE2 state executed inside a 4 KiB Huffman LUT; (2) 32B-XOR PAIR32 MTF;
  (3) rolling 2-lane RegimeAware u8 Huffman + F_avx2_5n_64b pool.
- Numbers: (1) text D1mr -38.6% / D1mw -45.8% / DLmw -39.7% but Wikidata stage CPU 1.610x BASE /
  1.505x JCC (0/5): 11 -> 56 insns/step (5 spills, 6 CMOVs, text Ir +87.1%), mixed K=3 triples
  dropped (+5.66% Wikidata / +10.11% text lookups). (2) P32_YMM 1.043-1.049x, P32_LEAF 1.083-1.107x
  (+62-66k D1mr, 31.7 KiB vs 2 KiB STEPS32; +77-106k Bcm). (3) -4.7..-6.2% vs 1-lane but vs post-#3399
  compact u8 S0: Wikidata huff 1.032-1.045x, guards 1.114-1.292x, pool w=2 x4 1.006x JCC / 1.014x BASE.
- Binding: INSTRUCTIONS + SPILLS on the serial Huffman step; MTF table CAPACITY; baseline moved
  (post-#3399).
- Rescue: none of these shapes; RLE2 must stay off the Huffman dependency chain (inference from the
  11 -> 56 insns/step).

## 2. MTF / RLE2 (32.5 ms x1)

**L109 - decoder-composition--mtf-symbolic-two-chain-native** - STOP
- Mechanism: two symbolic MTF/RLE2 chains of one block interleaved in one thread; the second on slot
  ids, renamed through the first chain's final list.
- Numbers: exact 431/431; two/one 1.274/1.237 (v1 per-byte rename; second chunk 50% of symbols but
  66.8% of bytes) and 1.151/1.182 (v2, runs deferred, 8-byte head) default/JCC; planning + deferred
  rename alone +5..+6%, interleaving itself +8..+12%; literal indices 52.4% <8, 84.8% <16, 98.5% <32.
  Side: RLE1 run extensions are 2.7e-5 of Wikidata bytes.
- Binding: BOOKKEEPING (rename, planning) and NO-HEADROOM: the probe kernels are branch/memmove-bound,
  not latency-bound, so interleaving hides nothing.
- Rescue (row scope): a two-chain `mtf_avx2` is untested and needs a latency-boundness check first.
  (Cross-refs: L182 attempt 2 is the PAIR32 MTF; L149 the RUN-record hand-off into MTF/RLE2.)

## 3. Pass 1 (34.5 ms x1)

**L105 [INV] - default-a5a6a-fast-build (A6a fast first pass)** - STOP (gate) -> later ADOPTED
- Mechanism: guarded OutQ16 1008/1024 chunks, stack-resident `Slot8 { cur, end }` deriving `thin[a]`
  lazily, a 256-record batch hoisting the mark and epoch checks, outlined `take_thick`
  (docs/notebook/2026-12-02-default-a5a6a-vm-gate/README.md:7-9).
- Numbers: VM pooled runs: default 1W 0.9161 [0.8869, 0.9440], 4W 0.9177 [0.8965, 0.9398] pass;
  JCC-32B 1W 0.9388 [0.8997, 0.9934], 4W 0.9415 [0.9058, 0.9840] miss the <=0.960 CI-upper bar;
  RSS <=1.010; 42/42 parity; every Wikidata CPU interval below 1.0 (-6..-9%).
- Binding: GATE/LAYOUT only (a 4%-with-margin bar on a noisy VM under JCC alignment), not the mechanism.
- After: V2 (`records_injective` guard) ADOPTED on the i9 2026-12-07 (Wikidata wall 4T 0.8968,
  8T 0.9468, 10T 0.9699, 12T 0.9459; frontier/deltas/2026-12-07-default-a5a6a-v2-adopt.md:10-12).

**L146 [INV] - decoder-composition--ordered-phrase-column (24 Dec, #3993, 0.5.35 direct)** - STOP
- Mechanism: before Open, change the alphabet: suppress rows with g(L[y]) < g(F[y]) for monotone
  tiers g, so kept rows carry words W(z); one stable sort over words gives an exact alternative
  inverse (Lean `Ordered.decoder_exists`); constructors: A all rises, B split at byte 53, C byte 52.
- Numbers (233 Open blocks, README:204-213): column 209,697,662 -> 107,742,513 (A); maximal runs
  15,141,602 -> 9,322,788; retained m 26,567,581 -> 16,059,816; elimination steps 2,668,970 ->
  1,601,297; but bands 827,858 -> 1,219,051 (+44.81%). Held-out retained saving A 39.39%, B 17.31%,
  C 4.73% (README:246). Allowed added ns per original maximal run at 3%: A 3.639, B 1.311,
  C -0.309 (2.878 / 0.976 / -0.401 with 117 core-ms of row spelling fixed); max even erasing all
  Open Pass 1 loop work 5.054 / 3.227; measured matched VM transfer A 8.772/10.077, B 6.987/6.782
  (README:249-252). Free C saves 31.89 core-ms vs 50.63 required.
- Binding: CONSTRUCTION: the prefix-span and direct-cursor translations cost 2.4-2.8x (A) and
  5.2-5.3x (B) the 3% per-run allowance, above even the Pass-1-erased maxima ("over twice its
  allowance", README:5-6); plus +44.81% bands for A.
- Rescue: a translation at <=3.6 ns per maximal input run (<=5.05 ns even with Pass 1 erased), e.g.
  produced inside a pass that already touches each run, and a tier choice that cuts m without
  inflating bands. (Scope: "Scoped to those constructors on the 0.5.35 direct model.")
- Reusable ceiling table (README:49-57, core-ms x4, free deletion -> wall): entire inverse incl.
  LONG 855.414 -> 72.395 ms; MTF + entire inverse 985.562 -> 61.074 ms; fresh-output first touch
  165.347 core-ms is retained in every row; with the unexplained 117 core-ms of spelling held fixed
  only 15.024 core-ms remain for a replacement inverse at 10 GB/s (README:62-66).

(L173's count acquisition is charged in Pass 1 as `diag_runs`; it is listed under settle.)

## 4. Construction (arena 9.8 + eliminate 32.7 + seal 10.8 = 53.3 ms x1)

### 4a. The production Open constructor and its lowerings

**L102 [INV] - decoder-composition--cell-return-trace (24 Dec, #4009)** - STOP
- Mechanism: replace labelled induction through seal by indexed first exits: from each root interval
  of pi(S) walk until the first encounter with the retained set; one lookup walk discovers a whole
  maximal fixed itinerary of width w. Arms: A left-origin cell table (w=16) + ordered tape; B two
  inline ends; C A's table + four independent walks with reassembly
  (research/composition-probes/cell-return-trace/README.md:94-116).
- Numbers: 12,072,613 labelled first-exit actions E on x1 (held 6,261,131); A lookups 13,773,477;
  paid through seal on 116 held blocks: A 2.009/1.929, B 2.521/2.481, C 1.451/1.465 (default/JCC)
  vs <=0.762 allowed; 3% leaves 3.362447 ns/action including acquisition and conversion
  (README:184); even with all of Pass 1 free the models miss by 8.47/11.64 core-ms x4 (README:6-8);
  free per-block hindsight selection saves <0.058% wall (0.973562 core-ms; README:249); a free
  replacement alone still leaves 128.278 modelled wall-ms vs 83.88 for 10 GB/s (README:187).
- Binding: CONSTRUCTION (dense per-cell fill, tape pushes, correction reads R, reassembly).
- Rescue (README:253-255): "one transition certifying a whole repeated subpath without paying for all
  the intervening letters at construction time".

**L103 [INV] - V9-V11 row-level demand-driven selective construction and consumption** - STOP
- Mechanism: DemandFlTile, forward-FL lazy-singleton Open, tandem-endpoint FL T-patching: construct
  and consume rows only on demand.
- Numbers: exact (5,913/5,913 exhaustive bijections etc.); Wikidata block-level ctrl_open 484.3/474.6
  ms vs v10_lazy_t2 2,658.9/2,700.6 (5.55-5.70x), v9a_stream_t2 8.19-8.30x, v11b_4l_s7 7.11-8.05x;
  text 5.69-7.13x. Lazy singletons cut dict words -56.0%, trim -1.8..-3.7%, but 5.87% singleton rows
  carry 89.24M bytes (42.6% of Wikidata, 57.2 steps/row) whose row-level tracing costs ~2,000 ms vs
  484 ms for strip-space `endpoint::induced`; 128 KiB V9 cache 10x oversubscribed (22.5% hit bytes,
  162.6M lookups); V11 beats matched 4-lane FL by -10.7% L3-cold but loses 4.5-5.8x to 32-lane
  prefetched ctrl_seg.
- Binding: SPELL-LF at row level (per-row tracing in place of strip-space induction), CAPACITY of
  the cache, too few lanes.
- Rescue (row scope): strip-space selective materialization inside `endpoint::induced`.

**L104 [INV] - decoder-composition--iterated-open-contraction (Open^2 / Open^d, OneHop)** - STOP
- Mechanism: apply Open's contraction iteratively (Open^2(L1,L2)), plus O(m) OneHop strip contraction.
- Numbers: cross-strip coalescence above L1 <=0.50% of m1 (2,910 strips / 64,655 rows at L1=16);
  two-level staging cuts steps -8.1..-21.5% but inflates unique words 1.42-1.89x and spelling
  1.63-3.10x; ~83% of Level-2 thick rows target another thick row (OneHop cap 7.9-9.7% of m1);
  oracle-zero walk Open^2(16,4) (-34.4% visits, 295 KiB/blk spelling > 256 KiB L2) does not beat
  Open^1(16) (92.2-107.2 vs 82.6-107.9 ms); paid C+E 2.58-3.34x vs OpenCells(16) in 4/4 held-out
  cells; +4.21 MiB/worker scratch. Replicates Open1(32) beating Open1(16) by -1.7..-5.4%.
- Binding: dictionary/spelling inflation (CAPACITY: L2 overflow) and CONSTRUCTION; STRUCTURAL (almost
  no coalescence above L1).
- Rescue (row scope): Pass 1 fusion + L1 = 24..32, or flat-span consumers.

**L125 [INV] - ported A6b endpoint (#2592): six-word arena-offset nodes, register-cached elimination, u128 dictionary + long-word pair cache** - STOP
- Numbers: i9 12 paired rounds, 19 cells, 38/38 parity: lazy Wikidata/1 wall 0.9852 [0.9756, 0.9948]
  (bar 0.970); default /4 0.9772, /6 0.9806 (bar 0.980), /10 0.9821, /8 CPU 0.9861 [0.9682, 1.0044]
  (bar 0.975), /8 wall 0.9921 (bar 0.985); lazy/1 RSS 1.0244 (+80 KiB, bar 1.020); zero-Open sentinels
  runs/8 1.0253 [1.0078, 1.0431], onebyte/8 1.0256 fail even the widened 1.020 bar.
- Binding: PRICING-ERROR + GATE/LAYOUT: the effect transferred at ~60% of the probe's matched estimate,
  and a recurring ~2.5% shift appears on cells that never reach `endpoint.rs` (also #1795; suspect
  codegen-unit placement) (frontier/deltas/2026-12-06-a6b-aos6-perch-readback.md:14).
- Rescue: a distinct mechanism, after explaining the runs/8 + onebyte/8 shift with a same-binary
  route-switch arm.

**L136 [INV] - decoder-composition--one-sided-promises (24 Dec, #4013)** - STOP
- Mechanism: in the right-end elimination schedule, publish one 16-byte record at the larger active
  end, retain the other name and forward terminal splits; removes both successor lists and the whole
  B terminal pass.
- Numbers (233 blocks; research/composition-probes/one-sided-promises/README.md:97-134): I 1,802,974,
  meetings K 2,668,970, ties E 986,872; loop node stores 50,015,204 -> 42,703,520 bytes; held full
  constructor 1.034/1.080x stock vs 0.762 allowed; even free proportional removal of all strict B wins
  misses on JCC32.
- Binding: INSTRUCTIONS/control of the new active representation (the strict-B-win split decision);
  14.6% fewer store bytes are not where the constructor's time is.
- Rescue: a change that brings the full constructor to <=0.762x stock, i.e. removes 26-29% of this
  candidate's time (my arithmetic: 1 - 0.762/1.034 and 1 - 0.762/1.080); store-byte reductions alone
  are already closed (see also L114, L168).

**L147 [INV] - permutation-constructor-golf--residual-elimination-margin-price** - STOP
- Mechanism: run Open's own elimination on the thin-run residual (LIMIT 1 -> 0: every width-1 run a
  strip).
- Numbers: 13.03M added endpoint steps (1.20 per strip) remove 10.85M codes; C+E +361 ms (+59%);
  construction 8.26x the walk saved (bar 2); break-even step 9.1 ns vs 36.7 ns measured (VM);
  LIMIT 2 -> 1 worse ("X 41"); LIMIT 0 full contraction 3.54x production.
- Binding: ELIMINATION step price (~4x the value of the walk step it removes).
- Rescue: an elimination step <=9.1 ns (VM), or a representation with no residual to eliminate.

**L152 [INV] - interval-first-elimination-bound (owner line III-T1)** - STOP
- Mechanism: interval-first elimination order on Open's residual to widen one-code affine pieces.
- Numbers: Open's word for d ends with L[next(d)], so a one-code affine piece maps onto one L byte;
  held-out residual 5.30M rows form 5.15M same-byte stretches -> <=1.031 residual rows per piece
  (bar 6.1); Open's map already sits on the all-rows bound (1.902 vs 1.910); keying without the final
  byte 1.902.
- Binding: STRUCTURAL.
- Rescue: "open: none by reordering"; per row the step must be under ~9.1 ns VM (#2786/#2800).

**L155 [INV] - decoder-composition--splice-contraction-step (owner line III)** - STOP
- Mechanism: one-pass index-order doubly linked splice contraction of every non-head row plus one
  reverse placement pass.
- Numbers: i9, one pinned core, 30/30 cells VALID: m = 116,600 splice1 7.20 ns/row vs chase-4 5.10
  (1.41x); with free predecessors 6.06 (1.19x); round-based isr 45.7; never below chase-4 from 16K to
  1M rows (tie at 2^20, where chase-256 wins). VM screens VOID (spreads 1.5-2.1).
- Binding: per-row dependent splice step > walking the row.
- Rescue: none for a single-row splice step; must undercut chase-4's 5.10 ns/row on the i9.

**L165 [INV] - decoder-composition--open-strict-phase-loop (separate Narrow pre-commit range loop)** - STOP
- Numbers: minimal +5.788% Ir / -6.402% writes; mirrored entry +2.241% / -3.942%; prepared winner
  +5.740% / -3.442%; hoist -0.0452% Ir / +3.163% writes; +3.43M / +2.80M explicit stack reads/writes
  (frontier/deltas/2026-12-10-open-strict-phase-loop.md:7); 431 blocks exact.
- Binding: INSTRUCTIONS + stack traffic of the lowering ("scoped lowering failure, not strict-phase
  impossibility").
- Rescue (delta:13): a different phase-state/call interface, or long-only preparation without
  short-payload live state.

**L166 [INV] - permutation-constructor-golf--endpoint-packed-tie (explicit packed-u32 proper ties)** - STOP
- Numbers: tie-first Ir 667,566,002 -> 673,212,533 (+0.846%), Dr -8.070%, Dw -3.624%; nested Ir
  +0.974%, Dw +1.443%; rsp read/write events baseline 64,430,248/28,926,576, tie-first
  55,429,258/27,818,941, nested 59,745,974/32,135,657.
- Binding: INSTRUCTIONS (frozen lower-instruction/no-store-increase screen).
- Rescue: none on this encoding.

**L168 [INV] - mixed-winner higher-end descriptor streaming replacing the scalar LIMIT 16 cut loop** - STOP
- Mechanism: only the higher endpoint of an active strip pair needs a descriptor; stream cuts.
- Numbers (docs/journal/2026-12-08-exchange/2026-12-10-2149-seat-b-higher-end.md:25-35): descriptor
  stores 6,378,326 -> 4,005,265 (-37.2%); stream loop 494,599,147 self Ir (185.31/cut) vs scalar
  207,752,176 (77.84/cut); seeding 95,550,332 (35.80/cut); shipped Rust induction inclusive
  668,096,857 (250.32/cut) over 2,668,970 cuts.
- Binding: INSTRUCTIONS (+107.5 self Ir per cut); stores were not the cost.
- Rescue: none on this representation; the higher-end ownership lemma survives.

**L172 [INV] - permutation-constructor-golf--two-stack-contact-selector** - STOP
- Mechanism: two-stack split-overlap contact-ownership root selection (Jacobi/GS subtree sums,
  O(|C|) caterpillar prefix sum, zero-Contact-vector streaming + fast path), C++ with stacks::Reader<8>.
- Numbers: Wikidata w00 (37 blocks, 19.8 MB, 2-vCPU VM): origin mass -41.6..-47.4%, rules
  -19.2..-19.9%, but construction 1.34-1.53x slower than ref_right_end (1.05-1.14x vs lean_fast_ctrl),
  total paid decode 1.007-1.204x, packed writes +1.3..+1.6%, peak scratch 6.5-9.5x.
- Binding: cross-wire cur_f/cur_b lookups cost 2-5x more than downstream savings; FOOTPRINT.
- Rescue: a selector without cross-wire lookups; the exact non-suffix engine is reusable.

**L179 [INV] - endpoint-direct-tie (preserved T95 arm 0 on Rust 1.99.1)** - STOP
- Numbers: induced_with Ir +2.38%, loads -1.91%, stores +1.29%; link-setter stores fall but total
  stores rise; twelve native paired phase timings resolve neither gain nor loss; the historical 1.97
  gain is gone.
- Binding: GATE/LAYOUT (toolchain changed the generated work).
- Rescue: none.

### 4b. Return maps on a context section (derived column, delimiter routes)

Context: research inversions on A = I(top_3gram) U {orig_ptr} (first return to rows whose context
begins with the widest trigram); L_D = the derived column; `v4d` = endpoint-induction constructor;
the then-shipped control is four-lane Open (`ctrl_open_fwd_4lane`)
(frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md:4-9). The members timed
against four-lane Open lose 2.1-3.0x to it (L114, L121, L128). L97 is a sibling constructor-golf
product (band-bipartite F1a, v9/v10), grouped here because it is priced the same way.

**L97 [INV] - permutation-constructor-golf v10 direct u16 literal destination census** - STOP
- Mechanism: band-bipartite constructor; replace the 32-row band-directory search for sampled rows
  by a reusable u16 table indexed by destination row (literal code or sentinel 256).
- Numbers: 4,550/4,550 parity; one-lane census +17-18% (baseline 23.094 -> 27.323 ms), C+E 1.0472
  (baseline) / 1.0389 (native); peak scratch 1,699.8 -> 2,401.9 KiB (+702.1 KiB); development stop,
  no held-out run; ranges overlap and unchanged FullShort controls move (0.9474-0.9913)
  (frontier/atlas/constructors/2026-12-02-band-bipartite-direct-literal-census.md:19-26).
- Binding: the full-row fill: "writes two bytes for every destination row to answer only
  approximately one sampled query per 16 source rows" (atlas:32) plus FOOTPRINT. The atlas calls
  this "a source-grounded hypothesis, not an identified causal decomposition" (the census timer does
  not separate fill cost from lookup savings).
- Rescue (atlas:34): group sampled destinations by coarse bucket (after a locality census), or a
  byte-dense label map with explicit 256 fallback.

**L114 [INV] - derived-column-rle-constructor** - STOP
- Numbers: v4d's 741,512 bands = L_D's maximal runs on A (+111 orig_ptr anchors, +2 in block 108);
  v4e_bands_rle_u8 exact; VM cells VOID twice (control spread 1.38-1.98); v4e C+E 0.948-1.040x v4d and
  2.46-2.84x four-lane Open vs <=1.00x.
- Binding: ELIMINATION (~70% of C) is shared and unchanged; the removed per-anchor edge stores were
  never the cost.
- Rescue: obtain L_D's runs without eliminating the n-m non-anchor rows (new mechanism).

**L115 [INV] - permutation-product-discovery--section-slice-projection** - STOP
- Numbers: exact slice-projection lemma (0 failures, 116 held-out + 224 synthetic); costs 16,322,911
  interval pieces = 1.36x v4d elimination steps vs <=0.8x; branching nodes only 1,552,288 (0.13x);
  98.8% of trie nodes are unary spelling chains; the MTF-readable slice decides only 6.27% of L_D run
  boundaries (45% by depth 8).
- Binding: piece count along unary chains (jumping them is band composition = induction again).
- Rescue (scope): a cheaper composed chain-jump.

**L116 [INV] - permutation-product-discovery--irreducible-chain-derived-runs** - STOP
- Numbers: proved r_D(I) - 1 = # L-run boundaries whose pair-LF chain enters the section interior
  (879,779 exhaustive cases; sum r_D = 741,399); walking every L-run boundary (0.202 n) + one word
  walk per run (0.331 n) = 0.532 n row steps (0.428 n fused) vs 0.25 n; selected chains (9.87%) carry
  90.3% of pair mass; unselected die after 1.5 steps (LCP foreknowledge saves 0.7%); selection is not
  decided by any window of radius < n-5.
- Binding: per-row walks (boundary walks + word walks); STRUCTURAL non-locality of selection.
- Rescue: a route with no per-row walk; local selection oracles are ruled out.

**L118 [INV] - permutation-product-discovery--depth-one-routing-acquisition** - STOP
- Numbers: exact identities sum_c (r(L_c) - 1) = sum_tau alph(chain(tau)) and Schur-complement closure
  (0 failures on 18,225 columns / 45,442 sections / 88,282 subsets); De Bruijn staircase reaches 16.90x
  r(L) at sigma=20; on Wikidata output inflates to 26.57M runs (3.538x r(L)) / 25.48M unlabelled bands
  (3.394x r(L), 0.244 n); best binary halving H3_unlab_row_sub 12.96 n -> 1.240 n (10.5x) but above
  D1 (<=0.50 n) and full inversion (1.00 n) before emission; single-letter factored L->C->W beats
  direct in E_hop (0.823x) and breaks even at K*=2 in E_sub (0.554x at K=2, 0.259x at K=16) inside
  C = I(w[0]).
- Binding: output inflation of all-sigma routing (3.4-3.5x r(L)).
- Rescue: the positive sub-result: single-letter factoring inside C = I(w[0]) at K>=2.

**L120 [INV] - permutation-product-discovery--dense-corpora-composition-tree-census** - STOP (census)
- Numbers: 4,155,485 right-special branch points (k>=64, max depth 18,701) + antichains: 0/34 dense
  non-Open blocks (r/n >= 0.21) pass U_1/n <= 25% & derived_tot/n <= 0.60 even with exhaustive
  oracles (floors docs_md 0.9399 U1 88.5%, src_rs 0.9977 U1 99.3%, repo_json 0.8190 U1 64.5%);
  derived routing passes on 11/11 repo_json, 10/10 src_rs but is dwarfed by 65-80% one-use
  transcripts; inside Open (0.10 <= r/n <= 0.20) shallow d=1 + derived_select_rle_u8 beats top_3gram
  (0.2523 vs 0.2841); top_1gram '"' clears all 3 gates on 233/233 Open blocks up to r/n = 0.200;
  hard cliff at r/n >= 0.21.
- Binding: STRUCTURAL (one-use transcripts dominate dense corpora).
- Rescue: none for dense non-Open blocks via context sections; within Open, prefer d=1 sections.

**L121 [INV] - permutation-constructor-golf--derived-column-wavefront-constructor** - STOP
- Mechanism: L_D run boundaries by the #2561 inverse-Lambda wavefront from L-run starts (run-space rank
  records, no n-entry table, no elimination) + one LF walk per derived run with two-ended fused spelling.
- Numbers: exact 233/233; 13,561,102 moves, 23.57M walked + 10.95M reused spelling steps; i9 4/4
  valid cells: 1.146x v4d native, 1.379x baseline (0/7 paired lower), 2.46-3.00x four-lane Open;
  wavefront + spelling 214-267 ms > v4d elimination + interning 158-161 ms though run-space tables are
  cheaper (28-31 vs 48-50 ms); K=1 factoring saves nothing (937,561 runs, 19.10M + 4.14M hops vs 23.33M).
- Binding: SPELL-LF (words spelled byte by byte, ~24M LF steps).
- Rescue (row): words not spelled byte by byte (multi-context K>=2, different product) or a B5 SIMD rank.

**L122 [INV] - permutation-product-discovery--derived-acquisition-by-composition** - STOP
- Numbers: E_sub chain/direct 0.9818x at depth 8 (<=0.90x), trie/direct 0.7825x (<=0.50x) = first-letter
  factoring (0.9966x); first level is 83% of the chain at 1.7-2.1 steps per L run whatever the depth;
  levels 2-8 together 0.0245 n; E_hop chain 0.48x direct but dearer than direct E_sub.
- Binding: the first composition level (L -> u_1) is the floor.
- Rescue: none via context-tree composition.

**L123 [INV] - permutation-product-discovery--derived-text-composition-acquisition** - STOP
- Numbers: best word-valid chain 0.9374x direct E_sub (<=0.50x); 0.9943x/1.0001x/0.9797x at depths
  4/6/8; first level 0.78-0.94x; equal-word merging never merges; proven floor F(T) = L-run pieces
  outside T = 0.9938 r(L) = 0.5596x direct (bands lie in one L-run); v4d = 1.608 F.
- Binding: STRUCTURAL (proven floor).
- Rescue: a starting representation that is not L-run bands.

**L128 [INV] - permutation-constructor-golf--wavefront-factored-column-constructor** - STOP
- Numbers: exact 233/233; i9 4/4: wf1 1.143x v4d baseline (0/7), 0.970x native (7/7), 2.08-2.53x
  four-lane Open; run-space tables save 18-20 ms but wavefront + spelling 214 (baseline) / 166 (native)
  ms > v4d elimination + interning 161 / 158; baseline lacks POPCNT; peak scratch 6.9 MB vs 2.4 MB;
  grouped (M1) 1.09-1.22x v4d.
- Binding: SPELL-LF (~24M spelling LF steps), rank without POPCNT, FOOTPRINT.
- Rescue (row): a constructor avoiding ~24M spelling LF steps, not a cheaper rank.

**L159 [INV] - permutation-constructor-golf--wavefront-rank-popcnt-dispatch** - STOP
- Numbers: baseline+popcnt removes 95.7% of the baseline-vs-skylake instruction excess (715.9M of
  748.1M); the popcount-free table rank recovers -4.6% / +26.9% of it vs 75% required and is 11.5% worse
  than popcnt under skylake; VM timing INVALID (control spread 1.44-1.62).
- Binding: INSTRUCTIONS of rank without hardware POPCNT.
- Rescue: runtime POPCNT dispatch (unsafe, B5).

**L167 [INV] - delimiter returns from an eager containment forest or on-demand parent-rank memo** - STOP
- Mechanism: first-return routes anchored on a delimiter byte (colon, comma): lazy resolver tests
  containment by rank and memoises each piece's jump.
- Numbers: one-ended wiring + reader 535.6M Ir; two-ended XOR 685.5M; eager constructor regions
  8.99G/10.20G Ir; lazy resolver alone 2.463G vs 1.007G remaining before hand-off credit (memo probes
  22,777,192, rank queries 26,417,670, memo peak 5,039,216 bytes;
  docs/journal/2026-12-08-exchange/2026-12-10-2132-seat-b-lazy-returns.md:27-35); full Open kernel
  (without driver-only zero fill) + RLE1 credit 2.268G leaves 1.733G after wiring/reader; with every
  parent supplied free: resolve 1.80G + route/wire 0.89G + reader 0.42G = 3.114G
  (2026-12-10-2142-seat-b-supplied-parents.md:21-26).
- Binding: CONSTRUCTION (resolver memo + rank containment) and the whole route, which exceeds
  Open + RLE1 even with a free directory.
- Rescue (2142 journal:30): only a representation that changes the route or the number of
  constructed words; a better directory cannot.

### 4c. Phi / r-index copy routes

**L119 [INV] - permutation-product-discovery--long-chain-global-certificate** - FAIL
- Numbers: chains are the r-index Phi-phrases; r_D(I(w)) - 1 counts phrases holding a non-top
  occurrence of w (883,188 exhaustive cases); exact certificate = run-boundary SA samples at 1.68 r
  (0.121 n, Cells' own induction); with it boundaries cost |I| = 0.027 n, but certificate + walk +
  suffix-shared spelling (0.128 n) = 0.276 n vs 0.25 n; free certificate 0.155 n, above OpenCells
  0.130 n; run-shape RLE2 certificates keep 99% of hits only by keeping 71.9% of boundaries.
- Binding: certificate acquisition + SPELL-LF; even a free certificate loses to OpenCells.
- Rescue: none on this route (see L134 for the per-sample budget).

**L134 [INV] - permutation-constructor-golf--phi-certificate-run-budget** - STOP (paper)
- Numbers: budget per run-start sample c* = V/r - 1 - |I|/r = 0.424 aggregate, -0.058..0.759 per block;
  0/116 blocks admit one operation per sample; best known exact source (Cells / weight-only
  Rauzy-Veech) pays 1.68-1.87; OpenCells makes 1.71-1.98 visits per L-run on every corpus.
- Binding: certificate source price (4x over the per-sample budget).
- Rescue: a sub-0.42-per-sample source that also pays the uncharged terms.

**L141 [INV] - decoder-composition--phi-copy-route-location** - STOP
- Numbers: D = F + T + S + O = 0.159 n (OVER vs OpenCells 0.130 n); rescue B 0.173 n; corrected A2
  0.151 n; free-certificate 0.160 n; floor F = r literal LF steps = 0.072 n; write/read cycles
  0.066-0.087 n (only 21-24% of literals can write).
- Binding: SPELL-LF floor (one LF per literal) + table write/read cycles.
- Rescue: fewer than one LF step per literal.

**L142 [INV] - decoder-composition--phi-chain-step-locality** - STOP
- Numbers: kappa_O (compact r-entry successor step / OpenCells visit) = 0.637 at four lanes (CLOSED at
  >=0.62; 8 lanes 0.609; per-block median 0.599; none < 0.174) -> D_C + chain walk >= 0.131 n even
  with all else at one visit; earlier runs VOID (kappa 0.33-0.49 under VM interference).
- Binding: a chain step costs ~0.6 of a full visit (no locality win).
- Rescue: none for a compact successor walk.

### 4d. Synthesis builders (fixed:GF:1:4 interval cut) and recompression

**L126 [INV] - grothendieckian-synthesis--interval-cut-residual-builder** - STOP
- Numbers: exact 233/233; builder/(C0+g) = 6.51 (8.42 ms vs Open's 1.23 ms per block); 119.5k
  dependent strip visits per block need <=9.8 ns each; the consumer saving caps any builder's gain at
  g = 53 us per block (~3% of construction + walk).
- Binding: CONSTRUCTION (dependent strip visits of a second construction) against a tiny consumer gain.
- Rescue: none for this target product (g caps it).

**L157 [INV] - grothendieckian-synthesis--fused-interval-cut** - STOP
- Numbers: exact; 76% fewer dependent steps (27.4k vs 114.0k per block) but 9/9 slower, paid C+E
  2.907: construction +6,163 us/block for a 176 us walk saving; eliminating 49k strips per block
  (8.0 ms vs the #2664 builder's 8.4); a removed dependent step is worth ~2 ns in the four-lane walk.
- Binding: ELIMINATION of strips (not the intermediate object).
- Rescue: none; any route must remove dependent steps for under ~2 ns each.

**L162 [INV] - grothendieckian-synthesis--interval-cut-wavefront-builder** - STOP
- Numbers: builder/(C0+g) = 6.93 (W1; W2 7.74; F1 7.34); level 1 + spellings alone 3.96; one core
  4.28 ms/block vs Open's whole construction 0.73 ms (level 1 31 ns/piece; level 2 + full-spelled
  dictionary 1.67 ms); unsorted floors no slower (run records L2-resident).
- Binding: CONSTRUCTION (31 ns per piece).
- Rescue: none in this family.

**L163 [INV] - ordering freedom for the level-one fixed:GF:1:4 wavefront builder** - STOP
- Numbers: each stable-partition bucket is one head byte, so head-reading evaluations change at every
  bucket boundary in every order: saving exactly 0 (registered bound rho_head 0.716 unattainable;
  0 on all 15,026 floors); tail part 3.12M internal vs 0.22M boundary changes -> <=3.15% removable.
- Binding: STRUCTURAL.
- Rescue: per-depth alphabet permutations (not covered).

**L178 [INV] - decoder-composition--neutral-round-kernel-cost (one recompression round as an O(d) band kernel)** - STOP
- Numbers: exact on 330 cases; on 233 Wikidata blocks stretch rounds cost 182.3 cycles per live
  band-round over sum d = 6.96 r: K/B = 41.3 (29.2 against the shipped 1.812 r); break-even 4.4 cycles
  per band-round; image order + overlay alone 55; ideal ten-way split still 4.1x; c>=1 rule median
  1,785 rounds, sum d 151 r.
- Binding: per-band-round kernel cost (~40x over).
- Rescue: recompression as a grammar construction, not an acquisition kernel (not covered).

## 5. Wiring / links (13.3 ms x1)

**L117 [INV] - permutation-product-discovery--derived-column-move-structure** - FAIL
- Mechanism: move structures (8 B records [end, delta, dst_band, code]) over derived-column runs on
  the top_3gram return map.
- Numbers: branchless 2d+1-record window select at d=1/2: 1.273x/1.274x warm, 1.047x/1.031x cold vs
  packed_edges at 0.697x/0.614x routing bytes; beats derived_select_rle_u8 (1.413x/1.102x) but misses
  <=1.05x warm / <=1.00x cold; branchy fast-forward 1.55x slower warm (misprediction); unbalanced bands
  fast-forward 47.7 per visit (max 838); image-aligned refinement collapses to one band per anchor on
  116/116 (2.00x packed) and must (single-cycle return map forces width 1; width <= #cycles).
- Binding: INSTRUCTIONS of the window select (branchless) or MISPREDICT (branchy); STRUCTURAL collapse.
- Rescue: none for single-cycle maps.

**L137 [INV] - decoder-composition--implicit-first-link (24 Dec, #4011)** - STOP
- Mechanism: an incoming address indexes an implicit final head; W(x) lives in a side array and the
  outgoing 32-bit link carries any closed earlier suffix; one lookup moves off the dependent chain.
- Numbers: held visits -33.33%, emissions -24.15%; 3% pays at most 0.549519 ns per physical row
  (research/composition-probes/implicit-first-link/README.md:6); queue constructor (wire) 2.523/2.529x
  stock vs <=2.431 allowed at p=0 (README:165-171); minimum p 18.89%/20.01% even with a = 0
  (README:173); a marginal wire price below 0.3608/0.3595 ns would reverse the p=0 constructor screen
  (README:179-180); extra logical bytes 4V+2H = 39,281,660 (README:197); even granting all joins
  fused and readout free leaves >656 core-ms to find for 10 GB/s (README:206).
- Binding: CONSTRUCTION of the wire (clearing, side writes, grouping, pins, counts) exceeds the
  per-row visit + emission saving; the writer removes no second emission (p = 0).
- Rescue: an edited writer with p > 0 (at least 18.89-20.01% of late joins' second emissions really
  removed), or a marginal wire price < 0.3608/0.3595 ns/row. Even at p = 1 the margin is thin: central
  residual +0.1515/+0.1494 ns/row over the 3% requirement, but -0.2155/-0.2176 with 117 core-ms of
  spelling held fixed and -0.3459/-0.3480 under the earlier pair sensitivity (README:174-176).

**L138 [INV] - decoder-composition--fenced-prefix-links (24 Dec, #4005)** - STOP
- Mechanism: strictly descending literal layers with threshold holes and 96 protected sources; one
  unsigned comparison selects the suffix address and word of every earlier layer while making links.
- Numbers: logical visits -27.06% on Wikidata x4, -23.83% on distinct; stable constructor wire ratio
  1.8272 (default) / 1.8740 (JCC) (+0.3176/+0.3355 ns/m), leaving 19.39/17.48 core-ms for all further
  costs; the eliminated visit must save >=2.958/3.025 ns, 81-83% of the optimistic price
  (research/composition-probes/fenced-prefix-links/README.md:162-172); whole fresh calls (VM, 4
  workers, 12 pairs): x4 direct 1.074 [0.947, 1.223] default, 1.063 [0.915, 1.223] JCC; distinct
  direct 0.952/0.969; public controls also lose (text 1.142, random 1.470) (README:299-315).
- Binding: "Saving 27% of logical visits still left all m constructions, a scan of half the targets,
  larger dictionaries and extra visit validation" (README:336-339); visit value (c <= 1.605 + 2.033
  ns; README:146) is too low; "Even deleting every visit at these prices alone would miss" 10 GB/s
  (README:148).
- Rescue (README:340-341): a different first-return construction that reuses the matrix and
  inequality without the packed implementation.

**L145 [INV] - decoder-composition--piecewise-pair-composition** - STOP (census)
- Numbers: held-out (116 blocks, 13.53M rows): 1.90 rows per affine one-code J piece, 1.69 per Q1
  piece (47.5% of rows in width-1 pieces) vs bar 6.1 even with free interning (2.80/R + 0.29 <= 0.75).
- Binding: STRUCTURAL (Open retains thin-run rows whose images are seldom consecutive).
- Rescue (row): a doubled map can only come from elimination retaining longer words (priced in L147:
  fails).

**L180 [INV] - decoder-composition--direct-seven-edge-shared-header** - STOP
- Mechanism: band-order formation emits complete seven-edge groups directly into a packed link array.
- Numbers (6 blocks; research/composition-probes/direct-seven-edge-shared-header/README.md:17-38): band
  formation 2,074,551 -> 54,804,267 instructions, walk 28,032,337 -> 35,048,715, total 95,260,580 ->
  155,006,674; saved modelled fills 144,752-149,209; 400.42-412.75 extra instructions per saved fill
  vs ceiling 128; would need another 40,647,342 instructions removed (68% of the increment).
- Binding: INSTRUCTIONS of grouping/encoding in formation.
- Rescue: a substantially cheaper grouping/encoding mechanism.

**L186 [INV] - narrow-links (u16 links under 65,536 rows)** - KILL
- Numbers: m min 65,112, median 101,980, max 231,600: 1/233 Open blocks has m <= 65,536; a packed
  link needs next (16-18 bits) + code (10-12) = 26-30 bits; signed 16-bit relative next covers 62.2%
  (escapes needed); projected whole-decode gain ~0.03%.
- Binding: STRUCTURAL.
- Rescue: only after a >=38.7% row cut (idea 4, #3654, stopped).

## 6. Chase / tour (42.6 ms x1)

**L135 [INV] - decoder-composition--packed-pair-walk-l3** - STOP
- Mechanism: selective pair doubling of Open's retained map (8-byte broadword records, or pair codes
  in the 4-byte edges) to raise output bytes per dependent load.
- Numbers: exact; held-out bytes/visit 7.72 -> 13.3 (packed) / 14.1 (pair codes); oracle ceilings
  0.84x (8-byte, L3 proxy) and 0.81x (pair codes, L2) vs paid 1.76-4.57x; ceilings 0.75-0.80 ns/row
  sit at the bare independent-gather floor (0.76-1.2 ns/row); 8-byte records cost 1.40-2.00x on
  identical visits.
- Binding: CONSTRUCTION (BUILD-DOMINATES: a separate pass costs at least a gather per row).
- Rescue (row): a doubled map must come from construction, not a pass (L145, L147 then closed that).

**L140 [INV] - decoder-composition--row-synchronous-near-copy** - SCOPED (census, no timing)
- Numbers: byte copies within 256 B cover 21.09% of U_1 hops (null 10.30%); copies that also supply
  their rows by constant-offset replay from a recent-row ring save 4.650% net at one load per
  operation (train 4.967%; bar 2-10%); entity IDs and JSON punctuation carry it (GUIDs 0.0006%, UTF-8
  4.35%); 3.51% of all Open visits, <= ~2.3 ms of walk span before any constructor.
- Binding: not killed; ceiling small (<=2.3 ms span).
- Rescue: a copy finder costing well under 2.3 ms; see L283 (#4010 twin-copies STOP, slice c).

**L143 [INV] - decoder-composition--register-lean-wide-lanes** - STOP
- Mechanism: broadword lane state (off<<32|j in one u64) and a contiguous lane-slab arena for K=6/8.
- Numbers (VM, 116 blocks): S8_a16 0.908 [0.848, 0.972] at T1 but 0.947 [0.903, 0.992] at T4 vs
  <=0.94; packing P8/S8_a32 1.029/1.047; +8..+17% on other K; no register saved (236 vs 238 rsp ops at
  K=8); same-arena K=8/K=4 0.914/0.885; the arena itself +7% at T4
  (research/composition-probes/register-lean-wide-lanes/README.md:66-70).
- Binding: the arena's cost ate about half of an 11-12% lane gain; VM L2 holds the maps (little
  latency to hide).
- Rescue: K=8 on shipped boxed slabs in the i9 L3 regime (then STOP in L156).

**L144 [INV] - grothendieckian-synthesis--residual-square-tails** - STOP
- Numbers: an oracle-extent periodicity generator removes at most 412,236 of 8,485,986 U_1 visits
  (4.858%; shuffled null 3.178%; train 4.985%), capping U_1 at 2.195 B/visit; 95.3% of U_1 cuts have
  central local period > 64; GUID hex digits i.i.d. at every lag (|dev| <= 0.0007).
- Binding: STRUCTURAL.
- Rescue: copy-at-distance (order >= 1.5: 17.5% vs null 6.2%), not periodicity.

**L156 [INV] - decoder-composition--boxed-wide-lanes-i9 (eight forward Open lanes on boxed 4 KiB slabs)** - STOP
- Numbers: i9, 18 rounds, whole decoder: Wikidata x4 1 worker 1.018 [1.010, 1.027], 10 workers 1.012
  [0.992, 1.031]; straight-line step (spills, 267 rsp ops) 1.011 [1.004, 1.017] and 1.011
  [0.991, 1.032]; text 1.002 / 1.000.
- Binding: SPILLS / per-visit lane overhead (rolled loop: stack round-trips and back-edge;
  straight-line: spills) exceeds what four extra loads in flight repay
  (research/composition-probes/boxed-wide-lanes-i9/README.md:124-128).
- Rescue (README:130-135): a different lane-state layout; the spill-free const-BITS 12-lane chase
  later landed (see L187).

**L158 [INV] - disjoint cycle-order gather replacing the walk's in-place chunk permute and tail stitch** - STOP
- Numbers: exact; callgrind shared-L3 model: 1.4x-8.6x per-copy DRAM in every arm (Q21 951 vs 264 MB;
  Q16 1,326 vs 700; P9h10 887 vs 260); removing the in-place passes in place is bounded at 35 MB of 700.
- Binding: DRAM (a cold output-sized stage per block).
- Rescue: none that adds an output-sized buffer; the in-place bound is 35/700 MB.

**L160 [INV] - grothendieckian-synthesis--residual-frontier-evaluation** - STOP
- Numbers: frontier-synchronous walk from anchors at spacing c in {2,4,8,16,64}: best 0.954 of Open's
  13,525,480 visits (c=64; others 1.22-1.56; a 2 MB cache 0.715); dense anchors stream reads
  (0.104/visit) but 95% of writes miss; sparse anchors keep writes but 92% of reads are fresh;
  Proposition C: mean output-line reuse distance >= half the round width for any processing order.
- Binding: read-locality vs write-locality trade-off (proved).
- Rescue: delivery in pieces with a priced later gather (not covered).

**L169 [INV] - ruler offsets by single-use rank fold (remove Open's lane assembly)** - STOP
- Numbers: fold exact at 16 and 64 rulers, valid in any order; release fold 650.8M Ir (24.5 per
  retained row, flat in k); shared row loop 265.7M, so a fused fold's marginal work is 385.1M;
  grouping cuts lookups 24.9% (>= ~489M); avoidable assembly at A = 16 priced 173.7M (171.1M one
  backward memmove), about 301M at A = 64; an action-carrying fold would also have to beat RLE1 (95.6M).
- Binding: the fold's per-row work vs a small avoidable assembly.

**L170 [INV] - same, assembly attribution correction** - STOP
- Numbers: after LTO/inlining the 171M on the copy_within line (lanes.rs:512) was Walk::run<K> work;
  walk()'s own code costs 3.33M Ir; its callees (the run<K> lanes) 845.4M; avoidable assembly ~3.3M +
  at most the +127.2M A=16 -> 64 increment; wiring + walk 932.9M inclusive unaffected.
- Binding: PRICING-ERROR in the original attribution; verdict unchanged.

**L171 [INV] - same, second correction** - STOP
- Numbers: walk()'s out-of-line copies (60,598 memcpy calls) add 45.06M Ir, 22.90M of it the
  backward shift (PR #3010 build); avoidable assembly at A = 16 is 3.3M-48.4M Ir; fused fold floor
  (385.1M) >= 8x it, standalone (650.8M) >= 13x.
- Rescue for L169-L171: none; the assembly is not worth removing.

**L187 [INV] - wide-lane-chase (12-16 decoupled chase lanes; 16-lane AVX2 vpgatherdd kernel)** - STOP -> later rescued
- Numbers: spill audit: scalar step 0 rsp ops at 8 lanes, 24 at 12, 42 at 16 (12/16 killed by the
  frozen rule); gather kernel holds no lane state in GPRs; byte-exact on x4 (932 calls, 106.27M codes);
  7 paired rounds: no arm cuts the walk by 8.5%; gather walk 1.116 (default) / 1.150 (aligned) at
  1 worker, chase 1.51-1.75x per round at equal Ir (8.49 vs 8.47 per code): gather micro-ops; the VM's
  2 MiB L2 holds links; shipped 8 lanes ~2.3 cycles per code.
- Binding: SPILLS (scalar) and gather micro-ops (AVX2); NO-HEADROOM on the VM.
- After: the row's open line ("a scalar layout that holds more than 8 lane states without spilling")
  was realised as const-BITS 12-lane `run_out_u16_const_bits::<17|18, 12>` (src/open/out_tail_tour.rs:
  997-1009; frontier/deltas/2026-12-19-worker-kernel-stack.md:14). Gather lane state is closed
  (worse on GDS-mitigated cores).

## 7. Spelling / words / dictionary (part of spell + check, 127.8 ms x1)

**L108 [INV] - packed-word16-production-port** - STOP
- Mechanism: word length in byte 15 of the Open kernel's inline entry; lens array removed; 16-byte
  words spelled.
- Numbers: PR CI paired bench Wikidata +0.2/-0.1/+0.1% at 1/2/4T, text -0.5/-1.5/-3.2% (intervals
  hold zero); forced Open-route Wikidata 1T 1.006 [0.999, 1.013].
- Binding: NO-HEADROOM (lens is cache-resident; its load was nearly free); #2396's gain was in its
  cycle-tape speller.
- Rescue: none for the representation.

**L132 [INV] - permutation-product-discovery--cross-block-return-word-reuse** - STOP
- Numbers: 116 held-out blocks, 2,832,044 occurrences, 422,682 words, U_1 0.1697 n; previous block
  covers 0.0254 of dictionary bytes vs control 0.0286 (bar 0.25 and +0.10); four previous blocks
  0.1575 of bytes, 0.0679 of single-use bytes; 80.1% of bytes are single-use words.
- Binding: STRUCTURAL.
- Rescue: scope excluded non-exact words, other context families, wider windows.

**L164 [INV] - grothendieckian-synthesis--cells-birth-interning (T91 canonical rule names at birth in W16 Cells; bigram-hash greedy)** - STOP
- Numbers: i9 VALID, 196 eager blocks (176.4 MB): solo cell vs base 167.35 ms: intern_bw_local
  1.2733x (induce +45.85 ms, write -0.28 ms), intern_full 2.5910x (induce +267.48 ms, write -0.48 ms),
  bigram_greedy 1.6108x (induce +45.89 ms, write 2.5585x, copy loop 4.28x slower); 10 pinned copies:
  intern_full write 0.5879x but total 2.2171x (3,226.6M induce memory stalls); intern_bw_local 0.8715x
  GO only in the 10-copy standalone microbenchmark, +27.3% solo.
- Binding: CONSTRUCTION (interning inside induction: hashing and memory stalls) >> write savings.
- Rescue: none for birth-interning (global, solo, bigram-greedy, T88-T90 closed).

**L175 [INV] - decoder-composition--compact-flat-production-port** - UNRESOLVED -> rescued (OSF)
- Mechanism: CompactFlat: elimination spells each step's word onto a bounded transient tape, then
  compacts only long words into the L2-resident spelling
  (research/composition-probes/compact-flat-production-port/README.md:13-20); 512 KiB per-worker tape.
- Numbers: Wikidata x4 pool at 9 workers ties (0.9979 [0.9931, 1.0028]) while memory-controller bytes
  rise +0.475 GB per decode [+0.423, +0.527] (+19%); compute saving only at 1 and 4 workers (0.971,
  0.978); reproduces #3213 (0.996, +0.48 GB).
- Binding: DRAM/FOOTPRINT of a separately allocated tape in the memory-bound pool.
- After: "place scratch in memory the block already owns" = OSF, ADOPTED 2026-12-13.

**L184 [INV] - decoder-composition--deferred-tour-writer-cost (Qbase Program::emit/spell rewrites)** - STOP
- Mechanism: A safe 2x lookup; B (B5) spell_codes_until_long + copy_long_slice; C 8 KiB L1 tile +
  single-pass fused PCLMULQDQ CRC + aligned stores; D = C + non-temporal stores; R SSE2 pack+mask.
- Numbers: all exact on x4 (838,800,784 B, 932 programs); none beat aligned Qbase (n=9, W=4, VM,
  default + JCC-32B); default-only B/C wins (-2.3..-6.5%) were an 8.5-8.7% JCC-32B alignment trap in
  default Q::spell; under JCC Q 762.77 -> 698.18 ms; API/CPU: A 1.0278/1.0600, B 1.0397/1.0152,
  C 1.0267/1.0191, D 1.0508/1.0447, R 1.0253/1.0276. Census: 106.27M codes, 81.56% literals, 6.43% LONG
  = 81.29% of bytes. LLVM already auto-vectorizes Q::spell; A/B trade bulk copies for 5.4x more
  lookups; R adds ~10M mispredictions; C pays ~99.5 ms tile flush to save 69.0 ms CRC read-back;
  D +33 ms compute and +48-58 ms sys on cache-resident demand-zero 4 KiB pages.
- Binding: mixed: GATE/LAYOUT (alignment trap), INSTRUCTIONS (lookups), MISPREDICT (R),
  BOOKKEEPING (tile flush > CRC read-back), FIRST-TOUCH (NT on demand-zero pages).
- Rescue (row): replace only Q::spell's LONG memcpy (6.83M calls) while keeping its branchless
  low/mask loop intact under JCC-32B.

## 8. Settle: RLE1 and CRC (CRC 10.1 ms x1)

**L106 - decoder-composition--rle1-inplace-shift** - STOP
- Numbers: four exact schedules; none beats shipped in-place RLE1 on Wikidata (out-of-place 1.061x 0/21,
  best-of 1.044x, late 0.994x tie; bar <= 0.97); all RLE1 byte moves ~0.54% of a 1T decode (VM).
- Binding: NO-HEADROOM (L2-hot memmove; out-of-place into the spare buffer is colder).
- Rescue: none; "RLE1 cost that remains is mostly CRC".

**L107 - fused Segmented post-walk (#1311's fused reverse + AVX2 RLE1 + PCLMULQDQ CRC) on #2341's chunk arena** - STOP
- Numbers: 200-round three-arm VM run, text: candidate/base 1.0138 [0.9924, 1.0358], A/A 1.0041;
  600/600 byte-exact; #2341 had already cut text 1T by 4.3% by rewriting the assembly that fusion
  replaces.
- Binding: the baseline already took the gain (GATE vs a moved baseline).
- Rescue (scope): the multi-thread decode_owned / unrle_in_place path (pre-#2341 text 2T -7%,
  4T -18%) under its own frozen rule.

**L111 - CRC-32 of RLE1 runs by GF(2)[x] jumps** - null
- Numbers: 5,668 of 209,700,196 decoded bytes (2.7e-5) are RLE1 run-extension bytes, none in runs >= 64.
- Binding: STRUCTURAL (no work to skip).

**L124 - decoder-composition--code-keyed-rle1-crc-census (per-code RLE1/CRC summaries reused per visit)** - STOP
- Numbers: census exact (827,858 bands); frozen cost model PAYS on held-out (central 27.4 ms = 52.9% of
  modelled RLE1+CRC; 22% of codes; words >= 64 B carry 62%); executed CRC half FAILS: summary chain
  50.3 ms vs shipped PCLMUL fold 13.3 ms on 116 held-out blocks (3.78x); combines alone 14.6 ms
  (14.7 ns each, serial clmul + Barrett); 667k short gaps fold at 0.93 ns/B vs 0.128 bulk; per-decode
  build 6.9 ms; the model's receipt rate (0.295 ns/B) was 2.3x the fold's.
- Binding: BOOKKEEPING (serial per-visit CRC combines, short-gap folding) + PRICING-ERROR.
- Rescue: the RLE1 half is untested; long repeated words covering most output is left to placement.

**L127 - decoder-composition--rle1-crc-piece-summary (RLE1 run table + oracle CRC delivered per block)** - STOP
- Numbers: VM x4, 15 rounds: 4T sumC/real 0.9862 [0.9452, 1.0289], sumR/real 0.9968 [0.9557, 1.0396],
  sumC/bytes 0.9845; 1T sumC/real 0.9687 [0.9289, 1.0103], sumR/real 1.0045; 295,592 B of tables on x4.
- Binding: NO-HEADROOM (removing the run scan buys nothing; the 1.4-3.1% of the supplied-CRC arm
  tracks the CRC fold).
- Rescue: none for an RLE1 producer.

**L161 [INV] - grothendieckian-synthesis--forward-fibre-summaries (RLE1/CRC summaries through the clock-fibre wavefront of fixed:GF:1:4)** - STOP
- Numbers: exact (25,491,111 summaries; 116/116 lengths and CRCs from summaries alone); CRC registers
  cost 20.29 ns a piece over the plain 15.36 (A COSTLY; B OVER at 35.65); states and lengths alone
  add 2.24; row-level glue = dependent walk of |B| = 1.88x Open's visits (11.1 ns a step, ~2.5 ms a
  block).
- Binding: BOOKKEEPING (CRC registers per composition) + dependent glue walk.
- Rescue (scope): state-and-length summaries glued along Open's induction on D (untested).

**L173 [INV] - decoder-composition--count-seam-relative-fragments** - STOP
- Mechanism: (1) DIRECT-SLAB-TAPE: an island tape built directly from Open slabs; (2) FUSED-ENDPOINT-CSRF:
  zero-split count-seam relative fragments acquired inside endpoint induction (count acquisition
  D = Psi^4(Q) fused into Pass 1 and a lockstep interval backtrace), to shrink the post-build
  unrle + CRC + fold work.
- Numbers (pinned Wikidata, 7 paired 1T rounds): DIRECT-SLAB-TAPE 1.467x post-build (481.7 vs 328.3 ms,
  82.9 MB tape); CTRL 454.65 ms vs SHIPPED 462.10 (0.9852x); best CSRF-L1-SLICE 502.41 ms (1.0773x,
  0/7) and paid-hist 517.43 (1.1117x); 2T 661.35 vs 577.39 (1.0715x); post-build saves only -6.03 ms
  (-2.3%) because unrle (19.44 ms) + crc32 (17.88 ms) are 7.0% of CPU; count acquisition +58.2 ms
  (Pass 1 diag_runs +47.33 ms + lockstep backtrace +10.88 ms) to +71.9 ms; high count density
  1.14-5.85x.
- Binding: CONSTRUCTION (count acquisition in Pass 1) >> the settle work it removes.
- Rescue: none; RLE1 + CRC are only 7% of CPU, so acquisition must be nearly free.

## 9. Output memory / first touch / placement (first touch 41.3, stores 3.6 ms x1)

**L129 - decoder-composition--rle1-output-origin** - STOP
- Numbers: i9 copy-free SCa0, 12 rounds: A 82.42, B 82.39, C 82.78 ms; C/A 1.0045 [0.9842, 1.0252],
  B/A 1.0126 [0.9783, 1.0481]; DRAM C-A -0.0005 GB; 758,778,124 B literals moved (186.8 MB less).
- Binding: NO-HEADROOM (L2-hot memmove below wall and IMC resolution at 8 workers).
- Rescue: lending the caller copy (L130).

**L130 - decoder-composition--lent-late-origin** - STOP
- Numbers: i9: AL 80.82 ms, CL 80.64 ms; CL/AL 1.0020 [0.9849, 1.0195]; DRAM CL-AL -0.015 GB.
- Binding: NO-HEADROOM (the removed 186.8 MB is cache-resident suffix shifting).
- Rescue: none in this oracle cell and block API.

**L131 - decoder-composition--output-write-allocate (non-temporal stores)** - STOP (census)
- Numbers: RFO fills <= memory-controller writes + ~23 MB, <= 0.29 GB (<= 8.9 ms bandwidth-equivalent)
  in the copy-free cell; no eligible site; the 52 vs 22 ms calibration floor applies only to fresh
  whole-output memory, where VM page faults dominate and NT halves only a prefaulted copy.
- Binding: NO-HEADROOM inside the pinned contract; FIRST-TOUCH dominates fresh output.
- Rescue: fresh whole-output memory is a page-fault problem, not an RFO problem.

**L176 - decode-parallel-prefault-output (rescue r1: 1 MiB pieces, <=4 MiB ahead)** - STOP
- Numbers: r0 (8 MiB) 10T wall 0.889 but CPU 1.095, 4T 1.064; r1 10T wall 0.818 [0.807, 0.828]
  16/16, 4T 1.008, VmHWM <= +12.7 MiB, guards <= 1.024, but process CPU 1.0285 [1.021, 1.036]
  (450.5 -> 465.0 ms) > the frozen 1.02 bound.
- Binding: FIRST-TOUCH moved to a helper thread, not removed (CPU bound).
- Rescue (scope): fault population without a second thread (MAP_POPULATE / MADV_POPULATE_WRITE) or a
  size threshold; later tried at L198, L255, L256 (STOP, slice c); successor parallel copiers in
  `src/whole.rs`.

**L183 - decoder-composition--python-lent-reader (serial PyBytes::new_with fill)** - STOP
- Numbers: 1T wins (Wikidata 0.8572 [0.8478, 0.8667], text 0.9198), CPU -14-16%, RSS ~-20 MiB; but
  4T 1.1729, 10T 1.1801 (82.44 -> 97.14 ms, 2.544 -> 2.159 GB/s), 20T 1.1879.
- Binding: FIRST-TOUCH (single-threaded zero fill) + serial copy vs #3405's multi-copier fill.
- Rescue: parallel-fill Python allocation, or py-blocks lent streaming (4.983-5.039 GB/s at 10/20T).

**L188 [INV] - fill-free-construction (no zero fill of construction's output buffer and links table)** - KILL
- Numbers: U/base wall 0.974-1.018, every 95% interval contains 1, minor faults unchanged; Ir -3.72% on
  1-thread decode, -0.40% / -0.35% on decode_parallel 4 / reader 4; production workers keep
  Scratch::ll and edges between blocks, so the links fill never runs (~1.3 MB per 209.7 MB) and the
  output fill runs on < 1 Open block in 10 (0.08 B per output byte); the distillate's 1.34M fill
  stores were a fresh-scratch artefact.
- Binding: STRUCTURAL (the fill is already absent in production).
- Rescue: footprint gains need consumer delivery (b6/c1), not fill removal.

## 10. Scheduling / threads / parallel

**L139 [INV] - grothendieckian-synthesis--in-block-cut-glue-species** - STOP (paper)
- Numbers: exact split/rejoin for any permutation via C(X+T) = C(X) + C(T.L(X)) with the RLE1/CRC
  cocycle (2,406,609 cases); reaches the wall only through the one-block drain:
  Delta <= (E+R)(1-1/W) = 0.81 x 7/8 = 0.71 ms = 0.85% of the 83.88 ms destination (rule < 2%).
- Binding: HAND-OFF/SPAN (splitting moves span, not work).
- Rescue: fewer blocks than workers, or piece delivery.

**L148 - pooled-division-equal-cores-i9** - STOP
- Numbers: 10T 1.138 [1.132, 1.145] (56.7 vs 49.8 ms), RSS 1.50x, CPU 1.29x; 20T 1.50x (VOID);
  4T 0.934 (T workers 0.813, half the RSS, -15% CPU); guards at 10 faster (0.72-0.90); pool CPU
  0.357/0.475/0.782 CPU-s at 4/10/20 threads while shipped stays flat.
- Binding: pool CPU grows with threads above the knee (the row does not locate the cause; the arm is an
  unfused whole-block pool with a striped finder pre-pass).
- Rescue: a pool that bounds the above-knee growth, or use only below the knee.

**L151 - pooled-buffer-affinity-i9** - STOP
- Numbers: other-writer reuse 73.0% -> 15.0% (8W), 77.1% -> 11.8% (9W), but +0.607 / +0.734 GB DRAM
  per decode, slower 1.0159 / 1.0309.
- Binding: DRAM (LIFO recency, a likely L3-resident buffer, beats writer identity).
- Rescue: none on this lever.

**L153 - decoder-composition--staggered-phase-pool** - STOP
- Numbers: gate 7 of 9 with one block read ahead 1.1223 [1.0638, 1.1840] (115.31 vs 99.29 ms),
  +0.421 GB/decode; gate 6 two ahead 1.2183, +0.323 GB; CPU flat; peak RSS +11..+16 MiB.
- Binding: DRAM (read-ahead symbols evicted and reread); the gate removes no work.
- Rescue (scope): diagnose the +27% per-block decode inflation with per-block counters (lead 0a) or
  footprint changes (0b).

**L154 - decoder-composition--walk-phase-admission** - STOP (bound, no build)
- Numbers: walk 83.4 core-ms at 1 worker, 94.2 at 10 (x1, medians 86.0 / 110.6); a free perfect gate
  recovers <= 43-98 core-ms on x4 = 2.8-6.5% of 1513 in-API core-ms (4.4-10.0 ms wall), below the 1.12x
  cost of the nearest measured gate (L153); the probe's 2.23x L3 latency at 10 busy cores appears as
  only 1.13x in the walk.
- Binding: NO-HEADROOM (the walk is mostly latency-hidden).
- Rescue: L3-traffic reduction per byte, or destination changes (c1, b6).

**L177 [INV] - decoder-composition--grammar-cut-emission (nine cuts per block, each piece walked, RLE1-undone and CRC'd by its own worker)** - STOP
- Numbers: emission G_4 331.9 us vs shipped 489.2 us (1.652x faster; 1.486x over anchor glue + serial
  RLE1/CRC; 10 cores projected 132.5 us); acquisition 2.07 ms per block given Open's grammar (sparse
  labels 1.005, annotation 1.054, query 0.015) = ~10x the 0.20 ms saved at 4 workers, 6x the 0.35 ms
  at 10: net -1.7 to -1.9 ms per block.
- Binding: CONSTRUCTION (cut-point acquisition).
- Rescue (scope): a piece RLE1/CRC finish whose entering states and offsets come from per-segment RLE1
  summaries on Open's own anchors (no acquisition).

**L189 - producer-emitter-split (Program-tape producers + 2-3 emitters)** - KILL (paper)
- Numbers: homogeneous 10-core pool 34.2 blocks/ms; 8P+2E 15.0 (0.44x), 7P+3E 22.5 (0.66x), best 5P+5E
  0.92x before hand-off; Program hand-off ~230-285 KiB per block written and re-read across cores
  (~15-20 us) = the whole 18 us specialisation saving, which had been priced as DRAM fills at ~53
  cycles a line when #3666 shows ~3.
- Binding: HAND-OFF + PRICING-ERROR.
- Rescue: measured per-block savings above hand-off + 8.5%.

## 11. Fallback routes (non-Open blocks and route choice)

**L98 [INV] - SegScratch 512 B flat chunk arena + capped reserve_tt (PR #1819)** - STOP
- Mechanism: RSS trim of the Segmented route's walk scratch (chunked arena, capped `reserve_tt`).
- Numbers: valid i9, 18 cells x 16 rounds, 36/37 gates: text/1 RSS 0.8375 (-16.25%), Wikidata/1 RSS
  0.8882, text/8 wall 0.9247, pattern/8 0.8907; failed pattern/1 wall 1.1225 [1.0841, 1.1623]
  (41.7 -> 46.9 ms) with +21.93% retired instructions in all 16 rounds (IPC 2.38 -> 2.52).
- Binding: BOOKKEEPING instructions: in `room_segments`, room = min over 32 lanes of
  (SEG_CHUNK - l.off) with SEG_CHUNK = 512 truncates passes to ~15.5 steps (~16x below TILE = 256),
  multiplying flushes and `alloc_chunk` calls; hidden at 8-10T by L3/DRAM IPC gains, exposed when
  L1/L2-resident (frontier/deltas/2026-11-30-segmented-scratch-rss-trim-rescue-readback.md:10).
- Rescue: decouple pass length from SEG_CHUNK (L101).

**L100 [INV] - low-thread-open-unification (PR #1940)** - STOP
- Mechanism: route all sequential and low-thread worker paths through OpenCells.
- Numbers: i9, 21 cells x 12 rounds: text/1 wall 1.0240 [1.0124, 1.0358] (44.5 -> 45.6 ms); Wikidata
  1/2/3T wall 0.9383/0.8835/0.8484, RSS 0.6177/0.6245/0.4937; retired-instruction ratios text/1/2/3
  1.04826/1.04224/1.03894 vs Wikidata 0.90694/0.90842/0.90655
  (docs/notebook/2026-12-02-low-thread-open-i9-stop/README.md:51).
- Binding: extra work on text (non-Open) blocks from routing both sequential and worker paths at once
  (admission/fallback overhead suspected, not located).
- Rescue (notebook:53-58): worker-only rescue (sequential APIs stay on Cells); diagnose admission and
  fallback work before any per-block selector.

**L101 [INV] - segmented-scratch-decoupled-flush-rescue** - STOP
- Numbers: callgrind Ir, pattern 1T vs master: 1.0484 (closure flush), 1.0488 (inline), 1.0395
  (SEG_CHUNK 1024) vs bar <= 1.03; #1819 itself 1.2135 (i9 1.2193), so decoupling removes 78-82% of
  the tax; text/1 RSS 0.841 / 0.856.
- Binding: BOOKKEEPING residual (chunk-boundary spill + alloc, chunk-granular reversed assembly).
- Rescue: beyond these three variants (the coop.rs room walk was unchanged).

## 12. Other

**L133 [INV] - permutation-product-discovery--run-gcd-prevalence** - STOP
- Numbers: gcd of L-run lengths q = 1 on 453/453 blocks; every block has a length-1 run (Wikidata
  71.7% of runs, >= 40% per block); periodic synthetics miss by one run (already `repeat_cycle`).
- Binding: STRUCTURAL.

**L185 - performance-model (one small model over six releases)** - STOP
- Numbers: 28/30 calls and 9/10 gains at the right thread counts, but no gain inside its 95% interval
  (predicted/measured 0.71-5.5x), rank correlation 0.20 over ten gains; the spill term (capacity +
  DRAM bandwidth, no loads in flight) names the wrong CPU change for 0.5.10 (-38-48% vs -5-9%) and
  0.5.1 (flat vs +10%/+29%).
- Binding: PRICING-ERROR (model). Relevance: cost-map forecasts are screens, not evidence.

**L190 - dictionary-line-index, grep route** - KILL (paper)
- Numbers: the tape has no order without the chase, so a line grep pays scan, front, Pass 1,
  induction, wiring and chase (~0.76 of an 11.55M-Ir decode per full block) and still spells matched
  bytes for CRC (1.87 ns/B on the tape vs 0.075); R2-C1's 0.899 only by waiving CRC; backward search
  0.384 selective, 1.00-1.07 dense.
- Binding: order requires the chase. Rescue: an order-free line predicate.

**L191 - dictionary-line-index, count route** - KILL (design)
- Numbers: backward search leaves a \n block uncertified only where 0x0A follows four equal bytes;
  an exact local parse decides each: Wikidata 37 blocks, 111 rows, every walk 5 LF; text 17 blocks,
  35 rows; ~2.3M Ir vs the tape's 189M (front reused) or 377M of decodes; whole count projected 0.66
  of backward search vs the tape's 0.83.
- Binding: the rival is far cheaper. Rescue: only synthetic long-run inputs favour the tape.

---

## Live lessons: cost mechanisms that recur across the slice

1. **Construction/acquisition of the new intermediate dominates the consumer saving
   (BUILD-DOMINATES).** L102 (paid 1.45-2.52x vs 0.762), L103, L114, L115, L116, L119, L121, L126
   (builder/(C0+g) 6.51), L128, L135 (paid 1.76-4.57x vs 0.81-0.84 ceilings), L137 (wire 2.52x),
   L138 (wire 1.83-1.87x), L141, L146 (2.4-5.3x the per-run allowance), L147 (8.26x the walk saved), L157
   (+6,163 us for 176 us), L162 (6.93), L164 (induce +45.85 ms for -0.28 ms), L167, L172, L173
   (+58.2 ms for -6.03 ms), L177 (10x), L178 (K/B 41.3), L180, L181 (4.64x build). A body must
   arrive with its construction priced first.

2. **The shared elimination of the n-m non-anchor rows is a fixed floor that alternative routes
   inherit.** L114 (~70% of C, unchanged), L121/L128 (v4d elimination + interning 158-161 ms vs
   wavefront 166-267), L147 (36.7 ns per added step vs 9.1 break-even), L152 (no order widens
   pieces), L155 (splice 7.20 vs walk 5.10 ns/row), L157 (49k strips per block). Removing a dependent
   walk step is worth only ~2 ns (L157) to ~9 ns (L147 break-even, VM).

3. **Byte-by-byte LF spelling is a per-byte floor for walk-spelled words.** L121/L128 (~24M spelling
   LF steps), L141 (r literal LF steps = 0.072 n), L119 (spelling 0.128 n), L116 (one word walk per
   run 0.331 n), L103 (57.2 steps per singleton row). Rescues named: words not spelled byte by byte
   (K >= 2 contexts), subpath-certifying transitions (L102).

4. **Per-run / per-visit / per-piece bookkeeping consumes the latency-hiding gain.** L98/L101 (+21.9%
   Ir from flush/alloc per truncated pass), L112 (per-run cursor set-up, records, checkpoints), L109
   (rename/planning +5-6%), L113 (~6 Ir per lane-lookup output), L117 (window select), L124 (14.7 ns
   per CRC combine), L161 (20.29 vs 15.36 ns per piece), L169 (24.5 Ir per retained row), L184
   (tile flush 99.5 ms vs 69.0 ms saved).

5. **Instructions, not stores: store or byte reductions were never the bottleneck.** L114 (edge stores
   "never the cost"), L136 (-14.6% node store bytes, constructor 1.03-1.08x), L168 (-37.2% descriptor
   stores, 2.4x Ir), L166 and L179 (store shifts with Ir +0.85-2.4%), L108 (cache-resident lens load
   free), L97 (full-row fill for sparse queries), L188 (fill already absent).

6. **Register pressure and lane state.** L99 (1-4 GPR spills), L143 (packing saved no register),
   L156 (stack round-trips/spills at 8 lanes), L182 (11 -> 56 insns/step, 5 spills), L187 (24/42 rsp
   at 12/16 lanes), L165 (stack traffic +3.4M/+2.8M). The one rescue in the record changed the
   lowering, not the algorithm: const-BITS 12 lanes with 0 spills (after L187).

7. **Data-dependent branches.** L117 (branchy fast-forward 1.55x slower), L184 (R: ~10M extra
   mispredictions), L182 (6 CMOVs on the serial step), L109 (branch/memmove-bound kernels). Fewer
   kills than instruction or traffic kills, but every branchy variant lost to its branchless twin.

8. **Cache-resident movement is already free; removing it buys nothing measurable.** L106, L127, L129,
   L130, L131, L108; the in-place RLE1 memmove is L2-hot and below wall/IMC resolution at 8 workers.

9. **Added footprint becomes DRAM traffic and cancels compute in the memory-bound pool.** L175
   (+0.475 GB), L151 (+0.607/+0.734 GB), L153 (+0.421 GB), L158 (1.4-8.6x DRAM), L104 (+4.21 MiB per
   worker, L2 overflow), L103 (10x oversubscribed 128 KiB cache), L172 (6.5-9.5x scratch), L128
   (6.9 vs 2.4 MB). The rescue that worked: scratch in memory the block already owns (OSF after L175).

10. **Scanner: the lever is symbols per lookup and Ir per symbol; table capacity trades against
    packing.** L113 (2.08 sym/lookup, 11.9 Ir/sym), L149/L150 (35.5% of lookups already pack RUN
    digits), L174 (smaller B costs +7.8-14.7% Ir), L181, L182, L99. Best single-mechanism kernel gains
    are ~7-9% of a 41.6 ms stage (<= ~3.9 ms x1, below the bar).

11. **Visit-count cuts do not pay at current visit prices; the walk is latency-hidden.** L138 (27%
    fewer visits, needs >= 2.96 ns/visit; whole call 1.074/1.063), L137 (33% fewer visits, 0.55 ns
    per row budget), L157 (~2 ns per removed step), L154 (2.23x L3 latency -> 1.13x walk), L104
    (-34.4% visits still loses), L140/L144 (<= 4.9% of U_1 visits, <= 2.3 ms span), L160. Optimistic
    chase-stage ceiling for a 27-33% cut is 11.5-14.2 ms x1 before any construction (my arithmetic: 0.27-0.333 x 42.6).

12. **Structural or census kills (the needed structure is absent).** L110, L111, L117, L120, L123,
    L132, L133, L144, L145, L150, L152, L163, L186, L188.

13. **Splitting moves span, not work; parallel restructurings lose to hand-off or traffic.** L139
    (0.71 ms), L148, L153, L154, L177, L183, L189.

14. **Gate, layout and toolchain effects decide close calls; a gate-bound STOP is not a mechanism
    STOP.** L105 (later ADOPTED), L125 (layout shift on unreachable cells), L184 (8.5-8.7% JCC-32B
    trap), L107 (baseline already captured the gain), L165/L166 (the lowering, not the mechanism,
    failed the frozen screen), L179 (Rust 1.99.1 removed a historical 1.97 gain), L174/L182
    (post-#3399 baseline moved). Two-layout timing is mandatory.

15. **Pricing errors (forecast vs measurement) recur in one direction: optimistic.** L124 (model
    receipt rate 2.3x the fold; PAYS on paper, 3.78x in execution), L125 (~60% transfer), L138
    (stable constructor screen: optimistic modelled x4 wall 140.716/140.882 ms vs 146.807, a
    3.66-4.62% gain under the older wire-price pair; measured whole call 1.074/1.063;
    fenced-prefix-links/README.md:162-165), L185
    (0.71-5.5x), L189 (DRAM fill ~53 vs ~3 cycles a line), L170/L171 (LTO inlining mis-attribution
    171M -> 3.3M -> 3.3-48.4M Ir), L164 (10-copy GO, solo +27.3%), L143/L187 (VM L2 holds maps: no
    latency to hide, unlike the i9 L3 regime), L177 (fast emission, 10x acquisition).

16. **CRC is the binding settle cost; the bulk PCLMUL fold (0.128 ns/B) beats every piecewise CRC.**
    L124 (0.93 ns/B short gaps, 14.7 ns combines), L127, L161, L184 (tile flush > CRC read-back), L173,
    L106. RLE1 run work is negligible (2.7e-5 of bytes are run extensions; L109, L111).

17. **Fresh-output first touch: helpers move fault work rather than remove it; NT stores on
    demand-zero pages still pay the faults.** L176 (CPU 1.0285 > 1.02), L131, L183, L184 (D: +48-58 ms
    sys), L188.

## Open scope lines left by the slice (directions the STOPs explicitly do not close)

| row | open line (quoted or paraphrased from the row/evidence) | note |
|---|---|---|
| L102 | a transition certifying a whole repeated subpath without paying the intervening letters at construction | construction through seal is 53.3 ms x1 |
| L103 | strip-space selective materialization inside `endpoint::induced` | demand-driven; full decode needs every row |
| L104 | Pass 1 fusion + L1 = 24..32, flat-span consumers | Open1(32) beat Open1(16) by 1.7-5.4% |
| L109 | two-chain `mtf_avx2` after a latency-boundness check | MTF+RLE2 is 32.5 ms x1 |
| L112 | B kept across same-table runs, fused into chunk flush | scanner binds only at 1-2 threads |
| L118 | single-letter factoring inside C = I(w[0]) at K >= 2 | positive sub-result |
| L121 | words not spelled byte by byte (K >= 2 contexts) or B5 SIMD rank | |
| L137 | edited writer with p > 0 and wire < 0.36 ns/row | p = 1 passes 3% centrally (+0.15 ns/row) but fails both sensitivities |
| L138 | a different first-return construction reusing the matrix and inequality | |
| L146 | phrase-column translation at <= 3.6 ns per maximal run, without band inflation | free A saves 271.08 core-ms x4 |
| L156/L187 | wider lanes with a different lane-state layout | done for 12 lanes (const-BITS) |
| L160 | piece delivery with a priced later gather | |
| L161 | state-and-length summaries glued along Open's induction on D | |
| L163 | per-depth alphabet permutations | |
| L177 | piece RLE1/CRC finish from per-segment summaries on Open's own anchors | in-block split worth <= 0.71 ms (L139) |
| L178 | recompression as grammar construction | |
| L184 | replace only Q::spell's LONG memcpy (6.83M calls x4) | LONG = 6.43% of codes, 81.29% of bytes |

## Prices and counts harvested from this slice (for the vocabulary)

| quantity | value | source |
|---|---|---|
| 0.5.35 direct model base / fresh observation | 146.807 ms / 137.843 ms (x4, 10T) | cell-return-trace/README.md:180-181; fenced-prefix-links/README.md:145-147 |
| overlap rule | kappa = 0.1040663 wall-ms per core-ms; alpha = 0.1641 | cell-return-trace/README.md:182; ordered-phrase-column/README.md:32-41 |
| net requirement 3% / 10 GB/s | 50.630 / 723.390 core-ms x4; 0.476422 / 6.807078 ns per physical row (M = 106,270,324 x4) | ordered-phrase-column/README.md:43-44; implicit-first-link/README.md:142-145 |
| induction split price | 13.005070 ns/strip, 12.239199 ns/step, 13.004344 ns/band | cell-return-trace/README.md:177-178 |
| marginal wire price | 0.383914 ns/m (sensitivity 0.294-0.453); 3.76 ns per band | fenced-prefix-links/README.md:145; ordered-phrase-column/README.md:235-236 |
| optimistic chase price per removed visit | <= 1.605104 + 2.032810 ns | fenced-prefix-links/README.md:146 |
| LONG price | 8.685 ns (one-core clock), 9.431 ns at 4.881 GHz | ordered-phrase-column/README.md:237-238 |
| fresh-output first touch (x4) | 165.347 core-ms | ordered-phrase-column/README.md:64 |
| Open x1 census (233 blocks) | m 26,567,581; strips 755,021; cuts 2,668,970; bands 827,858; maximal runs 15,141,602; cap-127 records 16,320,934; LONG visits 1,708,051; join payload 32,908,218 B | ordered-phrase-column/README.md:204-213; one-sided-promises/README.md:118-128 |
| Program tape x4 | 106.27M codes (932 programs): 81.56% literals, 6.43% LONG = 81.29% of bytes; 6.83M LONG memcpy calls | L184 |
| shipped Huffman | 2.08-2.09 symbols/lookup; ~24.7 Ir/lookup; 11.9 Ir/symbol | L113, L149, L150 |
| shipped induction Ir | 668,096,857 inclusive = 250.32 Ir per cut (x1, 233 blocks) | higher-end journal:35 |
| walk step values | removed dependent step ~2 ns (four-lane walk); chase-4 5.10 ns/row (i9 pinned); independent-gather floor 0.76-1.2 ns/row | L157, L155, L135 |
| CRC | bulk PCLMUL fold 0.128 ns/B; short gaps 0.93 ns/B; combine 14.7 ns | L124 |
| RLE1 | run-extension bytes 2.7e-5 of output; RLE1 byte moves ~0.54% of 1T decode | L111, L106 |
| walk (bench-distillate, x1) | 83.4 core-ms at 1 worker, 94.2 at 10 | L154 |

## Not covered

- Rows outside lines 97-191 (slices a and c), except where a row here points to them (L198, L255,
  L256, L271, L283 named only as cross-references, not read in full).
- Evidence not opened, because the row states its binding cost explicitly: L99, L101, L103, L104,
  L106-L111, L113, L115-L124, L126-L135, L139-L142, L144, L145, L147-L155, L157-L164, L166,
  L169-L174, L177-L179, L181-L186, L188-L191. (L114's atlas page was opened only for the derived-column
  context.)
- Evidence held only on other branches or origin/evidence was not fetched: rle1-output-origin (L129),
  lent-late-origin (L130), staggered-phase-pool (L153), and all i9 bundles; their row numbers are
  taken as recorded.
- No number was recomputed from raw data; no timing, build or census was run. "My arithmetic" marks
  the few derived figures (stage-ceiling comparisons against the campaign table).
- Current production state was checked only for L105, L175, L176 and L187; other rows' mechanisms
  may since have been superseded by later work not traced here.
