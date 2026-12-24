# R3 pass1-without-arena: Pass 1 reduced to what forward band simulation (P8) needs

Status: **FINAL (2026-12-24). Verdict: STOP, an exact null.** Pass 1 contains no arena-specific work, so the
saving attributable to removing the arena inside Pass 1 is 0 ms. Build-free throughout. Raw outputs are in
`rounds/R3/pass1-without-arena/`. Since this round started, principal P9 has VM-rejected the P8 body, so the
P8-side table findings (M3, M4) only matter if some future F-piece consumer survives.

## Question
Open's Pass 1 costs 2.046 ns per MTF record, 33.41 ms x1 pf (map/prices.md s3 row `pass1`, stale). If bands
come from forward simulation (P8), the arena and its gap interleaving go away. This file answers five questions:
1. What do P8 and Open's wiring/chase/spell still need from Pass 1?
2. What does Pass 1 do beyond that?
3. What is the minimal work per record class?
4. How much saving comes from removing arena-specific work, and how much is generic tuning?
5. Can the F-piece table be emitted in Pass 1's single sweep, or does it need a second sweep over strips only?

## Mechanism (exact)

### M1. What P8, wiring, chase and spell read from Pass 1
Sources: master 9792490c, src/open.rs:398-438 and 516-565 (`take_thick`, `process_chunk_slot8_avx2`) and
774-878 (`construct_first_slot8`).

| consumer | needs | where it comes from |
|---|---|---|
| bucket starts C | C = prefix sums of `Runs.counts[256]` | the **MTF front, before Pass 1** (src/runs.rs:151-152). Pass 1 does not compute it |
| R membership, D-ranks | the running retained count m; R = rows of runs <= 16, plus p | Pass 1 `m`, the thin/thick branch, and the primary split |
| P8 band starts | R-components in L order with their D-starts. D(g0) = g0 minus the thick rows before g0 | complement of the strip list (pos, w): computed on the fly, nothing stored |
| P8 path steps | F-piece table. **Strip image:** f_s = C[c] + tb_s + TR_c(s), width w_s, pos_s. **Image gap:** F-range, plus a bucket-relative I-start equal to tb of the previous same-byte strip | strip list `edges` = (pos, tb = thin_a, w<<8\|c), plus thick_rows[a] (maintained by Pass 1) and C |
| P8 move pointers / directory | pidx(pos_s) and pidx(g0), or idx[z >> 6] | **not available online** (counterexample in Exactness). Needs a post-pass (M4) |
| band successor I(y) | base_c + rel I-start + offset | thin counts (lazy, from the slot cursors) and tb |
| wiring | Q_a: D-ranks of byte a's retained rows in L order; links[D+i] = code \| Q_a[I+i] | Pass 1 thin queues (one 32 B iota store and one cursor store per thin run) |
| chase | links, and mark = D(p) | Pass 1 `mark` / `mark_byte` |
| spell / settle (RLE1 + CRC) | band words F[y_j], i.e. the bucket byte of each piece | P8 plus C. Nothing from Pass 1 |

### M2. What Pass 1 does, item by item
Every item is needed by P8 or by Open's wiring, so none of them is arena work:
- record decode and the thin/thick branch;
- thin queue store;
- push_slow chunk/epoch handling (the storage format of Q);
- 127-continuation merge (R is defined on maximal runs);
- 12 B strip record;
- thick[a] and thick_rows[a];
- primary split;
- mark;
- lazy thin counts.

`out.resize(n+16, 0)` is scratch for Q (the out-scratch-flat feature).

The arena's work is all in elim_construct (`rank_nodes_from_edges`, src/open/endpoint/out_scratch_flat/retained.rs:22-117):
- domain-gap and strip nodes, flat_atom words, and a counting-sort scatter of images by byte (loop 1);
- image-gap nodes from tb differences (loop 2);
- closure links;
- zero-width gap slots: 0.276 domain plus 0.335 image per strip, which P8 drops.

P8's price already credits all of this: arena 8.82 ms sits inside its "replaced 47.84 ms". **Arena work inside
Pass 1: none.** The only arena-facing value Pass 1 writes, tb (to_field = thin_a under retained-ranks), is also
an input to P8's gap I-starts and to its f_s.

