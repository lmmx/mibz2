# C3 check: Runs -> Strips+ThinQ by ordered phrase translation (independent, blind)

Status: COMPLETE (2026-12-24). Role: independent checker of the C3 worker's pricing as relayed in the
task text (worker: lb 28.8, est 88.5, bookkeeping 84.7, prune). Blind: C3-price.md and every
prior-outcome record were not read. Inputs: synth/README.md, synth/tools.py, captures/ (load.py,
MANIFEST.json, blocks.md, callgrind.md), vocab/prices.md, research/cost-map/results,
research/lean-bwt, bulk-operation-synthesis/blocks.py, shipped source /home/user/scratch/pic/base/src
(mtf.rs, runs.rs, open.rs). Build-free: Python 3 + numpy only.

## Verdict: prune (on the estimate; the lower bound does not prune)

| quantity | x1 ms |
|---|---:|
| lower bound (terms unavoidable for this body) | 28.8 |
| estimate, central (shipped 127-capped record interface) | 97.6 |
| estimate range (sensitivity section) | 60.8 - 161 |
| bookkeeping inside the estimate (state that keeps the result exact) | 93.1 |
| budget as the body states it (0.394 on six stages, stale chase 42.644) | 46.0 |
| budget, each stage at its own count ratio, stale chase | 46.88 |
| budget, each stage at its own count ratio, chase 29.2 (prices.md correction) | 41.46 |
| finalist line, 0.8 x corrected budget | 33.2 |

The estimate is 2.4x the corrected budget and 2.9x the finalist line. Every sensitivity point is above
the stale budget even with a +6 ms spelling credit (52.9). The worker's verdict and lower bound are
reproduced (28.79 against 28.81). My estimate is 9 ms higher, from terms it did not charge: the
record-level interface, first touch, downstream widening and sequential traffic. Its mark-relocation
charge is too high.

## The body, as the counts implement it

Identity tiers (g = byte). Row y is suppressed iff L[y] < F[y]. For a retained x, phrase(x) is the text
between consecutive retained text positions (a maximal strictly increasing byte run), and its target
is t(x) = LF^|phrase|(x), which lies in R.

- A1, over every record of the shipped front (16.32M): the record carries byte c and width w, and its
  image start is z = C[c] + cnt[c]. Retained rows are the prefix below C[c+1]; C is mtf.rs's `counts`,
  already computed, so it costs nothing extra. No record straddles C[c+1] (0 of 686,039), but straddles
  must still be handled. A1 emits retained parts (c, r, z) and suppressed parts (row, c, w-r, z+r) into
  two packed 8 B lists, branch-free.
- A2, over suppressed parts in row order: their images lie behind (L < F puts LF(y) in an earlier
  bucket). A per-byte cursor walks the E-list already built over the image range. Inside an E-piece:
  continuation = piece.cont + c, exit = piece.exit + offset. In an implicit retained gap: continuation =
  c, exit = image - S_before. A2 appends E-pieces (start, len, cont u64, exit as R-rank, S_before),
  24 B each.
- B, over retained parts in row order after A2: 96.8% of their images lie ahead, so a second cursor
  walk over the finished E-list emits phrase runs (cont, w, t0), merging equal neighbours. LF_R of the
  run's j-th row is t0 + j (the exits design: Pass 1 needs no per-phrase counters).
- Mark: p is suppressed in 12 of 16 blocks. Decoding starts at x0 = LF^k(p) in R (the exit of p's
  E-piece) and drops k <= 7 bytes cyclically.
- Fallback: a phrase longer than 8 bytes, possible off-corpus with identity tiers, sends the block to
  the shipped path.

The Python reference body (`translate` in the witness: A1/A2/B, 24 B pieces) reproduces every retained
row's phrase and LF_R target on all 8 x1 blocks. It has 0 mismatches over 3,689,024 retained rows,
both on the shipped 127-capped records and on maximal runs.

## Exactness: PROVED informally, exhaustive to the suite bound, not Lean-checked

1. Along a suppressed LF step, F's tier strictly decreases (F[LF(y)] = L[y] < F[y]). So there is no
   all-suppressed cycle, and a phrase has at most one byte per tier.
2. LF_R(x) = C'[phrase(x)] + rank, in lex order with a proper prefix first. Since rot(t(x)) =
   phrase(x) . rot(x), equal phrases keep the order of x, and phrases that are not prefixes of each
   other compare at their first differing byte. If u is a proper prefix of u', then F[x] <= L[x] =
   u[-1] (x is retained) < u'[|u|] (u' strictly increases), so u's targets come first. A run of equal
   phrases therefore maps to consecutive targets.
3. Decoding from x0 = LF^k(p) and rotating by k reproduces the text.

Checks (witness `small`, `caps`):

- The 4,476 exhaustive small blocks give 0 LF_R mismatches and 0 decode failures for identity tiers
  and two K=2 tierings.
- All 16 captures decode exactly with the relocated mark (k in {0,1,2}).
- Forcing p into R, as the shipped decoder does, breaks LF_R in 197 of the 737 small blocks where p is
  suppressed (decode in 154). It also breaks 5 of the 6 x1 blocks where p is suppressed, 22,215 rows
  (b1 17,532; b51 3,726; b106 298; b160 352; b325 307; b216 0).

research/lean-bwt has the first-return permutation for any retained set (FirstReturn.lean) and
monotonicity on forward-literal rows (LiteralMonotone.lean). It has no theorem that the first return to
this R is C'[phrase] + rank in prefix-first lex order, so the "ordered-decoder theorem" the body cites
is not there. Exactness rests on the argument above and the exhaustive check. RLE1 and CRC are
unchanged because the output bytes are identical: 0 ms.

## Counts

x1-8 counts are exact from the captures. x1 counts are x 22.476 (records ratio 16,320,934 / 726,150)
unless marked.

