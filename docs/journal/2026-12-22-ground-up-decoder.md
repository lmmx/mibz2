# Ground-up decoder: three new designs, three bounds, one ledger that reproduces the decode

Research only. No `src/` change, no i9 queue work, no release contact. Everything here ran on the 4-core VM: a plain-Python bzip2 block reader, exact censuses on 18 real blocks (CRC-verified against the block headers), and arithmetic on measured i9 prices. No timing was taken, because no design survived long enough to deserve one. Code and outputs: [`research/explorations/ground-up-decoder/`](../../research/explorations/ground-up-decoder/). Predictions were committed before the numbers they judge (`PREDICTIONS.md`, commit 9b9a090d); their scorecard is below, failures included.

## One worked example first

A block whose text is two identical records, `abracadabra$abracadabra$` (n = 24). Its last column is

```
row  0123456789...
L    aarrdd$$rrccaaaaaaaabbbb      origPtr 6      8 maximal runs
```

**Today's decoder** makes a retained prefix of the thin runs, eliminates the wide ones, wires the first-return map and chases it.

**Design A (destination-first).** The counters that MTF decoding already keeps give every run its LF image for free: `(start, width, byte) → dest = C[byte] + seen[byte]`. The eight runs become eight rigid translations, `(0,2,a)→2, (2,2,r)→20, (4,2,d)→18, (6,2,$)→0, (8,2,r)→22, (10,2,c)→16, (12,8,a)→4, (20,4,b)→12`. No sort, no elimination, no wiring. The price shows when you tour it: one hop per **byte**, 24 hops for 8 runs, because every row of a wide run is a separate visit. Each output interval holds one input run start, except `(12,8,a)→[4,12)`, which holds four: that is the fan-in the move structure must balance.

**Design B (anchor-first lanes).** The F bucket of `$` is rows 0 and 1. Nothing is chased to find them: the staircase gives them from the counts. Their successors `ψ[0]`, `ψ[1]` start two lanes, and each lane is walked to the next anchor: lane 0 reads `abracadabra$` and **ends at anchor row 0**, lane 1 reads `abracadabra$` and ends at anchor row 1. Content first, order last: the order of the lanes is the cycle structure of the anchor map `i → end(i)`, learned after every lane has been walked. Here the map is two fixed points, not one 2-cycle, because the text is periodic (period 12 = n/2) and ψ has two cycles of length 12. The origin's cycle is one lane, and the bzip2 tour of n = 24 steps repeats it. This is the case that breaks the naive version of B: lane 2 is never reachable from `origPtr`, and a decoder that stitches K lanes into one text would emit it as a different record.

**Design C (inverse, RLE1 and CRC as one computation).** The tour emits RLE1-coded bytes; a run `a a a a 3` is expanded and checksummed in the same step. `[97,97,97,97,3,98,98]` gives `aaaaaaabb` and the right CRC (`reference_tiny.py`).

## The most surprising result

