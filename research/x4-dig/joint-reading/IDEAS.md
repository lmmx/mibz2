# Joint reading (Huffman + MTF + RLE2): round 1 idea list

Lens 5 of 8 (run 20261217T204856Z-ac351a). Baseline v0.5.33 (3271d52f), Wikidata x4, the
#3481 direct placement that `decode_parallel` runs on the i9 cell (`attempt_budget`).
Shares below are this VM's first sample at W=4 (1,800 in-API core-ms; Huffman 212 = 11.8%,
front 198 = 11.0%, candidates ~2-3% per the 17 Dec ledger). The goal (10% of total) is
~180 core-ms, i.e. **about half of Huffman + front together**. Any idea that touches only one
of the two stages is capped by that stage's share, which is just above or below 10%.

## Recorded failures this list must escape (all read in frontier/dead-ends.tsv)

| failure | what killed it |
|---|---|
| rle2-executing-huff-front (#36 row) attempt 1 | RLE2 state *inside the serial Huffman step*: 11 -> 56 insns/step, spills, lost K=3 packing |
| rle2-executing attempt 2 (PAIR32 MTF) | 31.7 KiB step tables vs 2 KiB STEPS: L1d misses + branch misses |
| rle2-executing attempt 3, two-lane Huffman (#18, #20, #34) | two blocks' (or two lanes') root LUTs overrun 32 KiB L1d; smaller B loses K-packing |
| multi-symbol tables K=4 / B=11 (#3, #14) | 48 KiB tables > L1d; store/extract uops |
| combined-operand direct u8 (#35) | 3-indirection spelling + 4.6x table build; receipt larger than SymBuf |
| run-streak SWAR parse (#30) | streak steps are <= 3.27% of Huffman steps |
| lane-parallel AVX2 Huffman, gathers (#24) | needs fewer instructions per symbol, not latency hiding (11.9 Ir/sym shipped) |
| within-block speculative Huffman (#10, #22, #23) | symbol-index drift; phase evidence 0.03 bit/sym |
| two-chain symbolic MTF (#21) | interleaving two MTF chains +8-12%: kernels are branch/memmove-bound, not latency-bound |
| front s<17 splits, tiled bitmaps, second() rewrites (#11, #13, #16) | mispredicts at the 84.8%/13.7% split; any cold call spills YMM; JCC sensitivity |
| mtf-fold (#1, #12, #16) | wins Wikidata (-7.6% worker CPU JCC) but text guard +36% (late not-Open refusal), runs swap |
| dated-mtf (#3510), recency buckets (#3505) | help high-index Column corpora; Wikidata 4T 1.105 (indices are small; pshufb front is right) |
| staggered phase pool (#32) | coarse phase gating removes no work; read-ahead symbols evicted |

## Mechanisms (distinct cost removed), with best case as % of in-API core-ms

| id | mechanism | cost it removes | best case | escapes |
|---|---|---|---|---|
| SP | **Software-pipelined joint loop**: one loop body carries a Huffman batch of chunk k+1 and a front (MTF+RLE2) step of chunk k, the front lagging ~100 symbols in L1 | the non-overlapped latency of the shorter chain: Huffman is an L1 load-use chain (peek -> LUT -> shift), the front a 2-cycle pshufb chain plus bitmap scans; run separately, each leaves the other's ports idle | <= front share (~9-11%) | #36-1: adds no state to the Huffman step (separate registers, separate chain); #18/#20/#34: one table set, no L1 doubling; #21: heterogeneous chains (load-port vs port-5), not two copies of one branch-bound kernel |
| NX | **Cross-stage interleave**: Huffman of block i+1 threaded through the spelling/finish loop of block i in one instruction stream (software SMT) | Huffman latency hidden under finish's store/miss stalls | <= Huffman share (~11%) | #32 gated phases coarsely (no overlap); here the overlap is inside the OoO window |
| FF | **Front folded into construction's first pass** (mtf-fold revival with not-Open refusal decided before the fold) | record store + reload + a loop's overhead | 3-5% | #12's text-guard loss came from late refusal; refuse from the admission sample first |
| CF | **Chunk-fused front**: run the front on each ~1 KiB Huffman chunk while L1-hot; no SymBuf flush copy, no Pass-1 reread | 100 MB of SymBuf write + reread per x4 decode | 1.5-2.5% | not a failure class on record (SymBuf handover #3399 kept the buffer) |
| DC | **Deferred counts**: drop `cnt[c] += len` from the front's record step; histogram where records are consumed | a store-forwarded RMW per record (60 M per x4) | ~2% | #16 tried store narrowing, not count removal |
| CE | **Candidate search removal / fusion**: chain block ends from the Huffman read instead of a parallel magic scan | the parallel magic scan | <= 2.7% | n/a |
| LB | **LUT-carried bitmaps**: each LUT entry carries its 3 symbols' literal/RUNB bits; Huffman ORs them into the front's bitmaps | front Pass 1 | ~0.5-1% | #36-1 put RLE2 *arithmetic* in the step; this is two ORs |
| BH | **Lazy table build**: build only root entries reached | per-block LUT construction (~9% of Huffman per #35's S0 build share) | ~1% | #35's build was 4.6x S0; this shrinks S0's |
| RD | RUN-digit absorption in the LUT | streak steps | <= 0.4% | does **not** escape #30: discarded |
| DM | recency/dated MTF for Wikidata's front | pshufb chain | ~0 | does **not** escape #3510/#3505 on small-index Wikidata: discarded |
| TH | Huffman and front on different threads (producer/consumer) | none (wall only) | <= 0 CPU | CPU is the currency: discarded |
| WR | wider records (rank carried for construction) | moves a lookup, removes none | ~0 | discarded |
| MI | construction keyed on MTF ranks instead of bytes | -- | invalid: LF needs bytes | discarded |

Ranking by best case: NX (~11%) > SP (~10%) > FF (3-5%) > CE (2.7%) > CF (~2%) > DC (~2%) > BH, LB (~1%).

## Ceilings to measure (oracle arms, all exact, same binary, env-selected)

- **F** (front free: recorded run records swapped in, `front_compact` skipped): bounds SP, FF,
  CF's front part, DC, LB.
- **H** (Huffman free: recorded symbols swapped in, the read skipped): bounds NX, BH, LB's
  Huffman part.
- **HF** (both free): bounds any joint reading mechanism.
- **HFC** (also the candidate search): the whole reading lens.

If F and H each fall below 10%, no single-stage idea can reach the goal alone; SP (the
largest joint mechanism) is capped by min(H, F) of overlap.