### M3. One-sweep F-piece emission (answer to the sweep question: one sweep suffices for the table)
C is known before Pass 1, and LF is monotone within a byte. So when `take_thick` meets strip s of byte c:
1. Compute f_s = C[c] + thin_a + thick_rows[a]. This is the pre-retained-ranks to_field plus C[c].
2. If f_s > end[c], emit the gap piece [end[c], f_s), with relative I-start equal to the tb of the previous strip
   of byte c (0 for the first).
3. Emit the image piece (f_s, w, pos_s), then set end[c] = f_s + w.

After the pass, run a loop over the 256 bytes. It emits each final gap [end[c], C[c+1]) where nonempty, and the
whole bucket for bytes with no strips.

Pieces go into per-byte segments sized from counts known before Pass 1. The capacity is
2·floor(counts[c]/17) + 1, plus 2 for byte L[p] when p splits a thick run. That is about 0.118 n slots reserved,
of which only 1.685 per strip are touched. The bound held on 16/16 blocks.

Two alternatives to the per-byte segments:
- an L-order append array with per-bucket next links, which the directory makes unnecessary to sort;
- a second sweep over strips only (0.755M x1), a counting sort by the exact thick[a]. It is needed only when one
  contiguous F-ordered array is wanted.

### M4. Move pointers and directory (a post-pass that is not over strips only)
pidx at fragment starts and at R-component starts merges the L-tiling (1.724 per strip) with the F-tiling (1.685
per strip): **2.57M x1 merge steps**.

The alternative is the directory idx[z >> 6] (P9's kernel): 3.28M cells x1, with 1.392 pieces per cell. Its
forward scan per step has mean **0.244**: 84.2% zero, 99.60% at most 3, maximum 9. The per-fragment pointer gives
mean 4.575 (67.2% zero, 9.0% at 9 or more), which agrees with P9's native 4.124. With b = 5 the scan mean is
0.153 and 99.986% of steps need at most 3.

The directory can be filled online per bucket (cells and pieces are both monotone within a bucket), with 256
fix-ups for cells that straddle a bucket boundary. Fragment targets can then be read as idx[pos_s >> 6] plus a
short scan, replacing the merge.

The lane (harness/src/bin/lane.rs:152-317, read only) does more than this contract needs: an extra record sweep
to count (`cnt`, `thin`, both computable from Runs.counts, plus a capacity-bounded or chunked Q), a counting sort,
a merge for targets, and an idx scan.

### M5. Minimal per-record work by class (x1 exact counts: census-text A, block-costs.tsv)
- **Thin, width 1** (10,851,740) and **thin, width 2-16** (3,534,847). One record each. Needed per record:
  decode, class test, cursor load, one vector store, cursor store, and m += w. The chunk/epoch test is batched.
  - Shipped: 20 insns / 22 uops / 4.28 cycles (docs/site/stages/pass-1.md).
  - Minimum: about 15 uops; pos is derivable as m plus the total thick rows (the DLT idea).
- **Thick first record** (755,015, giving 755,021 fragments after primary splits) plus **continuation records**
  (1,179,332). Needed per strip: the merge loop over 1.48-1.56 continuations, one 12 B strip record,
  thick[a] and thick_rows[a], and the primary check. The irreducible cost of the branchy design is the
  mispredicts:
  - thin-to-thick entry, 0.724 per strip;
  - merge-loop exit, 0.217;
  - push_slow, 0.056.

  That models 0.75M x1. The measured BrMiss/kB of 6.44 implies about 1.35M.
- **P8 additions:** f_s (one add) and M3 (about 12 uops plus 28 B of stores per strip).

## Exactness
- **Law.** LF maps the L-run [pos_s, pos_s+w) rigidly to [C[c] + rank_c(pos_s), ... + w). Also
  rank_c(pos_s) = tb_s + TR_c(s): the retained plus thick rows of byte c before pos_s, both running counts in L
  order.
  - Between consecutive same-byte images, the F-rows are exactly LF of byte c's retained rows lying between the
    two strips in L. So the gap's length is tb_s - tb_prev and its relative I-start is tb_prev.
  - R-components are the complements of the fragments. D(g0) = g0 minus the widths of earlier fragments.
- **Verified exactly on 23 blocks** against the lf/psi/R oracles. These are 16 fresh blocks (fit 200, 24, 106,
  164, 79, 20, 35, 56; held-out 339, 421, 319, 379, 346, 244, 405, 278) and all 7 blocks with p inside a thick run
  (54, 63, 101, 216, 231, 303, 415). The checks:
  - f_s == lf[pos_s] for every strip;
  - the F-piece set built from Pass-1 outputs equals the oracle pieces (label or byte change of frag∘psi,
    principal scan_len.py);
  - image-gap I-starts equal the oracle I-rank of psi(gap start);
  - domain-gap D-starts and D(p) equal the oracle values;
  - Open arena init_nodes = strips + nonempty domain gaps + nonempty retained-coordinate image gaps equals
    block-costs.tsv `init_nodes`;
  - strips, m and records equal block-costs.tsv (records also equal the manifest).
  - All pass (`xcheck.txt`).
- **Counterexample: online move pointers.** L = b^40 c a^40 (n = 81) is a primitive BWT (LF is one 81-cycle).
  F-row 0, the start of the b-strip that Pass 1 sweeps first, lies in the image of the a-strip at L position 41,
  which comes later (`cex.py`, `cex.txt`). So pidx needs a post-pass, or per-bucket buffering doing the same
  merge work.
- **Edge cases:**
  - Primary: p is in R, and the thick run containing it is split into fragments [s, p) and [p+1, s+w), as Open
    does (verified on the 7 blocks).
  - Periodic blocks: the R1 Q1 contract (gcd reduction) runs before Pass 1, unchanged.
  - Malformed input: the bad-origPtr check comes first, and non-injective record streams take `maximal()`.
    C comes from the same records.
  - RLE1/CRC: untouched, because Pass 1 writes no output bytes.
  - Capacity bound (M3): #pieces(c) <= 2·#fragments(c) + 1, and #fragments(c) <= floor(counts[c]/17) + [c = L[p],
    p splits a thick run].