| count | x1-8 | x1 |
|---|---:|---:|
| rows; suppressed | 7,199,885; 3,510,861 (48.76%) | |
| records (CAP 127), shipped -> phrase column | 726,150 -> 434,552 (0.5984) | 16.321M -> 9.767M |
| maximal runs | 686,039 -> 415,401 (0.6055) | 15.419M -> 9.337M |
| thin rows m (LIMIT 16) | 1,122,942 -> 669,637 (0.5963) | 26.568M -> 15.84M (m scale) |
| strips | 21,957 -> 13,270 (0.6044) | 755,021 -> 456k |
| distinct phrases, 3,085-6,166 a block | 33,415 (27,811 of length >= 3) | about 0.75M |
| phrase runs by length 1..8 | 148,842 / 169,180 / 71,962 / 21,280 / 3,567 / 522 / 48 / 0 | |
| maximal-run level: retained / suppressed parts | 387,742 / 298,297 | 8.715M / 6.705M |
| retained parts wholly ahead / behind / overlapping | 375,184 (96.76%) / 12,557 / 1 | |
| suppressed parts reaching ahead | 0 | |
| A2 iterations = E-pieces (gap) | 316,198 (204,892), 0.461 a run | 7.107M |
| B iterations (gap) | 422,118 (151,107), 0.615 a run | 9.488M |
| multi-iteration parts; merges | 26,331; 6,717 | 0.592M; 0.151M |
| record level (CAP 127): retained / suppressed parts | 407,564 / 318,586 | 9.160M / 7.161M |
| A2 iterations = E-pieces; B iterations | 340,200; 453,610 | 7.646M; 10.195M |
| multi-iteration parts; merges | 40,552; 38,209 | 0.911M; 0.859M |
| new E-list lines per cursor, 24 B pieces (A2 + B) | 36,957 + 91,585 | 2.889M |
| same, 16 B pieces, maximal-run level | 23,328 + 56,793 | 1.800M |

Branch outcomes are measured with a gshare proxy (12-bit history, 14-bit table of 2-bit counters) at
the record level:

| branch | miss rate | x1 misses | ms if branchy |
|---|---:|---:|---:|
| A1 retained/suppressed, per record | 0.2535 | 4.138M | 15.10 |
| A2 piece-or-gap, per iteration | 0.3683 | 2.816M | 10.28 |
| B piece-or-gap, per iteration | 0.3498 | 3.567M | 13.02 |
| A2 loop exit | 0.0484 | 0.370M | 1.35 |
| B loop exit | 0.0784 | 0.799M | 2.92 |
| B merge | 0.0448 | 0.457M | 1.67 |

Thin-row stores, simulated with fully associative LRU caches (L1d 512 lines, L2 4096 lines): the
shipped 256 per-byte streams miss 0.055 (L1) and 0.054 (L2) a thin run. The exits design, which stores
at each run's target, misses 0.220 and 0.078.

## Budget

Each stage is credited at its own count ratio (identity tiers):

