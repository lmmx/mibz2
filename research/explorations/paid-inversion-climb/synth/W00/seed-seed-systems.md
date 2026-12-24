# W00 seed: seed-systems lens (SIMD/streaming, memory locality, bzip2 format invariants, stage fusion and representation, speculation and placement)

Status: COMPLETE (wave 0, build-free). Pin: decoder origin/master 10ffe9de12b6, release 0.5.35, route 10t_direct.
Units: x1 CPU ms over the 233 Open blocks. Whole call 352.677. Bar 10.58. The stage sum of the nine typed stages is 345.693.
Nothing was compiled and no corpus or capture was rebuilt. Python ran only on the captures and the synth tools.
New types are registered in synth/types.md: `CLinks`, `LitMap`, `PhraseTable`.

## Picks (ranked by plausibility)

| # | root | budget | slug | lb | est | p | complete |
|---|---|---:|---|---:|---:|---:|---|
| A | RawRuns->Output | 335.11 | `output-l3-evict` | 319.3 | 346.9 | 0.05 | yes |
| B | RawRuns->Tour | 207.28 | `chase-huff-coschedule` | 187.8 | 210.3 | 0.04 | yes |
| D | Induced+ThinQ->Output | 183.97 | `wire-run-contract-k3` / `-k1` | 156.8 / 167.5 | 193.5 / 193.7 | 0.03 | yes |
| C | Syms->Tour | 165.70 | `chase-mtf-coschedule` | 155.6 | 175.1 | 0.02 | yes |
| E | Links->Output | 159.89 | `copy-phrase-spell` | 91.3 | 163.0 | 0.02 | no (constructor open) |

No pick clears its budget at est. Every pick depends on one UNKNOWN, named below, and one cheap probe could settle it.
A and B are new to the record: grep found no clflush, L3-eviction or cross-stage co-scheduling rows in map/,
dead-ends.tsv or the deltas. D is a systems constructor for a line the record STOPped. C and E are recorded for
their bounds.

### A. RawRuns->Output, `output-l3-evict` (p 0.05)
Mechanism. After the 32 KiB CRC tile pass, Finish issues one CLFLUSHOPT per 64 B output line. Comet Lake has
CLFLUSHOPT but no CLWB or CLDEMOTE. The decoder never reads those lines again, and each costs one writeback
either way. Without the flush they stay in the inclusive 20 MiB L3 until LRU evicts them. With it, the
destination's L3 footprint per worker stays at one or two tiles. This changes no format or artefact. It is a
few lines in the Finish CRC loop and needs B5 for the unsafe intrinsic. The owning card,
hot-loop-chain-spelling-production, is unheld.
Why (PRICED from measured pieces, but cross-release):
- L194 (stops-c §9) measured IMC traffic at 4.5-5.6 B per output byte with the whole-output destination and
  1.1-1.3 B/B without it. Fresh output costs 5.16 KiB per 4 KiB page, or 1.29 B/B (extras.txt). That leaves
  about 2.1-3.0 B/B of induced traffic: working sets evicted from L3 and back-invalidated out of L2.
- Direct/stream route factors give 16.8 ms x1 of excess outside wiring. This is my arithmetic from direct x
  (1 - 1/factor): mtf 1.84, pass1 3.70, induction 6.13, chase 5.56, huffman -0.42. The stages with large
  working sets carry it.
- L3 demand is a 1.1-1.4 MB hot set per worker x 10, plus up to 40 in-flight page tapes (about 10 MB), plus
  the output stream, against 20 MiB inclusive.
- Systems corollary (UNKNOWN until measured on 0.5.35 direct). At 10 GB/s the controller ceiling of 33.9 GB/s
  allows at most 3.39 B/B in total. 4.5-5.6 B/B at 6.1 GB/s would be 27-34 GB/s, which is at the ceiling now.
  If that holds on 0.5.35, no CPU-only body reaches 10 GB/s without cutting DRAM traffic. The principal should
  read back uncore IMC bytes per output byte for the current direct x4 call (one perf run). That one check
  matters more than any pick here.
