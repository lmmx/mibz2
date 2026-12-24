# R2 streaming-induction: induction fused into the Pass-1 stream

**Verdict: STOP at the cost bound.** It contains an IMPOSSIBILITY for Open's own order: right-end elimination
cannot run online. An exact online induction does exist (256 lazy left fronts, one per F-bucket), but it costs more
than it removes. Fusion can remove at most the arena pass, which is 8.88 ms (ceiling 8.30 ms after the store floor)
against an 8.05 ms bar. Every online member nets negative.

## Question

Can the first-return map of LF onto R (Open's bands) be induced online while the run stream arrives in row order?
The goal is that strips are never stored and the arena pass (8.82 ms) disappears, with elimination (29.35) and
sealing (9.67) absorbed or overlapped. If not, which dependency forces a second pass: images of later runs, the
cyclic wrap, or the primary mark?

Changed premise relative to R1 and BRIEF section 4. This is not a new induction order for the stored arena
(rauzy-census) and not iterated Open (DE:104). The question is about data dependency on the forward run stream.
Which coordinates of the arena are determined after a prefix of the stream, and can a step order consume only
those?

## Mechanism (exact)

**Arena (Open-complement, width m+n).** Coordinates [0,m) form the kept region. The top list holds the I-gaps in
F order and the bottom list holds the D-gaps in row order. Coordinates [m, m+n) form the active region. Its top list
holds the D-items (strips and D-gaps) in row order. Its bottom list holds the image items (I-gaps and strip images)
in F order. Coordinate m+rho is row rho on the top and F-position rho on the bottom (dsl.py:153-211 =
RankGaps.arena).

**Arrival law (the decisive fact).** Item rho on the top is known once the stream has passed row rho. Item rho on
the bottom, in F-bucket b, is the image of L-row psi(rho), so it is known once the stream has passed psi(rho).
Within one F-bucket segment [C[b], C[b+1]), both lists arrive in increasing coordinate order. The top holds rows
in order. The bottom holds images of byte-b rows, and LF preserves order within a byte. Across segments, the bottom
of every segment receives items throughout the whole stream. Hence:

- **D1, forward right end (Open's order). IMPOSSIBLE online.** The first step needs the last D-item, which
  contains row n-1 and whose width is final only at the end of the stream. Measured: 0.0000 of steps are
  executable before the stream ends, on 8 of 8 blocks.
- **D2, reverse feeding ("stack of pending pieces").** The run stream is forward-only: MTF/RLE2 and Huffman state
  depend on all earlier symbols. Reverse order therefore means storing the runs, which is a second pass. Even with
  the runs stored, the bottom list is byte-major. Its right end consists of the last F-positions of the top byte,
  and those come from anywhere in the block. Only 0.0123 of steps can run before rows within the first 0.1% of the
  block are needed. On every block, 99% of the stream is needed after at most 0-222 steps.
- **D3, a single left front** must take every L-occurrence of the smallest byte before it can leave that byte's
  bucket. It stalls until that byte's last occurrence.
- **D4, inducing each bucket once its image interval is complete.** Bucket b is complete at
  max(C[b+1]-1, the last L-row of byte b). The share of coordinates in complete buckets is 0.0052, 0.1273 and
  0.8164 at 50%, 90% and 99% of the stream. The `"` bucket holds 15% of the rows and completes at row n-1.
- **Bucket fronts, which do run online.** The arena is cut per byte: I-gaps at byte boundaries and D-items at C[b],
  using C from the MTF counts that the run front already produces (src/runs.rs:152-162). This gives 256 segments,
  each with its own LEFT front. At front F, let x be the node whose top starts at F and y the node whose bottom
  starts at F:
  - aw < bw: x moves before y in the top list and width(y) -= aw.
  - bw < aw: y moves before x in the bottom list and width(x) -= bw.
  - equal: x takes y's top slot and y leaves.
  - In every case word(x) = word[x] + word[y], which is the mirror of WordIET.step (Elimination.lean:162).
  - selfClose applies when x == y.

  Each arriving piece grows the D-gap of its segment and the I-gap of its byte, or closes both and appends a strip
  node. A front executes a step when its comparison is decided. A growing x executes only if aw > bw; a growing y
  executes only if bw > aw; if both are growing, the front waits. The `online_closed` schedule executes only on
  closed nodes. A node's top can move to another segment ("cross move"), so the cyclic wrap appears only as these
  moves and as a global close when the stream ends. After the last piece, all gaps close and every front drains.
  Readout: the kept top list per byte gives (I-start, D-start, width, word).
- Primary mark: origPtr is read before the stream, so p is split out of its thick run on arrival. No dependency.

## Exactness

**Law (order invariance).** Steps never merge side-by-side nodes. A bw or tw step splits one node at a point whose
image or preimage is an existing boundary. An eq step composes along the itinerary. The final partition of the
kept region is therefore the set of itinerary classes with respect to the initial nodes: points with the same
sequence of initial nodes up to their first return. That partition does not depend on the order or interleaving of
steps (left or right end, any segment). Words are the concatenation along the itinerary. The per-byte cuts make the
final nodes equal Open's bands, that is, Open's nodes cut at I-bucket boundaries.

**Evidence.** The law is checked exactly; no Lean proof was attempted.
- 8 captured blocks (fit 47, 194, 5, 41; held-out 359, 305, 399, 387) × 5 schedules: final (I-start, D-start,
  width, word) lists equal Open's sealed bands, 40 of 40. Open's replay equals block-costs.tsv (steps, bands, puts)
  on 8 of 8.
- 3,600 random columns: LIMIT in 1..16, 1-4 symbols, random p, and 2,273 multi-cycle columns that exercise
  selfClose. Open's bands equal a brute-force first return of LF to R, and all 5 front schedules equal Open's
  bands. 0 mismatches.

**Contracts.**
- Periodic blocks: R1 contract first. Reduce by g = gcd of maximal run widths, run the mechanism, emit W^g. Closed
  cycles are handled by selfClose, as the synthetic test shows. All 233 blocks are primitive.
- RLE1 and CRC are unchanged: this is a construction-stage change, and settle and CRC run over the whole output as
  before.
- Primary handling and malformed input (bad origPtr) are handled upstream as before.
- Per-byte segment bases come from counts of the same decoded stream, so they are consistent by construction.

## Counts

All on the 8 blocks above. Raw outputs are in `rounds/R2/streaming-induction/`.

| schedule | steps vs Open (89,130) | bw / tw / eq | puts vs 53,607 | put_bytes vs 1,019,746 | steps before stream end | peak pending / init nodes |
|---|---:|---|---:|---:|---:|---:|
| Open right end (reference) | 1.0000 | 22,305 / 36,555 / 30,270 | 1.0000 | 1.0000 | 0.0000 | 1.000 |
| online (lazy) | 1.1158 | 31,579 / 37,053 / 30,817 | 1.2349 | 1.3230 | 0.9938 | 0.310 |
| online_closed | 1.1162 | 31,615 / 37,055 / 30,817 | 1.2349 | 1.3230 | 0.9905 | 0.311 |
| online_fifo | 1.2512 | 22,976 / 57,730 / 30,817 | 1.4187 | 1.4998 | 0.9944 | 0.310 |
| offline, 256 fronts | 1.0517 | 30,265 / 32,655 / 30,817 | 1.1249 | 1.1404 | 0 | 1.000 |
| single left front | 1.0747 | 27,072 / 38,346 / 30,373 | 1.1704 | 1.1266 | 0 | 1.000 |

- The online schedule ratio is above 1 on every block: 1.040 to 1.171 (perblock8.txt).
- The per-byte cuts add +1.65% initial nodes (59,402 vs 58,437), so eq = init - final rises by 547.
- Online execution by stream position: 0.052, 0.369, 0.574, 0.720 and 0.942 of steps at 25%, 50%, 75%, 90% and 99%.
- Cross-segment moves: 0.574 per step.
- Wake checks: 1.18M on 8 blocks, of which 22.7K are useful (closed schedule).
- Right-end dependencies (deps8-agg.txt):
  - Forward stream: 0.0000 executable at every prefix below 100%.
  - Reverse feeding: 0.0001, 0.0003, 0.0024, 0.0097 and 0.0123 at 1%, 5-50%, 75%, 90% and 95-99.9%.
  - The first step's y is the trailing I-gap or strip of the top byte. Its sources lie in [~891K, n), and on
    block 41 in [0, n).

## Charged budget (x1, par_fused unless stated; price.py → price.txt)

Replaced span: pass1 33.41 + arena 8.82 + eliminate 29.35 + seal 9.67 = 81.26 ms. These are the prices.md s3
stage prices; the hole is Runs->ThinQ+Bands, with budget 73.20 pf / 77.20 direct (holes-output.txt). Bar 8.05.

| item | count x1 | price (row) | ms |
|---|---:|---|---:|
| removable by fusion: arena stage | 755,021 strips | 11.69 ns/strip (prices.md s3) | 8.823 |
| removable: strips_raw write, 12 B/strip | 9.06 MB | seq_read_l1l2_byte 0.006 (i9p:4874) | 0.054 |
| fused node creation, STORE FLOOR (CONDITIONAL hard bound: 7.48 stores/strip at 2/cyc, 4.881 GHz) | 755,021 | 3.74 cyc | ≥ 0.578 |
| **fusion ceiling** (arena in Pass 1, right-end elimination after the stream) | | | **≤ 8.299** |
| fused node creation, plausible (CONDITIONAL: arena floor 38 cyc minus 5 cyc of record read and loop, i9-floors.json elim_construct) | 755,021 | 33 cyc = 6.76 ns | 5.105 → saving 3.77 |
| online: extra steps +310,137 | | 5.327 floor / 11.00 measured (i9-floors elimination; prices.md s3) | 1.652 / 3.412 |
| online: extra puts and bytes beyond the step mix | +0.196M puts, +6.81M B | put_inline_le16 5.55, put_byte 0.095 (i9p:5033-5047) | 0 floor / 1.732 |
| online: extra nodes +1.65% | +29.7K | 4.89 ns/node (arena pf) / 3.26 (floor) | 0.146 / 0.097 |
| online: wake checks, 2 per thin run (CONDITIONAL ≥ 1 cyc each) | 14,386,594 thin runs | 0.205 ns | 5.895 |
| online: fired triggers (unpredictable) | 0.68M | branch_miss 3.65 (i9p:5146) | 2.477 |
| **online net** (ceiling − extras) | | | **−1.82 floor / −5.36 measured** |

- Break-even for the best member: fused node creation must cost ≤ 1.093 ns/strip (5.3 cyc). The store floor
  alone is 3.74 cyc. The standalone arena runs at 60.4 cyc, with a plausible floor of 38 and a hard floor of 30.
  This is the hole pricer's "Strips->Arena 0.8 cannot pay" in fused form; the Runs->ThinQ+Arena margin is
  34.18 - 33.41 = 0.77 ms.
- Executing steps during the stream saves nothing per step. The arena per block is about 7.7K nodes × 16 B, so it
  is L2-resident either way. The +11.6% steps, the checks and the triggers are pure overhead.
- Sealing cannot be fused away. I-starts are prefix sums over the final kept order, which is known only at the end,
  so the walk remains at its 20 cyc/band register-chain floor.
- 10 GB/s needs 69.74 ms. The family's ceiling is ≤ 8.30 ms, about one bar, and only at an unreachable floor.

## Verdict

**STOP (cost bound)**, with an IMPOSSIBILITY of online execution for Open's right-end order (D1). The exact online
order (bucket fronts) has no full-second-pass dependency: 99.4% of its steps run before the stream ends. It loses
for three reasons:

- It needs +11.6% steps, +23.5% puts and +32.3% put bytes.
- It needs ≥ 2 checks per thin run.
- What it removes, the arena pass, is only 0.77 ms above the bar before node creation is charged.

Spin-off for P8 (CONDITIONAL). The arrival law says that any per-byte F-ordered table can be written by Pass 1
directly into per-byte regions. Within a byte, arrival order is F order. The bases can come from the MTF counts
C, with capacity floor(count_c/17)+1 fragments per byte, so no separate pass or sort is needed. P8's F-piece table
qualifies: strip images LF(fragment) plus maximal LF(R) blocks. P8 charges it 5.9 ms at the 7.79 ns construction
floor. Replacing the sequential strips_raw write with a per-byte cursor store costs about one L1 load and one store
per strip, roughly rand_hop_mlp_open_l1 0.67 ns (i9p, a proxy, CONDITIONAL), or about 0.5 ms.

**Single most informative next step.** In the native lane, measure the per-strip increment of writing P8's
F-piece entries (strip image plus the preceding LF(R) block) from Pass 1's thick-strip handler into per-byte
regions based on C, against the shipped row-ordered strips_raw write. That one number does two things. It reprices
P8's 5.9 ms table charge (≤ 1 ns/strip would add about +5 ms to P8's saving). It also closes this family's last
member, which needs ≤ 1.09 ns/strip.

## Replay (exact commands)

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R2/streaming-induction
python3 deps.py 47,194,5,41,359,305,399,387 > deps8.jsonl            # ~9 s, right-end provenance
python3 fronts.py 47,194,5,41,359,305,399,387 > fronts8.jsonl        # ~23 s, Open + 5 front schedules
python3 agg.py fronts8.jsonl > fronts8-agg.txt                      # also writes fronts8-agg.json
python3 completion.py 47,194,5,41,359,305,399,387 > completion8.txt  # per-bucket completion
python3 synth.py 3000 2; python3 synth.py 600 1                      # 3,600 random columns, expect bad=0
python3 price.py > price.txt                                        # budget; reads fronts8-agg.json
```

Raw outputs: deps8.jsonl and deps8-agg.txt, fronts8.jsonl, fronts8-agg.{txt,json}, perblock8.txt, completion8.txt,
synth.txt, price.{txt,json}.