- pass1: 34.534 x 0.4016 (records) = 13.87.
- arena, eliminate and seal: (9.819 + 32.666 + 10.766) x 0.3956 (strips) = 21.07.
- wire 13.312, split by atlas prices into rows (0.214 ns x m = 5.69, scaled by m', 0.4037) and bands
  (8.65 ns x 827,858 = 7.16, scaled by strips): 5.31.
- chase: 29.2 x 0.4037 (m') = 11.79.

The sum is 52.04; less the 10.58 bar, the budget is 41.46. With the stale 42.644 chase it is 46.88.
The body's 46.0 applies 0.394 to all six stages with the stale chase. The worker's corrected 40.7
applies 0.394 to 29.2. The stale chase over-credits 5.42 (the worker found 5.3). Spelling is not
credited. Per record the corrected budget is 2.54 ns. The body's "2.82 ns per original maximal run"
divides 46.0 by the 16.32M records; per maximal run it would be 2.98.

## Term-by-term check of the worker's items

| worker item | worker | check | finding |
|---|---:|---:|---|
| A1 pass over every record (lb 6.69 at 8 instr) | 19.95 | 21.71 (lb 6.67) | Reproduced. 19 instructions a record, branch-free: decode 3, image counter 3, bound load and compare 3, straddle guard 2, two packed appends and pointer advances 7, pos 1. At 0.07 ns an instruction. |
| branchy classify would add ~23.8 | 23.8 | 15.1 | Too large: gshare 0.2535 a record (a last-outcome predictor gives 0.293, 17.5 ms). The direction holds: A1 must be branch-free. |
| A2 E-structure build, 0.461 segments a run (lb 7.32) | 23.31 | 19.64 + 1.85 line share (lb 7.44) | Reproduced. Counts are exact at the maximal-run level (316,198 pieces; 298,297 parts, which x 22.07 is the worker's 6.583M). On the shipped 127-capped records: 7.161M parts, 7.646M iterations. |
| B phrase consumption, 0.615 segments a run, 96.8% ahead (lb 9.67) | 29.55 | 26.75 + 4.58 line share (lb 9.82) | Reproduced (422,118 segments; 375,184 ahead = 96.76%). |
| E-structure traffic, 9.33M pieces x 12 B | 1.34 | 1.02 (lb) | Count mislabelled: the E-list has 7.107M pieces on maximal runs or 7.646M on records. 9.33M is the phrase-run count (415,401 x 22.476). |
| part-list traffic, 16.32M x 8 B | 1.57 | 1.57 | Reproduced (inside the 2.67 sequential-traffic item). |
| exit mispredicts, 0.58M multi-segment parts + 0.15M merges (lb 2.12) | 2.66 | 4.27 (lb 2.16) | Reproduced on maximal runs, but the shipped front cuts records at 127: 0.911M multi-iteration parts and 0.859M merges. gshare gives 1.169M exit misses. Merges must be branch-free (1.67 if branchy). |
| LF state, exits design (lb 1.67) | 11.73 | 10.0 (4-20; lb 1.67) | Agree, UNKNOWN. Storing at the target adds 0.165 L1 and 0.024 L2 misses a thin run (+2.95 ms over 9.04M thin runs), mostly offset by dropping per-byte counters and starts() (-2.05). The rest is carrying phrase codes (u64, about 4) or dense ids (dictionary, about 15) to the stages after Pass 1. |
| stated interface: dense lex-ordered ids (est total 123.3) | 46.6 | not re-priced | Agree in direction: (byte, length) records cannot carry 3,085-6,166 phrases a block. Dense ids need a dictionary (0.75M inserts, a probe a phrase run) and a per-block C' sort. The exits design dominates it, so it is not in the estimate. |
| mark relocation, tracked through segments | 1.27 | 0.10 | Over-charged. x0 is the exit of the E-piece that holds p, found once a block by binary search (233 x ~0.1 us). The k <= 7 byte rotation is a per-block offset. Only downstream TERMINAL handling remains UNKNOWN. |
| exactness | PROVED | PROVED (informal) | Reproduced exactly (4,476 blocks; 16/16; 22,215 rows). Agree that no Lean theorem covers it; proof sketch added above. |
| single-pass premise refuted | PROVED | PROVED | Reproduced (96.76% ahead; 0 suppressed parts ahead). Bucket argument: L[x] > F[x] puts LF(x) >= C[L[x]] > x. |
| budget over-credit, stale chase | 5.3 | 5.42 | Reproduced. Corrected budget 41.46 by per-stage ratios (40.7 by the uniform 0.394). |
| spelling net change | +/-6 | +/-6 | Agree, UNKNOWN, excluded. On x1-8, words of at most 16 B fall 43% (1,057,954 -> 603,713), longer words rise 1.4% (64,988 -> 65,924), and single-byte visits (928,108) become single-phrase visits (517,192). Expanding 1-8 byte codes adds per-visit work. Even +6 leaves the estimate far above budget. |
| overflow fallback, phrase > 8 bytes | 0 | 0 on corpus | Agree. The captures reach 8 at most. Off-corpus, any strictly increasing run of 9+ bytes triggers it ("abcdefghi", "0123456789"). Detection is 2 instructions an A2 iteration (1.07 ms, inside A2). |
| coarse tiering K=2 (0x34): budget 14.1, lb 18.3 | prune | prune | Reproduced as prune by bound with per-stage budgets: K2 0x34 budget 9.96 (stale 12.27) against lb 25.45. All 10 K=2 splits and 4 K=3 tierings have lb > budget (tiering table below). |

## Terms the worker did not charge

- **Interface level.** The shipped front emits u16 records cut at 127 (runs.rs, CAP). A1 was charged on
  those 16.32M records, but A2, B and the mispredicts were charged at maximal-run counts. On records,
  A2 and B have 7% more iterations, merges are 0.86M rather than 0.15M, and exit misses are 1.17M
  rather than 0.73M. Merging the cut records in A1 instead costs instructions on all 16.32M records.
- **E-list line fetches at the working set's price.** With 24 B pieces the E-list is about 1 MB a block
  a thread (up to about 2 MB on the densest block), so it lives in L3. 2.889M new cursor lines x
  rand_hop_mlp_open_l3 (4.45 ns) = 12.9 ms if fully exposed. Half (6.43) is charged, because the
  per-cursor ascending streams are partly covered by the prefetchers and overlap compute.
- **Piece-or-gap selects.** Every iteration chooses between an E-piece and an implicit retained gap,
  split 35-65% either way. The gshare miss rate is 0.35-0.37 an iteration (23.3 ms if branchy), so the
  selects are in the instruction counts.
- **First touch of the new per-thread buffers.** The E-list, part lists and, if not fused, the
  phrase-run stream reach a high-water mark of about 3.6-5.4 MB a thread, or 36-54 MB a call. At
  0.197 ns/B (first touch 41.34 ms / 209.7 MB), fresh pages each call cost 7.1-10.6 ms. Aliasing dead
  later-stage scratch or pooling costs 0. UNKNOWN, 3.5.
- **Downstream symbol widening.** Band codes (w<<8|c, below 2^24) and Tile.symbol (u16, 256 =
  TERMINAL) must carry phrase codes or ids. The chase credit at the m' ratio includes put_bytes
  (32.9M x 0.095 = 3.13 ms), which do not shrink (over-credit 1.26). Longer words add a little
  long-band and long-spell work. UNKNOWN, 2.5 (1-5).
- **The body's own framing.** "39.4% fewer rows" is 39.4% fewer maximal runs: 51.2% of rows are
  retained, so rows fall 48.8%, but every stage scales with runs, strips or m', all near 0.60. The
  "translated runs (byte, length)" interface is infeasible (see the stated-interface row).

## Own price

The shipped record loops run at 0.0817 ns an instruction (Pass 1: 34.534 ms / 16.32M records / 25.9
instructions on the 1T PMU, IPC 2.66) and 0.0767 (mtf). New loops are charged 0.07 (about IPC 2.8 at
5.29 GHz), with their L3 line fetches charged separately; range 0.065-0.085. The lower bound uses
minimal instruction counts at IPC 3.7 x 5.29 GHz (0.0511 ns), above every measured decoder kernel's
IPC (2.66-2.92).

| item | count x1 | per unit | est | class | lb |
|---|---:|---|---:|---|---:|
| A1 classify + compact, every record | 16.321M records | 19 instr x 0.07 ns | 21.71 | UNKNOWN | 6.67 (8 instr) |
| A2 E-build | 7.161M parts, 7.646M iterations | 5 a part + 32 an iteration | 19.64 | UNKNOWN | 7.44 (maximal runs; 21 a part + 12 an extra segment) |
| B phrase runs (merge, exits) | 9.160M parts, 10.195M iterations | 5 + 33 | 26.75 | UNKNOWN | 9.82 |
| E-list line fetches, 24 B pieces | 2.889M lines | 4.45 ns x 0.5 exposed | 6.43 | PRICED | 0 |
| loop-exit mispredicts | 1.169M (gshare) | 3.65 ns | 4.27 | PRICED | 2.16 (0.592M multi-segment parts on maximal runs, one miss each) |
| sequential traffic: E-list writes 183.5 MB, part lists 130.6 MB written and read | 444.7 MB | 0.006 ns/B | 2.67 | PRICED | 1.02 (E-pieces, 12 B written and read) |
| LF/symbol state, exits design | 15.84M thin rows; 9.34M runs | see the term check | 10.0 | UNKNOWN | 1.67 |
| mark relocation | 233 blocks | | 0.10 | UNKNOWN | 0 |
| overflow detection (inside A2); fallback on corpus | 0 blocks | | 0 | PRICED | 0 |
| first touch of new buffers | 36-54 MB a call if fresh | 0.197 ns/B | 3.5 | UNKNOWN | 0 |
| downstream widening; put_bytes over-credit | | | 2.5 | UNKNOWN | 0 |
| spelling net change | | | 0 (+/-6) | UNKNOWN | 0 |
| **total** | | | **97.6** | | **28.8** |

**Bookkeeping: 93.1 ms.** This is the estimate less the product itself (9.337M phrase-run stores, 3
instructions each, 1.96 ms) and the downstream widening (2.5). Everything else is state that keeps the
result exact, and all of it is charged on every record and part, including the many with nothing to
merge:

- the per-record classification and its part lists (flags);
- the E-list, which is a rank log at image boundaries: continuation, exit, S_before;
- both cursor walks over it (reverse scatter and partner probes), with their line fetches and exit
  mispredicts;
- the LF/symbol state, mark relocation, overflow detection and first touch.

The saving is counted on the phrase column only after A1, A2 and B are charged on all 16.32M records.

## Ratio to the shipped kernel

The translation core costs 19 + 17.2 + 23.4 = 59.6 instructions per original record. Against the
shipped Pass 1 that is 2.3x: Pass 1 runs 25.9 instructions a record on the PMU, or 21-28 Ir a record
in callgrind (construct_first_slot8 28.0 / 23.2 / 25.0 and process_chunk_slot8 23.0 / 21.0 / 22.1 on
b1 / b51 / b379). Mispredicts are 0.072 a record against 0.083 (PMU) and 0.053-0.109 (callgrind Bcm),
about 0.9x. L3-level line fetches are 0.177 a record against about 0 for Pass 1, whose misses are
L1-to-L2 on 256 append streams (0.055 a thin run).

The ratio follows from the structure. A1 alone is a Pass-1-like record step (decode, per-byte counter,
two appends). Each record then has 1.093 image segments ((7.646 + 10.195) / 16.321), and each segment
is a cursor step with three selects (piece or gap, exit formula, merge) that costs about one Pass 1
record. At Pass 1's own measured 0.0817 ns an instruction the core is 79.5 ms, matching the estimate's
core (A1 + A2 + B + lines + exits = 78.8). The credit for all this work is about 40% of Pass 1 and of
the stages after it.

## Sensitivity and variants

- **Optimistic, 60.8.** A1 at 16 instructions (17.0). A2 and B on maximal runs, as if the front changed
  at no cost, at 26 and 28 instructions an iteration plus 4 a part (13.8, 19.5). 16 B pieces at the L2
  price, fully exposed (2.4). One exit miss per multi-segment part (2.16). Traffic 1.0, LF 4, mark
  0.02, first touch 0, widening 1. All instructions at 0.065 ns.
- **Pessimistic, 161.** A1 at 22 instructions (30.5). A2 and B at 38 and 40 an iteration plus 8 a part
  (29.6, 40.9). All lines at the L3 price (12.9). Exits plus branchy merges (5.9). Phrase stream not
  fused (4.5). LF 20, mark 1.3, first touch 10.6, widening 5. All instructions at 0.085 ns.
- **An explicit-gap (uniform) E-list** removes the selects (about -13 ms of instructions) but doubles
  the list and its lines (+6). The net is about -7.
- **A bucket-ordered fused sweep** runs B while A2 passes each byte's retained-image region. B's line
  fetches become L1/L2 hits (at most -6), but it needs per-byte part lists and an out-of-order Pass 1.
- Neither variant comes near 41.5. Clearing the budget needs the whole core under about 2.5 ns a record
  (about 30 instructions), which is less than A1 plus one cursor step.

## Tierings: prune by bound

Witness `tiers`, using the lower bound's floor model.

| tiering | suppressed rows | budget (stale) | lb | lb > budget |
|---|---:|---:|---:|---|
| identity | 48.8% | 41.46 (46.88) | 28.79 | no: pruned on the estimate |
| K2 0x34 | 20.2% | 9.96 (12.27) | 25.45 | yes |
| K2 0x3a / 0x41 | 18.4% / 15.3% | 5.91 / 5.72 | 19.52 / 19.36 | yes |
| K2 0x5b / 0x61 | 13.0% / 13.1% | 0.23 / 1.37 | 14.99 / 14.68 | yes |
| K2 0x2c / 0x30 / 0x6e | 16.0% / 16.3% / 16.5% | < 0 | 26.39 / 26.50 / 11.10 | yes |
| K2 0x20 / 0x7b | 0.0% / 2.8% | < 0 | 26.02 / 9.67 | yes |
| K3 0x34,0x61 | 23.8% | 15.96 (18.89) | 25.78 | yes |
| K3 0x30,0x61 / 0x41,0x61 / 0x30,0x41 | 20.6% / 16.9% / 20.9% | 7.33 / 7.91 / 10.08 | 26.88 / 19.62 / 27.15 | yes |

## Calibration against the twin-copy pattern

This body shows the phantom that #4010's twin-copy case warns about. Charged as the body frames it, "a
pass over the run stream", the translation is A1 alone: 6.7 ms at the floor and 21.7 at the estimate.
That fits the 46 ms budget and would score as a winner. Charging the state that keeps the result exact
adds about 71 ms: the E-list as an image-boundary rank log, two cursor walks, exits, LF/symbol state,
mark relocation and overflow detection. Both independent pricings charge it and prune (worker: 84.7 of
88.5 is bookkeeping; this check: 93.1 of 97.6). The screen passes this control.

Effort and charge are kept separate:

- Search effort was Python on this container, not decoder CPU: the witness `all` takes 71 s, plus
  earlier exploratory scripts.
- Charged decoder CPU is the x1 ms above.
- Measured whole-call wall time: none (build-free; no native timing).

## Next action

No native build: est/budget is 2.35 by this check and 2.2 by the worker's. Record C3 as a calibration
control that the screen passes. Neither identity tiers (pruned on the estimate) nor coarse tiers
(pruned by bound) are worth reviving unless a body makes the whole translation core cheaper than about
30 instructions a record.

## Witness

The captures are pinned by captures/MANIFEST.json (16 blocks: x1-8 and dev-8). Decoder source:
/home/user/scratch/pic/base/src. Run `python3 -I c3_witness.py all` (71 s; numpy; load.py's capture
path). Script sha256: ea5353c4aa807051bff2c6f70bb1e191bb58df9baa7805e9887a0a9e73dc2c6e. Key output:

```
small identity: 4476 blocks, LF_R mismatching 0, decode failures 0; p forced into R in 737: LF_R broken in 197, decode broken in 154
small K2_split1: 4476 blocks, LF_R mismatching 0, decode failures 0; p forced into R in 669: LF_R broken in 196, decode broken in 154
small K2_split2: 4476 blocks, LF_R mismatching 0, decode failures 0; p forced into R in 136: LF_R broken in 2, decode broken in 0
x1-8 {"sup": 3510861, "n": 7199885, "p_sup": 6, "lfr_mismatch": 0, "decode_ok": 8, "maxruns0": 686039, "maxruns1": 415401, "recs0": 726150, "recs1": 434552, "m0": 1122942, "thin1": 669637, "strips0": 21957, "strips1": 13270}
ref body (cap=1e9) x1-8: A_iter 316198 A_gap 204892 B_iter 422118 B_gap 151107 merges 6717 multi 26331 linesA 34664 linesB 84892 Rparts 387742 Sparts 298297 phrase_runs 415401 mismatch 0
ref body (cap=127) x1-8: A_iter 340200 A_gap 219456 B_iter 453610 B_gap 157224 merges 38209 multi 40552 linesA 36957 linesB 91585 Rparts 407564 Sparts 318586 phrase_runs 415401 mismatch 0
gshare: A1 0.2535/record; A2 piece-or-gap 0.3683, B 0.3498, A2 exit 0.0484, B exit 0.0784, B merge 0.0448 per iteration
scatter: misses per thin run: shipped L1 0.055 L2 0.054; exits L1 0.220 L2 0.078
tiers: identity budget 41.46 (stale 46.88) lb 28.79; every K2/K3 tiering lb > budget
```

<details><summary>c3_witness.py</summary>

```python
#!/usr/bin/env python3
"""C3 check witness (build-free; numpy). Usage: python3 c3_witness.py [small|caps|ref|branch|scatter|tiers|all]
Inputs: paid-inversion-climb/captures (load.py, PIC_CAPTURES), bulk-operation-synthesis/blocks.py."""
import sys, json
from collections import OrderedDict
import numpy as np
REPO = '/home/user/mibz2'
sys.path[:0] = [REPO + '/research/explorations/paid-inversion-climb/captures',
                REPO + '/research/explorations/bulk-operation-synthesis']
from load import blocks, load
LIMIT, X1_RECORDS = 16, 16_320_934

def runs_of(v):
    chg = np.flatnonzero(v[1:] != v[:-1]) + 1
    st = np.concatenate([[0], chg]); return st, np.diff(np.concatenate([st, [len(v)]]))

def setup(b, g=None):
    B = load(b); L = np.asarray(B.L); n, p = B.n, B.p
    psi = np.asarray(B.psi).astype(np.int64); walk = np.asarray(B.walk).astype(np.int64); T = np.asarray(B.text)
    F = L[psi]; LF = np.empty(n, np.int64); LF[psi] = np.arange(n)
    g = np.arange(256) if g is None else np.asarray(g)
    sup = g[L] < g[F]; rj = np.roll(walk, 1)          # rj[j] = row whose rotation starts at text position j
    return B, L, n, p, LF, T, sup, rj

def phrase_column(b, g=None):
    """direct construction: phrase (forward string) and LF_R target (R-rank) of every R row, R order"""
    B, L, n, p, LF, T, sup, rj = setup(b, g)
    J = np.flatnonzero(~sup[rj]); nJ = len(J); plen = np.diff(np.concatenate([J, [J[0] + n]]))
    assert plen.max() <= 8
    key = np.zeros(nJ, np.uint64)
    for t in range(int(plen.max())):
        key |= np.where(plen > t, T[(J + t) % n].astype(np.uint64) << np.uint64(8 * (7 - t)), np.uint64(0))
    R = np.flatnonzero(~sup); ridx = np.full(n, -1, np.int64); ridx[R] = np.arange(nJ)
    owner = rj[J[(np.arange(nJ) + 1) % nJ]]
    ph = np.empty(nJ, np.int64); ph[ridx[owner]] = np.arange(nJ)
    order = np.lexsort((plen[ph], key[ph]))            # C'[phrase] + rank, lex order, prefix first
    LFp = np.empty(nJ, np.int64); LFp[order] = np.arange(nJ)
    tgt = ridx[rj[J][ph]]
    return dict(B=B, L=L, n=n, p=p, LF=LF, T=T, sup=sup, J=J, plen=plen, key=key, ph=ph, order=order,
                LFp=LFp, tgt=tgt, ridx=ridx)

def caps():
    tot = {}
    for b in blocks():
        d = phrase_column(b); L, n, p, sup = d['L'], d['n'], d['p'], d['sup']
        mism = int((d['LFp'] != d['tgt']).sum())
        k, x0 = 0, p                                   # relocated mark: x0 = LF^k(p) in R, skip k bytes
        while sup[x0]:
            x0 = d['LF'][x0]; k += 1
        x = int(d['ridx'][x0]); seq = np.empty(len(d['J']), np.int64)
        for t in range(len(seq)):
            x = int(d['order'][x]); seq[t] = x
        st, ln = d['J'][d['ph']][seq], d['plen'][d['ph']][seq]
        idx = (np.repeat(st, ln) + np.arange(ln.sum()) - np.repeat(np.cumsum(ln) - ln, ln)) % n
        sp = d['T'][idx]; ok = bool(np.array_equal(np.concatenate([sp, sp])[k:k + n], d['T']))
        Lp = d['key'][d['ph']] ^ d['plen'][d['ph']].astype(np.uint64)
        s1, w1 = runs_of(Lp); s0, w0 = runs_of(L)
        o = dict(sup=int(sup.sum()), n=n, p_sup=int(sup[p]), lfr_mismatch=mism, decode_ok=int(ok),
                 maxruns0=len(w0), maxruns1=len(w1), recs0=int(((w0 + 126) // 127).sum()),
                 recs1=int(((w1 + 126) // 127).sum()), m0=d['B'].meta['m'],
                 thin1=int(w1[w1 <= LIMIT].sum()), strips0=d['B'].meta['strips'], strips1=int((w1 > LIMIT).sum()))
        print(b, json.dumps(o))
        if b[0] == 'x1':
            for kk, v in o.items():
                tot[kk] = tot.get(kk, 0) + v
    print('x1-8', json.dumps(tot))

def small():
    """exhaustive suite: LF_R formula and relocated-mark decode, three tierings; forcing p into R"""
    from blocks import exhaustive_suite
    def lf_of(L):
        order = sorted(range(len(L)), key=lambda i: (L[i], i)); LF = [0] * len(L)
        for j, i in enumerate(order):
            LF[i] = j
        return LF, [L[i] for i in order], order
    suite = exhaustive_suite()
    for name, g in (('identity', list(range(256))), ('K2_split1', [0] + [1] * 255), ('K2_split2', [0, 0] + [1] * 254)):
        bad = fail = forced = forced_bad = forced_fail = 0
        for blk in suite:
            L, p = list(blk.col), blk.primary; n = len(L); LF, F, psi = lf_of(L)
            ref = []; y = p
            for _ in range(n):
                y = psi[y]; ref.append(L[y])
            for force in (False, True):
                sup = [g[L[y]] < g[F[y]] for y in range(n)]
                if force:
                    if not sup[p]:
                        continue
                    sup[p] = False; forced += 1
                R = [y for y in range(n) if not sup[y]]; rid = {y: i for i, y in enumerate(R)}; ph, tg = {}, {}
                for x in R:
                    s = [L[x]]; z = LF[x]
                    while sup[z]:
                        s.append(L[z]); z = LF[z]
                    ph[x] = tuple(reversed(s)); tg[x] = z
                order = sorted(R, key=lambda x: (ph[x], rid[x])); lfp = {x: R[j] for j, x in enumerate(order)}
                m = sum(lfp[x] != tg[x] for x in R)
                k, x0 = 0, p
                while sup[x0]:
                    x0 = LF[x0]; k += 1
                inv = {v: u for u, v in lfp.items()}; out = []; x = x0
                while len(out) < n + k:
                    x = inv[x]; out.extend(ph[x])
                ok = out[k:k + n] == ref
                if force:
                    forced_bad += (m > 0); forced_fail += (not ok)
                else:
                    bad += (m > 0); fail += (not ok)
        print(f'small {name}: {len(suite)} blocks, LF_R mismatching {bad}, decode failures {fail}; '
              f'p forced into R in {forced}: LF_R broken in {forced_bad}, decode broken in {forced_fail}')

def gshare(outcomes, hist_bits=12, table_bits=14):
    """2-bit counters indexed by (pc ^ global history): a proxy for a real predictor's miss count"""
    T = [2] * (1 << table_bits); h = miss = 0; mask = (1 << table_bits) - 1; hm = (1 << hist_bits) - 1
    for o in outcomes:
        i = (0x5a5 ^ h) & mask; t = T[i]
        miss += (t >= 2) != o
        T[i] = min(t + 1, 3) if o else max(t - 1, 0); h = ((h << 1) | o) & hm
    return miss

def translate(recs, C, PB=24, LOG=None, Bd=None, gmin_bytes=None):
    """reference body: A1 classify+compact, A2 E-build (row-ordered E-list, implicit retained gaps, exits as
    R-ranks), B phrase runs (per-byte cursors, merges). recs: (byte, width) in L order."""
    ops = dict.fromkeys(('A_iter', 'A_gap', 'B_iter', 'B_gap', 'merges', 'multi', 'linesA', 'linesB',
                         'B_lookup_parts', 'B_lookup_iter'), 0)
    Bd = [C[c + 1] for c in range(256)] if Bd is None else Bd     # retained iff row < Bd[c] (identity: C[c+1])
    gmin_bytes = set() if gmin_bytes is None else gmin_bytes
    cnt = [0] * 256; Rc = [0] * 256; RL, SL = [], []; pos = 0
    for c, w in recs:                                  # A1
        k = cnt[c]; cnt[c] = k + w; z = C[c] + k; r = min(max(Bd[c] - pos, 0), w)
        if r:
            RL.append((pos, r, c, z)); Rc[c] += r
        if w - r:
            SL.append((pos + r, w - r, c, z + r))
        pos += w
    Es, El, Ec, Ex, Eb = [], [], [], [], []
    def first(row):
        lo, hi = 0, len(Es)
        while lo < hi:
            mid = (lo + hi) // 2
            if Es[mid] + El[mid] <= row: lo = mid + 1
            else: hi = mid
        return lo
    def walk(parts, cur0, emit, A):
        cur, last = {}, {}
        for (s, w, c, z) in parts:
            if c not in cur:
                cur[c] = first(cur0(c)); last[c] = -1
            k, zz, sc, rem, it = cur[c], z, s, w, 0
            while rem:
                it += 1; line = k * PB // 64
                if line != last[c]:
                    ops['linesA' if A else 'linesB'] += 1; last[c] = line
                inE = k < len(Es) and Es[k] <= zz
                if LOG is not None:
                    LOG['EA' if A else 'EB'].append(int(inE))
                if inE:
                    seg = min(rem, Es[k] + El[k] - zz); cont = Ec[k] + (c,); ex = Ex[k] + zz - Es[k]
                    adv = zz + seg == Es[k] + El[k]
                else:
                    nxt = Es[k] if k < len(Es) else (s if A else 1 << 40)
                    sb = Eb[k] if k < len(Es) else emit.supp
                    seg = min(rem, nxt - zz); cont = (c,); ex = zz - sb; adv = False
                    ops['A_gap' if A else 'B_gap'] += 1
                emit(sc, seg, cont, ex, s); zz += seg; sc += seg; rem -= seg; k += adv
                if LOG is not None:
                    LOG['XA' if A else 'XB'].append(int(rem > 0))
            cur[c] = k; ops['A_iter' if A else 'B_iter'] += it; ops['multi'] += it > 1
            if not A and c not in gmin_bytes:
                ops['B_lookup_parts'] += 1; ops['B_lookup_iter'] += it
            if A:
                emit.supp += w
    def e_emit(sc, seg, cont, ex, s):
        Es.append(sc); El.append(seg); Ec.append(cont); Ex.append(ex); Eb.append(e_emit.supp + sc - s)
    e_emit.supp = 0
    walk(SL, lambda c: C[c] + Rc[c], e_emit, True)
    runs = []
    def r_emit(sc, seg, cont, ex, s):
        same = bool(runs) and runs[-1][0] == cont
        if LOG is not None:
            LOG['M'].append(int(same))
        if same:
            runs[-1][1] += seg; ops['merges'] += 1
        else:
            runs.append([cont, seg, ex])
    r_emit.supp = e_emit.supp
    walk(RL, lambda c: C[c], r_emit, False)
    ops.update(Rparts=len(RL), Sparts=len(SL), E_pieces=len(Es), phrase_runs=len(runs))
    return runs, ops

def ref(cap=10 ** 9):
    tot = {}
    for b in blocks():
        if b[0] != 'x1':
            continue
        d = phrase_column(b); L, T = d['L'], d['T']; n = d['n']
        C = np.concatenate([[0], np.cumsum(np.bincount(L, minlength=256))]).astype(np.int64).tolist()
        st, wd = runs_of(L); recs = []
        for s, w in zip(st.tolist(), wd.tolist()):
            while w:
                x = min(w, cap); recs.append((int(L[s]), x)); w -= x
        runs, ops = translate(recs, C)
        J, plen, ph, tgt = d['J'].tolist(), d['plen'].tolist(), d['ph'].tolist(), d['tgt'].tolist()
        Tl = T.tolist(); i = bad = 0
        for cont, w, t0 in runs:
            for j in range(w):
                q = ph[i]
                if tuple(Tl[(J[q] + t) % n] for t in range(plen[q])) != cont or tgt[i] != t0 + j:
                    bad += 1
                i += 1
        ops['mismatch'] = bad + abs(i - len(ph)); ops['records'] = len(recs)
        for k, v in ops.items():
            tot[k] = tot.get(k, 0) + v
    sc = X1_RECORDS / 726_150
    print('ref body (cap=%d) x1-8' % cap, json.dumps(tot))
    print('  x1 (x%.3f)' % sc, {k: round(v * sc / 1e6, 3) for k, v in tot.items()})

def branches(cap=127):
    """gshare proxy misses: A1 retained/suppressed branch per record; A2/B gap-or-piece branch and
    loop exits per iteration; B merge branch per emitted piece (x1-8, records as shipped, cap 127)"""
    tot = {}
    for b in blocks():
        if b[0] != 'x1':
            continue
        B = load(b); L = np.asarray(B.L)
        C = np.concatenate([[0], np.cumsum(np.bincount(L, minlength=256))]).astype(np.int64).tolist()
        st, wd = runs_of(L); recs = []; pos = 0; cls = []
        for s0, w in zip(st.tolist(), wd.tolist()):
            while w:
                x = min(w, cap); c = int(L[s0]); recs.append((c, x)); cls.append(int(pos < C[c + 1])); pos += x; s0 += x; w -= x
        LOG = {k: [] for k in ('EA', 'EB', 'XA', 'XB', 'M')}; LOG['A1'] = cls
        translate(recs, C, LOG=LOG)
        for k, seq in LOG.items():
            t = tot.setdefault(k, [0, 0]); t[0] += len(seq); t[1] += gshare(seq)
    sc = X1_RECORDS / 726_150
    for k, (cnt, miss) in tot.items():
        print('%-3s branches %8d  gshare misses %7d  rate %.4f  x1 %.3fM misses = %.2f ms at 3.65 ns' % (
            k, cnt, miss, miss / cnt, miss * sc / 1e6, miss * sc * 3.65e-6))

def scatter():
    """L1d (512 lines) / L2 (4096 lines) fully associative LRU misses of the thin-row queue stores:
    shipped 256 per-byte append streams vs the exits design (store at the run's LF_R target)"""
    from collections import OrderedDict
    def sim(stores):
        d1, d2, m1, m2 = OrderedDict(), OrderedDict(), 0, 0
        for a in stores:
            for line in {a // 64, (a + 31) // 64}:
                for d, cap in ((d1, 512), (d2, 4096)):
                    if line in d:
                        d.move_to_end(line)
                    else:
                        d[line] = None
                        if d is d1: m1 += 1
                        else: m2 += 1
                        if len(d) > cap: d.popitem(last=False)
        return m1, m2
    tot = dict.fromkeys(('ship_thin_runs', 'ship_l1', 'ship_l2', 'exit_thin_runs', 'exit_l1', 'exit_l2'), 0)
    for b in blocks():
        if b[0] != 'x1':
            continue
        B = load(b); L = np.asarray(B.L)
        st, wd = runs_of(L); pos = [0] * 256; stores = []
        for c, w in zip(L[st].tolist(), wd.tolist()):
            if w <= LIMIT:
                stores.append(c * (1 << 22) + pos[c] * 2); pos[c] += w
        m1, m2 = sim(stores); tot['ship_thin_runs'] += len(stores); tot['ship_l1'] += m1; tot['ship_l2'] += m2
        C = np.concatenate([[0], np.cumsum(np.bincount(L, minlength=256))]).astype(np.int64).tolist()
        runs, _ = translate([(int(L[s0]), int(w)) for s0, w in zip(st, wd)], C)
        stores = [t0 * 2 for ph, w, t0 in runs if w <= LIMIT]
        m1, m2 = sim(stores); tot['exit_thin_runs'] += len(stores); tot['exit_l1'] += m1; tot['exit_l2'] += m2
    print('scatter x1-8', json.dumps(tot))
    print('  misses per thin run: shipped L1 %.3f L2 %.3f; exits L1 %.3f L2 %.3f' % (
        tot['ship_l1'] / tot['ship_thin_runs'], tot['ship_l2'] / tot['ship_thin_runs'],
        tot['exit_l1'] / tot['exit_thin_runs'], tot['exit_l2'] / tot['exit_thin_runs']))

def tiers():
    """monotone tierings: per-stage-ratio budget (chase 29.2; stale 42.644) and the floor model of the lb
    (A1 8 instr a record; A2, B 21 instr a part + 12 an extra segment at IPC 3.7 x 5.29 GHz; E traffic 24 B
    a piece at 0.006 ns/B; one exit miss a multi-segment part; LF floor 1.67 ms x m'/m), x1-8 maximal runs"""
    ST = dict(pass1=34.534, arena=9.819, eliminate=32.666, seal=10.766, wire=13.312, chase=29.2, chase_stale=42.644)
    NS = 1 / 3.7 / 5.29; M_X1 = 26_567_581
    tierings = [('identity', list(range(256)))]
    for s0 in (0x20, 0x2c, 0x30, 0x34, 0x3a, 0x41, 0x5b, 0x61, 0x6e, 0x7b):
        tierings.append((f'K2 0x{s0:02x}', [0] * s0 + [1] * (256 - s0)))
    for a, b2 in ((0x30, 0x61), (0x34, 0x61), (0x41, 0x61), (0x30, 0x41)):
        tierings.append((f'K3 0x{a:02x},0x{b2:02x}', [0] * a + [1] * (b2 - a) + [2] * (256 - b2)))
    for name, g in tierings:
        t = {}
        top = [max(x for x in range(256) if g[x] == g[c]) for c in range(256)]
        gmin = {c for c in range(256) if g[c] == min(g)}
        for b in blocks():
            if b[0] != 'x1':
                continue
            d = phrase_column(b, g); L = d['L']
            Lp = d['key'][d['ph']] ^ d['plen'][d['ph']].astype(np.uint64)
            s1, w1 = runs_of(Lp); s0_, w0 = runs_of(L)
            C = np.concatenate([[0], np.cumsum(np.bincount(L, minlength=256))]).astype(np.int64).tolist()
            _, ops = translate([(int(L[a]), int(w)) for a, w in zip(s0_, w0)], C,
                               Bd=[C[top[c] + 1] for c in range(256)], gmin_bytes=gmin)
            o = dict(sup=int(d['sup'].sum()), n=d['n'], recs0=int(((w0 + 126) // 127).sum()),
                     recs1=int(((w1 + 126) // 127).sum()), m0=d['B'].meta['m'], m1=int(w1[w1 <= LIMIT].sum()),
                     s0=d['B'].meta['strips'], s1=int((w1 > LIMIT).sum()), **ops)
            for k, v in o.items():
                t[k] = t.get(k, 0) + v
        sc = X1_RECORDS / t['recs0']
        rr, rm, rs = 1 - t['recs1'] / t['recs0'], 1 - t['m1'] / t['m0'], 1 - t['s1'] / t['s0']
        saved = (rr * ST['pass1'] + rs * (ST['arena'] + ST['eliminate'] + ST['seal'])
                 + (rm * 5.69 + rs * 7.16) / 12.85 * ST['wire'])
        budget, stale = saved + rm * ST['chase'] - 10.58, saved + rm * ST['chase_stale'] - 10.58
        nS = t['Sparts'] * sc; nR = t['B_lookup_parts'] * sc
        A1 = 8 * NS * X1_RECORDS * 1e-6
        A2 = (21 * nS + 12 * (t['A_iter'] * sc - nS)) * NS * 1e-6
        Bm = (21 * nR + 12 * (t['B_lookup_iter'] * sc - nR)) * NS * 1e-6
        lb = A1 + A2 + Bm + t['A_iter'] * sc * 24 * 0.006e-6 + t['multi'] * sc * 3.65e-6 + 1.67 * (t['m1'] / t['m0'] * M_X1) / 15.84e6
        print(f'{name:16s} suppressed {t["sup"] / t["n"]:.4f}  r_rec {rr:.4f} r_m {rm:.4f} r_strips {rs:.4f}  '
              f'budget {budget:6.2f} (stale {stale:6.2f})  lb {lb:5.2f} (A1 {A1:.2f} A2 {A2:.2f} B {Bm:.2f})  '
              f'{"PRUNE by bound" if lb > budget else "lb under budget"}')

if __name__ == '__main__':
    what = sys.argv[1] if len(sys.argv) > 1 else 'all'
    if what in ('small', 'all'): small()
    if what in ('caps', 'all'): caps()
    if what in ('ref', 'all'): ref(); ref(127)
    if what in ('branch', 'all'): branches()
    if what in ('scatter', 'all'): scatter()
    if what in ('tiers', 'all'): tiers()
```

</details>