Decomposition `clflushopt-after-crc`: the nine existing stages, unchanged, plus a new EvictOutput step
(Output -> Output; 3,276,526 lines x1).
- EvictOutput costs 3.28 M x 3 ns = 9.8 ms est. The lb is 0.8 ms (one µop per line). The dirty-line flush price
  at ten threads is UNKNOWN, and no atlas price exists.
- Recovered memory time: est 0.5 x 17.2 = 8.6 ms, lb 17.2 + 10 = 27.2 ms (all of the positive route excess plus
  10 ms of spelling's byte term).
- Totals: est 345.69 - 8.6 + 9.8 = 346.9 (fails). lb 345.69 - 27.2 + 0.8 = 319.3 (passes). Uncertainty 0.8.
- Kill test: the native probe flushes after CRC, then reads back IMC B/B and per-stage cycles. Kill if IMC
  B/B drops below 0.5 or if chase plus induction cycles drop below 3%.

### B. RawRuns->Tour, `chase-huff-coschedule` (p 0.04)
Mechanism. While block i's 12-lane chase runs, the worker decodes Huffman symbols of the next block i+1 in
about 10-15-symbol chunks between lane rounds. The chase already uses the line-fill buffers: 12 lanes at about
96-cycle contended L3 latency gives about 8 cycles/hop, against 7.825 measured. It leaves issue slots idle at
IPC 1.12. The Huffman decode is a latency chain through L1-resident tables (IPC 1.93, 0.0477 mispredicts/sym).
It needs no fill buffers beyond its sequential input.
Why (PRICED from PMU counters):
- The chase has about 22.5 free slots per hop (4 x 7.825 - 8.798), or 597 M x1.
- Huffman needs 13.446 x 24.97 M = 336 M instructions, 56% of those free slots.
- At the chase's clock, Huffman is 174.4 M cycles, or 35.8 ms.
- There are 0.94 symbols per hop.
Decomposition `chase-huff-coschedule`:
- Existing: scan residue, mtf, pass1, arena, eliminate, seal, wire.
- New FusedChaseHuff (Links(i), RawRuns(i+1) -> Tour(i), Syms(i+1)):
  - est: chase x 1.20 (ROB/RS and register pressure; 12 lane cursors plus about 6 Huffman registers
    exceed 16 GPRs, so expect spills) + 55% of Huffman left unhidden = 51.2 + 19.7 = 70.9, against 78.4
    separate.
  - lb: x 1.05 and 10% unhidden = 48.4.
- Totals: est 217.86 - 7.6 = 210.3 (fails). lb 187.8. Uncertainty 0.7.
Holds:
- The Huffman kernel is the scanner, held by scanner-window-composition. The body must call it unchanged, as a
  chunked callee.
- Claiming block i+1 early is a scheduling seam. If it is in src/parallel.rs, it is held by
  low-thread-open-unification.
- So B cannot be implemented until those are released or a worker-internal two-block Plan API exists.
- Kill test: an offline microbench pairing the shipped chase loop with the shipped scanner on one captured
  block.

### D. Induced+ThinQ->Output, `wire-run-contract` (p 0.03)
Mechanism. This is the alphabet-DAG literal contraction fused into wiring at run granularity. It keeps 4 B links
at the original row index, so nothing is compacted and the footprint does not double. These are the record's
reopen terms.
- Seal walks d in order and emits `LitMap` (0.5 ms).
- Wiring walks k in target order. It flags pulled targets by gathering from the L1-resident LitMap. The order
  test is constant per (source band, target char bucket).
- For each run of consecutive pulled targets (4,028 runs a block, 10.49 rows a run), one affine band lookup
  finds the target's own slice of q and band words. That lookup is prefetchable from the sequential k stream.
  The run writes source links (succ of the target, w ++ c) and mints (code, c) through a small L1 hash.
- Pulled rows' own links are not written.
- Bands+ThinQ->Output is the same body plus a band-start rank index, about 4-5 ms more, because seal no longer
  hands over the d->k inverse.
Why:
- PROVED (exhaustive finite check). The strict rule is exact on the whole small suite: 13,428 block x order
  cases (three orders), 0 mismatches, for K = 1, 3 and unbounded.
  - The contracted chase must keep original hop counts on periodic small blocks.
  - Cycle safety is `dagOrderElim_no_full_cycle` (AlphabetDagElim.lean:79).
  - `T.possible(["CLinks"],["Output"])` = True.
- PRICED (16 dev captures, pooled). The strict rule removes 31.45% of visits at K=1, 42.80% at K=3 and 43.70%
  unbounded. The record's held-out figures are 32.02 / 42.42 / 42.92. Literal visits are 74-93%.
  Merged words crossing 16 B are 0.00-0.26% of m, so LONG growth is negligible.
Decomposition `wire-run-contract-k3`:
- seal 10.77 + LitMap 0.5 (lb 0.1).
- WireRunContract:
  - est 32.3 = base 10.87 (retained 15.20 M rows x 0.214 + bands 7.16 + 0.46) + LitMap gather 8.0
    (0.3 ns x m) + runs 6.6 (938.5 k x 7 ns, pipelined) + pulled rows 2.8 + K=2,3 chain levels 4.0.
  - lb 16.6.
- chase on CLinks: est 31.7 (60% realisation of the cost-map per-visit price), lb 24.4.
- spell+check: est 118.2 (60% of the 23.1 ms rows-term cut, plus 4 ms for the dictionary growing from 13 KiB
  to about 40-60 KiB, past L1), lb 104.9.
- Totals: est 193.5 (fails by 9.5), lb 156.8. Uncertainty 0.5.
Decomposition `wire-run-contract-k1`: est 193.7, lb 167.5. That is WireRunContract 27.2, chase 34.6,
spell 120.6 and seal plus LitMap 11.27.
The 60% haircut comes from L138. Its 27% visit cut, with a 0.32 ns/m constructor, measured 1.074 / 1.063 on
whole fresh VM calls. That needed at least 2.96 ns per removed visit. Lesson 11: visit cuts do not pay because
the walk is latency-hidden. Even at the full cost-map price (3.64 ns per removed visit), K=3 is only 176.9 at
est, 7 under budget.
Decisive UNKNOWN: realised ns per removed visit on the i9 fresh direct route.

### C. Syms->Tour, `chase-mtf-coschedule` (p 0.02)
This is the same placement as B with a partner that is lighter on holds: block i+1's MTF in block i's chase. It
is not a second producer of run records, but it is code-adjacent to the program-retained-ranks hold. MTF is
less latency-bound (IPC 2.68, 26.24 instructions/run, 428 M x1 = 72% of the chase's free slots).
- est: chase x 1.2 + 70% of MTF unhidden = 74.0, against 75.2 separate. Total 175.1 (fails).
- lb: x 1.05 and 30% unhidden. Total 155.6.

### E. Links->Output, `copy-phrase-spell` (p 0.02)
This is the open LZ77-copy line, priced from the systems side. There are 4.93 M phrases x1 at 42.5 B a phrase.
Phrase dispatch is charged at about 6 ns: 0.5-1 mispredicts, setup and the copy tail, 29.6 ms in all. The
byte copies from recent output (L2/L3) are 10.5 ms. Floors are 54.99 and phrase-head chasing 7.9.
- est: 163.0, taking 60 ms for the open PhraseTable constructor (the principal's ceiling is 60-70).
- lb: 91.3, with the constructor at no less than one pass over links (8 ms).
Phrase-boundary mispredicts alone can reach 18 ms (4.93 M x 3.65 ns). Whether the oracle's 96.2 ms charges them
is UNKNOWN.

## Pruned at seed (derivations; PRICED unless marked)
- Induced+ThinQ->Links (13.5). Fused seal+wire (D5 at -2.6) plus direct wiring at stream speed
  (13.312/1.70 = 7.83) gives an lb of 10.77 + 7.83 - 2.6 = 16.0 > 13.5.
- Bands+ThinQ->Links (2.73). m scattered link stores at 0.214 ns cost 5.69 > 2.73.
- Induced->Bands (0.19). Reading Induced and writing 827,858 bands costs more than 0.19.
- Bands+ThinQ->Tour (45.38). Contraction without the spelling credit: wire 23.3 + chase 24.4 = 47.7 > 45.38.
- Arena->Induced (22.09) and Strips->Bands (42.67), two-block interleaved branchless elimination (the L224
  rescue).
  - Two arenas take about 248 KB of the 256 KiB L2, so steps move toward the L3 price (18.0 against 4.5 ns).
  - Strips->Bands: with zero mispredicts (the whole 11.8 ms pool), 41.45 of the 53.25 ms remain. That leaves
    1.2 ms for branchless overhead, and BM1 alone is 1.17x.
  - Arena->Induced: about 25 ms remain against 22.09, unless IPC rises at least 1.15x with no L2 penalty
    (UNKNOWN, unlikely).
- Links->Tour (32.06). The chase is at the fill-buffer limit. L2 residency needs about 2 B/link or less, which
  is impossible with codes when m > 65,536. Compact links, u16 links and propagation blocking are STOPs (L275,
  stops-b wiring row).
- Tour->Output (117.25). Spelling mispredicts total 15.27 ms (0.1574 per visit). LONG control is at most
  6.3-7.1 (L257) and SIMD literal batches about 1 (L35). Clearing the bar would take removing 70% or more of
  all spelling mispredicts at zero cost. Left to the words lens.
- RawRuns->Syms, Syms->Runs, RawRuns->Runs. These are held (scanner-window-composition, program-retained-ranks).
  Kernel bounds: at most 3.9 ms, at most 10.3 ms, and 4.5-12.4 ms (L182 spills).
- NT tile copy (spell into an L1 tile, then NT-store it). An NT store to a zeroed dirty line writes both back,
  so writes reach up to 2x per fresh page. NT is in the first-touch STOP family.
- First-touch provisioning, THP scratch (dTLB 1-2%), CRC per-word combine (14.7 ns serial), speculative
  placement and mremap (63 ms copy), Plan-side direct spelling (constraint (a)), the counting chase. All are
  STOP rows.
- x4 identical-stream dedup: REJECTED. It is a benchmark artefact that fails the distinct corpora, not a decoder
  mechanism.

## Evidence classes
- PROVED:
  - CLinks exactness on the exhaustive small suite: 13,428 cases, 0 mismatches, K = 1, 3 and unbounded.
  - Cycle safety: AlphabetDagElim.lean:79 `dagOrderElim_no_full_cycle` (probe file; the 2026-12-24 delta checks
    it).
  - `T.possible` True for CLinks->Output, Induced+ThinQ->CLinks and CLinks->Links. Non-refutation only.
- PRICED:
  - Dev-capture contraction fractions and LONG growth.
  - Route excess of 16.8 ms. Output lines 3.28 M.
  - Chase and Huffman free-slot arithmetic.
  - All lb/est above (fitted prices; an lb counts only the terms its body cannot avoid).
- UNKNOWN:
  - The CLFLUSHOPT price.
  - Whether L194's IMC B/B transfers to 0.5.35 direct.
  - The co-schedule overlap fraction and register spills.
  - The realised value of a removed visit on the i9.
  - The PhraseTable constructor.
  - The spelling decomposition: cost map 72.8 ms non-floor against the PMU's 14.5-14.8 ms for LONG visits.

## Resume (all from /home/user/mibz2; scratch scripts were not kept, so the formulas are below)
- Dev fractions. Use `load(b)` with `off`, `wlen`, `text`, and `F = text[off % n]`, `Lb = text[(off-1) % n]`.
  pull = (wlen == 1) & (index != 0) & (rank[Lb] < rank[F]), with rank taken from order-frozen.tsv (byte_all
  column). The count removed at bound K, per maximal streak s of pulled visits, is s - s // (K+1).
- Exhaustive check. For env in `T._small()`, take `link, mark, n = env["Links"]`. pred is the inverse of the
  successors. The predicate is pullable(v) = literal, v != mark[1], rho(last(w(pred v))) < rho(w(v)[0]). Absorb
  greedily along the tour with at most K per absorber. Chase the contracted map from mark[1], stopping at
  len(link) original hops or at n bytes, and compare with env["Output"].
- Next step for the panel: the IMC readback named under A. Then a native probe for A, which is cheapest, and an
  offline microbench for B. Neither needs a full decoder build.