## Counts
Command: `python3 p1count.py IDS > out_*.jsonl` (all 8 blocks in about 1 s), `python3 agg.py out_8a.jsonl
out_8b.jsonl > agg_16.txt`, `python3 dirscan.py IDS > dirscan_*.jsonl`. "Thick" is the thick first record and
"cont" the continuation records.

| block | records | thin w=1 | thin 2-16 | thick | cont | strips | F-pieces | dom gaps | merge steps | steps | scan frag / dir6 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 200 | 60,966 | 41,867 | 10,027 | 4,009 | 5,063 | 4,009 | 6,097 | 2,169 | 12,275 | 51,904 | 3.75 / 0.30 |
| 24 | 59,144 | 37,006 | 13,402 | 3,666 | 5,070 | 3,666 | 6,069 | 2,507 | 12,242 | 60,344 | 4.09 / 0.22 |
| 106 | 58,910 | 36,502 | 13,681 | 3,644 | 5,083 | 3,644 | 6,148 | 2,625 | 12,417 | 52,296 | 4.00 / 0.24 |
| 164 | 103,057 | 69,828 | 26,219 | 2,197 | 4,813 | 2,197 | 3,966 | 1,909 | 8,072 | 38,919 | 4.70 / 0.19 |
| 339 | 55,851 | 35,561 | 11,762 | 3,264 | 5,264 | 3,264 | 5,287 | 2,104 | 10,655 | 53,724 | 3.41 / 0.21 |
| 421 | 58,892 | 37,532 | 12,773 | 3,586 | 5,001 | 3,586 | 6,042 | 2,570 | 12,198 | 52,503 | 3.53 / 0.22 |
| 319 | 59,146 | 35,987 | 15,158 | 2,884 | 5,117 | 2,884 | 4,958 | 2,214 | 10,056 | 48,069 | 3.34 / 0.20 |
| 379 | 109,201 | 73,576 | 27,288 | 4,192 | 4,145 | 4,192 | 7,403 | 3,541 | 15,136 | 50,824 | 9.91 / 0.34 |
| 79 | 66,590 | 45,371 | 11,325 | 4,913 | 4,981 | 4,913 | 7,733 | 2,897 | 15,543 | 59,520 | 4.24 / 0.31 |
| 20 | 58,019 | 35,133 | 14,214 | 3,740 | 4,932 | 3,740 | 6,145 | 2,495 | 12,380 | 48,221 | 4.42 / 0.26 |
| 35 | 69,760 | 45,610 | 15,654 | 3,496 | 5,000 | 3,496 | 6,093 | 2,724 | 12,313 | 57,599 | 5.25 / 0.28 |
| 56 | 139,376 | 98,675 | 33,973 | 2,275 | 4,453 | 2,275 | 4,088 | 1,993 | 8,356 | 36,684 | 6.80 / 0.23 |
| 346 | 55,147 | 33,256 | 13,153 | 3,660 | 5,078 | 3,660 | 6,042 | 2,465 | 12,167 | 50,732 | 4.14 / 0.26 |
| 244 | 57,517 | 36,629 | 13,072 | 2,632 | 5,184 | 2,632 | 4,549 | 2,071 | 9,252 | 47,296 | 3.03 / 0.17 |
| 405 | 73,622 | 47,366 | 18,382 | 2,884 | 4,990 | 2,884 | 5,080 | 2,338 | 10,302 | 49,705 | 4.02 / 0.20 |
| 278 | 136,595 | 100,773 | 29,057 | 2,181 | 4,584 | 2,181 | 3,962 | 1,909 | 8,052 | 35,987 | 5.50 / 0.22 |