**Design B works, and the lanes are better than the production lanes, and it still cannot pay.** The F staircase hands the chase between 286 and 3,086 independent, exactly delimited lanes with no sampling, marking or tail stitch, on every one of the 16 blocks censused (8 benchmark, 8 from the distinct prefix of the dump). With a well-chosen byte the longest lane is 0.1 to 2.7% of the block; with the byte chosen only by count it is 5 to 24% (median over usable bytes 3 to 17%), and the newline bucket is usable in 1 of the 9 blocks censused for balance. The anchor map is one cycle on every single-cycle block, as it must be. And the whole prize is bounded by the chase's own headroom: the chase costs 35.3 ms per ×1 pass, and even if every hop were an L1 hit it would save 17.5 ms, **7.3%** of the decoder's CPU, with the production anchors already priced at under 0.04 ms (the chase page's STOP on anchor placement, V1–V5). The learn-order change is real; the thing it learns earlier was never the bottleneck.

Two smaller results sit behind it. The ledger below rebuilds the decoder's whole CPU from eight priced primitives to within 9.5%. And long-word visits, 6.4% of visits and 81% of bytes, cost **24.1 ms, 10.0% of the CPU**: 14.1 ns per visit for a 99.8-byte copy whose chunk price is 1.7 ns.

## What was read, and what it rules out in advance

This round is the second on this owner direction. [#3872](https://github.com/lmmx/mibz2/pull/3872) already tried places-first (P: lost 12/12 paired rounds, median 1.0755×), phrases-first (Q: needs n hops, ≥116 ms) and settled pieces (S: ceiling ≈ 8.3 ms); its round 2 killed the collective band constructor. The kitchen sink, mathematical sourcing, whole-span and decoder-algebra entries, and [#3869](https://github.com/lmmx/mibz2/pull/3869) (drop composition: exact 233/233 and Lean-proved, 1.58–2.56× slower in paired price) fix what has been paid for. Two earlier results bear directly on this round: the move structure over derived column runs (FAIL, `permutation-product-discovery--derived-column-move-structure`) and iterated first-return cutting (FQ2: depth 5–6 reaches one cycle, the second level blows up 11.9–31.8× in pieces). No Huffman → MTF work here (#3871 stopped it at ≤ 1.7%). None of the designs below is P, Q or S, and none repeats a stopped row; B sits next to the chase page's STOP on anchor placement (V1–V5) and C next to the spill and fused-settle rows, and each says how.

## The ledger (new: the whole decode from its primitives)

Counts per ×1 pass of the 233 Open blocks (`i9-prices.json counts_x1`) times the measured 10-thread unit prices (`atlas_primitives ns_10t`), CPU ms:

| stage | ms | share | units × price |
|---|---:|---:|---|
| Huffman | 36.2 | 15.0% | 24.97 M symbols × 1.449 ns |
| MTF + RLE2 | 30.7 | 12.7% | 16.32 M runs × 1.88 ns |
| Pass 1 | 22.5 | 9.3% | 15.57 M thin runs × 0.86 + 755 k strips × 12.1 |
| Induction | 47.2 | 19.5% | 2.67 M steps, 1.65 M puts, 755 k strip inits, 828 k band seals |
| Wiring | 12.8 | 5.3% | 26.57 M rows × 0.214 + 828 k bands × 8.65 |
| Chase | 35.3 | 14.6% | 26.57 M hops × 1.33 (8-lane, L2) |
| Spelling | 37.0 | 15.3% | 24.9 M short × 0.52 + **1.71 M LONG × 14.11** |
| Settle | 19.9 | 8.2% | 209.7 M B × 0.095 |
| **Total** | **241.7** | | measured stage counters ≈ 267 (−9.5%); wall estimate 98.6 ms against 94.5 measured (A1 retained ranks) |

The ledger is a model, not a measurement: it takes the 14.1 ns LONG price from a three-term fit and the induction components from a mix of kernel-bench and VM-derived rows. It reproduces the total to 9.5% and the shape of the stage table, which is what makes the bounds below usable.

What 10 GB/s needs: 83.88 ms wall is a CPU budget of about 205.6 ms per ×1 pass, **14.9% below the ledger**; against the best warm number (94.49 ms) that is −11.2%; against the fresh public `decode_parallel` (143.6 ms) it is **−41.6%**. No stage is more than 19.5% of the ledger, so a double-digit gain needs one design to delete about half of a large stage, or two to stack.

## Three designs, each against the same checklist

### A. Destination-first run-space tour (no constructor)

*Learns in a different order:* destinations before sources. The counters give every run's LF image during MTF decoding; the move-structure pointer array comes from per-bucket two-pointer merges (the output starts of a byte's runs are increasing); the tour walks backward through run space and writes the text right to left.
*Passes that disappear:* thick-strip handling in Pass 1, induction, wiring (strip pass 9.1 + induction 47.2 + wiring 12.8 = 69.2 ms, deleting even the part of wiring that serves thin rows).
*Awkward case:* periodic blocks need nothing special (n hops from `origPtr`); the fan-in-4 interval in the worked example is the pathology the balancing exists for.
*Census (the one real cost):* the move structure balances interval fan-in. On 8 benchmark and 8 distinct blocks 5.7–6.8% of LF output intervals contain two or more input run starts, but only 0.2–0.7% contain four or more, with a heavy tail (maximum fan-in 887–6,376).
*Kill:* the tour has n steps, not m. The 183.1 M thick-row visits that induction composes away now become hops. At the measured 8-lane L1-hit price (0.67 ns) they cost 122.7 ms against the 69.2 ms deleted: **1.77×**; at the L2 price that the 65 k-run structure (about 0.8 MB per block) actually lives at, 243.6 ms, **3.52×**. For A to break even each extra hop must cost under 0.38 ns, below the 0.51 ns/row port-6 floor quoted for the chase in #3759.
*Non-Open blocks:* unchanged (198 blocks, 8,895 B, 0.004%). *Fresh output:* untouched, the 49 ms between fresh and warm stays.

### B. Anchor-first lanes (learn lane boundaries from the staircase, lane order last)

*Learns in a different order:* where the lanes start and stop, from counts alone; what is in them, by walking in parallel with no shared state; in what order they sit, from a K-element permutation, last.
*Passes that disappear:* anchor selection, anchor flagging in the links array, the tail stitch that follows a lane to its successor's anchor. All of these are tiny: 17,561 singleton seeds save under 0.04 ms at a cold L3 price (the chase page's anchor-placement STOP).
*Awkward cases:* periodic and multi-cycle blocks (worked example: the anchor map has fixed points; the rule is to keep only the lane in the origin's cycle and repeat it n / |cycle| times); an F bucket outside 64–4,096 rows (newline in 8 of the 9 blocks checked, which hold 3–121 records of 7–300 KB each: choose another byte, or fall back to the present anchors); lane imbalance (5–24% of the block in the longest lane when the byte is chosen by count; oracle choice needs a walk per candidate byte, which is not free).
*Kill:* the best case is the chase's whole headroom to an all-L1 hop price, 26.57 M × (1.33 − 0.67) = 17.5 ms, **7.3% of the ledger**, below the 10% bar even if lanes cost nothing and every hop hit L1 (the links array is 456 KB per block: it cannot). Moreover lanes were never the limit: 12 and 16 scalar and gather lanes die on spill (`wide-lane-chase`), so the lane count is register-bound at 8, not anchor-bound.
*What would have to be true:* a chase kernel at an L1 hop price on 456 KB of links. Nothing in the repository's measurements suggests it.

### C. Inverse, RLE1 and CRC as one computation

*Learns in a different order:* the checksum and the run expansion are computed from the tour's coded bytes in the step that produces them, with runs folded by a closed form instead of per byte.
*Passes that disappear:* the RLE1 pass over output bytes (the fused L1-tiled settle already removed the memory round trip).
*Awkward case:* a run that spans a tile or lane boundary; with K lanes the run state must travel with the lane order, which B learns last.
*Kill:* settle is 19.9 ms; the CRC-only floor (0.0608 ns/B at 10 threads) is 12.7 ms; the prize is 7.2 ms, **3.0%**. RLE1 has 12,026 runs in 209.7 MB, so a closed-form fold removes work from the 0.1% of bytes that are in runs while the remaining 99.9% are still scanned. S (#3872) bounded the per-piece combine variant at ≈ 8.3 ms.

### What stacking would buy

B and C at their ideal ceilings add to 24.7 ms, 10.2% of the ledger, and neither ceiling is attainable (B needs L1 hops on a 456 KB array, C needs a free RLE1). A is a loss. The three do not compose into the 14.9% warm gap, let alone the 41.6% fresh gap, and none of them touches the fresh-output difference that dominates the public number.

## Distinct blocks

The ledger's counts are the benchmark's (m/n = 0.127). On the distinct prefix of the dump the retained fraction is 0.21–0.24 (census: 0.2267 and 0.237 against 0.1323 for the ten benchmark blocks), so rows per piece stay at 1.75–1.79 and the thin-run cost terms grow while the strip terms shrink. To first order the bounds move as follows: A's extra hops fall from 87% to about 77% of n while its deleted constructor shrinks with the strip count (not measured on distinct blocks, so the ratio is unknown to first order, probably within ±15% of 1.77–3.52×); B's headroom scales with m, up by about 1.8×, but stays under 10% of a ledger that grows by the same factor; C is a function of n. A distinct-sample check therefore does not rescue any of them. The one design family it favours is a cheaper thin row, which is a different question (below).

## Second-level census (supports the verdicts, does not stand alone)

Iterated first-return cutting stops paying because the contracted map is already almost all singleton pieces: rows per translation piece is 1.889 on the ten benchmark blocks (production counters: 1.85), 1.794 and 1.745 on the distinct blocks, and pieces wider than 16 hold only **0.52%, 0.39% and 0.31%** of retained rows. A second Open level has nothing wide to eliminate at the shipped threshold, and the width-4 threshold that would catch 28–37% of rows pays ~84 ns per strip to save ~2.1 ns per row, a loss at any width under about 40. The repository's LIMIT sweeps (each step saved by raising LIMIT returns about seven visits) say the first level sits at its own optimum for the same reason.

## Predictions scorecard

| | prediction | result |
|---|---|---|
| P1 | ledger within ±10% of measured | **held**: 241.7 vs 267 (−9.5%) |
| P2 | A costs ≥ 2× what it deletes at L1-hit hops | **missed as stated**: 1.77× at L1, 3.52× at L2; the kill stands, the 2× was wrong |
| P3 | B bounded by chase headroom, ≤ 8%, realisable < 2% | **held**: 7.3% ceiling |
| P4 | C ≤ 4.5% | **held**: 3.0% |
| P5 | ≥ 5% of LF output intervals have fan-in ≥ 4, max > 100 | **missed on the first half**: 0.2–0.7%; max 887–6,376 held |
| P6 | usable anchors on ≥ 90% of blocks; one cycle on single-cycle blocks | **held**: 16 of 16 (K 286–410 at count ≈ 300; oracle byte K 793–3,086); added: lane imbalance up to 24% of n |
| P7 | pieces > 16 under 1% of retained rows | **held**: 0.31–0.52% |

## Correctness claim for the one design that is a new learn-order (B), not pursued

*Plain English.* If ψ is the single n-cycle of a block, choose any byte c with K ≥ 1 rows in its F bucket and let `a_1..a_K` be those rows. Starting at ψ(a_i) and following ψ until the first row of the F bucket of c, every row of the block is visited by exactly one lane; the lane's bytes are the F bytes of the rows it visits; and concatenating the lanes in the cyclic order of the anchor map `i → end(i)`, starting from the lane that contains `origPtr`, gives the text. If ψ has several cycles, the lanes of the origin's cycle give the text up to repetition.

*Proposed Lean statement (not proved; the design is killed on cost, so the proof is not worth paying for).*

```lean
theorem anchorLanes_tour (L : Fin n → Byte) (c : Byte) (h : (Ψ L).IsCycle)
    (hc : 0 < (bucket L c).card) :
    tourWords L (origin L) n =
      ((anchorOrder L c (origin L)).map (laneWords L c)).flatten
```

`executable reference`: `reference_tiny.py` (`design_B`) checks the lane contents and the anchor map on the three tiny blocks; the census checks the one-cycle property on 16 real blocks.

## What would have to be true for any new algorithm to win

1. **Cost per deleted unit must beat the unit it deletes by the ledger's own ratio.** A thick strip costs about 84 ns per strip in the ledger (pass 1 12.1, induction 47.2 ms / 755 k = 62.5, band wiring 9.5) and removes about 240 rows; a thin row costs 2.1 ns downstream (chase 1.33, spelling 0.52, wiring 0.21). Per-strip fixed work (the 12.1 + 11.5 strip init + 9.3 seal ≈ 33 ns) is the only constructor term that does not scale with elimination steps; the repository's V6 kernel already moves the step cost by 0.78×.
2. **Long-word visits are the largest single unit in the ledger.** 14.1 ns per visit against a 1.7 ns copy. Before any design touches the permutation, the question is what the other 12 ns is: a mispredicted LONG/short branch (3.65 ns each), the descriptor and tape reads (L2 at 1.33 ns, L3 at 4.05 ns), and 100-byte stores splitting 64-byte lines. This is unknown here; the OLS fit cannot split it. The recorded spelling rows (GLIBC memcpy against SSE2 16-byte copies, slot variants, cold outlining) have tried copy kernels, not the decision structure.
3. **Fresh output is outside every algorithm above.** 143.6 vs 94.5 ms is a 49 ms gap that no choice of tour order closes; it is the open `needs_louis` API question.

## Guiding questions to pull next

- What exactly are the 12.4 ns of a LONG visit beyond the copy: how many mispredicts per visit (perf `br_misp_retired` per LONG), how many tape lines missed, how many 64-byte store splits? A per-visit perf split on one i9 block would price a decision-structure redesign (branch-free LONG/short selection, length-bucketed copy) at a number rather than a guess.
- The ledger says Pass 1's strip call (12.1 ns) + induction's strip init (11.5) + band seal (9.3) = 33 ns per strip exist before any elimination step runs. Is there a representation of a strip that never builds an arena node: strips as edges of a band graph resolved in the wiring pass?
- The distinct data are 1.8× richer in thin rows; per-thin-row cost across pass 1, wiring, chase and spelling is about 2.6 ns (0.86 per run / 1.7 rows + 0.214 + 1.33 + 0.52). Which of those four touches the same cache line twice?
- Lane count is register-bound at 8; is it also bound by the *shape* of the scalar loop, or would an 8-lane loop with software prefetch to L1 (the links array is 456 KB, L2-resident) reach the 0.67 ns L1 price? That is the only experiment that tests B's ceiling and costs one kernel.
- The anchor map is a free source of exactly delimited lanes. Is there any consumer that needs *balanced independent segments with known boundaries* (a second worker per block, a verifier, a CRC combiner) rather than faster chasing?
- What is the real fresh-vs-warm split by stage for the public call, per thread, not total? The direct bar puts 30% of cycles in spelling and 14% in wiring because first touch lands there; is a different *first writer* (the same worker, one 2 MB huge page at a time) a systems or an algorithm question?

## Honest scope

- Python censuses on 16–18 blocks, not 233 (second-level and CRC checks 18, fan-in and anchors 16, anchor balance 9); the benchmark sample is every 23rd–46th Open block and the distinct sample four blocks from each of two chunks. Fan-in and anchor numbers should be read as medians with roughly ±1 pp on the fractions.
- The ledger reproduces the decoder's total to 9.5%, not exactly; its attribution inside induction mixes measured and fitted rows.
- No timing was taken and none was needed: each kill is a bound against measured prices, and the cheapest experiment that could have changed a verdict (an L1-priced 456 KB chase for B) needs the i9 and is listed above as a question, not run.
- Run: `python3 reference_tiny.py`, `python3 ledger.py`, `census2.py`, `census3.py`, `census4.py`, `verify_sample.py` from `research/explorations/ground-up-decoder/`; the corpus is rebuilt as in the earlier rounds (`examples/windows`) and the distinct chunks come from `origin/bench-data:prefix/wikidata-20261214/`.