**Pooled per-strip ratios** (16 blocks, x1 = ratio x 755,021):

| quantity | per strip | x1 |
|---|---:|---:|
| F-pieces | 1.6846 | 1,271,944 |
| of which image gaps (1.029x Open's retained-coordinate gaps, from bucket splits) | 0.6846 | |
| L-pieces | 1.7240 | 1,301,621 |
| merge steps | 3.4086 | 2,573,566 |
| thin/thick transitions | 1.4475 | |
| thick after thick | 0.2762 | |
| strips with w >= 127 | 0.2166 | 163,522 |
| queue chunks | 0.0564 | 42,572 |
| init_nodes (exact x1: 2.3880) | 2.3893 | |

Steps (oracle) are 0.391 m on these blocks, against P9's exact native 0.423 m. The oracle band counts are within
3 of Open's per block, and they are used only to count steps.

Primary-split blocks (`out_ptick7.jsonl`): p-run widths 33 to 8,085, all checks pass. All 233 blocks are
primitive (R1 Q1).

## Charged budget (x1, pf/10T; `price.py`, `price.txt`)

**Pass 1 baseline and what is inside it**

| item | count | price (cited) | ms |
|---|---:|---|---:|
| Pass 1 stage as priced | 16,320,934 records | 2.046 ns (prices.md s3 `pass1`, **stale**: plan.py:354 "retained-ranks replaces this pass on fused routes") | 33.41 |
| thin runs | 14,386,587 | pass1_thin_run 0.86 (i9p:5167, H) | 12.37 |
| strips (incl. merges and misses) | 755,021 | pass1_thick_strip 12.1 (i9p:5174, M, a residual) | 9.14 |
| zero-fill | 7.81 MB | pass1_out_zero_byte 0.045 (i9p:5181, 10t_par_fused bytes) | 0.35 |
| **bottom-up shipped Pass 1 (= P8's contract)** | | | **21.86** |
| stale stage minus bottom-up: no cited primitive accounts for it. The stage predates the shipped kernel, and #3840 shows pooled par_fused buffers are not refilled. It is not an identified workload, so it is not a saving | | | 11.53 |
| mispredicts inside the thick price | 0.75M modelled / 1.35M measured | branch_miss 3.65 (i9p:5146) | 2.75 / 4.93 |
| **arena-specific work inside Pass 1** | 0 items | | **0.00** |

**P8 tables (CONDITIONAL on a live F-piece consumer)**

| item | count | price (cited) | ms |
|---|---:|---|---:|
| one-sweep F-piece emission: uops | 12/strip | 0.039 ns/uop DERIVED = 0.86 / 22 uops | 0.35 |
| one-sweep F-piece emission: stores | 28 B/strip | word_copy_chunk32 0.017/B (i9p:4989) | 0.36 |
| one-sweep F-piece emission: final gaps | 256 x 233 | as above | 0.01 |
| one-sweep F-piece emission: total | | | 0.73 |
| second sweep over strips only (alternative) | 0.755M | (counting_sort_strips_rank 2.95 + gather_img_gaps_abs 3.62) VM x 0.430 (prices.md s6, DERIVED) | 2.13 |
| principal's P8 F-piece charge | 0.755M | elim_construct floor 7.79 | 5.88 |
| move pointers by merge | 2.57M steps | filter_thin_runs 2.74 VM x 0.389 (DERIVED proxy) | 2.74 |
| directory idx>>6, branchless per-piece fill | 1.27M pieces + 3.28M cells | 10 uops x 0.039 + 2 B/cell x 0.017 | 0.61 |
| directory idx>>6, branchy per-cell scan (upper) | | | 4.20 |
| **P8 tables total** (emission plus pointers/directory) | | | **0.97-3.47** |
| vs the 5.88 charge, P8-side only | | | saving 2.41-4.91 |

**Generic headroom, NOT arena-attributable**

| item | estimate | prior screens |
|---|---:|---|
| thin path at about 15 uops | 3.94 ms | hot-loop-chain-pass1 V1-V16: KILL |
| thick path at 1.0-1.8 misses, about 31 uops | 3.25-5.46 ms | |
| measured kernel gains | best 0.8917 default / 0.9739 JCC-32B, at most ~1% of decode | dead-ends.tsv:214-223 |
| thick path inlined (V3) | 0.9505 / 1.0187 | KILL |
| split-flatq (FlatQ + SplitMtf) | | STOP #3800 (+1.2% Wikidata x4) |
| mtf-fold | | STOP (dead-ends.tsv:59) |
| branchless thin/thick (untested) | about break-even (about -4.9 mispredict ms vs +3.9 uop ms) | |
| out MaybeUninit | at most 0.35 ms | |

Every item here is below the 8.05 ms bar on its own. Budget used: the Pass 1 stage, 33.41 ms x1 pf (stale);
Strips->Bands is 39.79.

## Verdict
**STOP, an exact null.** Scope: Pass 1 under any consumer that keeps the LIMIT-16 retained set, Open's Q-based
wiring and chase/spell; this covers P8.
- Pass 1 already emits exactly P8's input contract, verified bit-exact on 23 blocks. It performs no arena-specific
  work, so the attributable saving is **0 ms**.
- The only P8-specific change is to add one-sweep F-piece emission (+0.73 ms at most) and a directory (0.6-4.2
  ms), in place of the 5.88 ms table charge. That is a 2.4-4.9 ms improvement on P8's own line, not on Pass 1,
  and P9 has already rejected the P8 body on its walk alone.
- The second-sweep question:
  - One sweep suffices for the F-piece table.
  - A strips-only sweep is needed only for a contiguous F-ordered layout.
  - Move pointers need a merge of 2.57M steps x1 or a directory over 3.28M cells. Neither can be resolved online
    (counterexample above).

**Single most informative next step:** re-measure the pf Pass 1 stage on the shipped retained-ranks kernel with
the existing i9 stage counters (cost_probe Pass1). The stale 33.41 ms and the bottom-up 21.86 ms disagree by
11.5 ms (1.4 bars). Every Pass-1-side idea is sized against that number. At about 22 ms, a Pass-1-only idea must remove at least
8.05 ms, which is 37% of the stage, or for example 65% of all thin-run work, to clear the bar.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R3/pass1-without-arena
python3 p1count.py 200 24 106 164 339 421 319 379 > out_8a.jsonl
python3 p1count.py 79 20 35 56 346 244 405 278 > out_8b.jsonl
python3 p1count.py 54 63 101 216 231 303 415 > out_ptick7.jsonl
python3 dirscan.py 200 24 106 164 339 421 319 379 > dirscan_8a.jsonl
python3 dirscan.py 79 20 35 56 346 244 405 278 > dirscan_8b.jsonl
python3 agg.py out_8a.jsonl out_8b.jsonl > agg_16.txt
python3 cex.py > cex.txt
python3 price.py > price.txt
```
