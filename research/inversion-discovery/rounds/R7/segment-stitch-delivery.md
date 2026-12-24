# R7 segment-stitch-delivery: text-order delivery of F2 copy-parse records

State: FINAL (2026-12-24), round R7, inventor, build-free. Verdict: **CONDITIONAL** (exact delivery mechanism, priced)
with a scoped **IMPOSSIBILITY**: no segment-local order is cheaper than one resume rank per record. There is also a
scoped **STOP** for segment-independent parsing. Scripts, raw outputs and the Lean file are in
`rounds/R7/segment-stitch-delivery/`.

## Question

This takes up R1 RANKING-2 untested premise 7 and seed S4. An F2 consumer (an LZ-style copy loop, R1 oracle-price-list
K = 34.09 / 47.15 ms) needs its records (phrase boundaries, literals, copy sources) in text order. A constructor that
discovers records in row or F order must reorder about z = 5,824,154 records. The OPL check charges that reorder to the
acquisition allowance: scatter z x 4.45 = 25.9 ms, or radix 2 x z x 2.9 = 33.8 ms.

Changed premise: records carry only a segment-local order. Segments come from anchors that are cheap to find from runs,
and they are stitched by a prefix sum of segment lengths (the kempa-lz check's mark-offset lanes).

Asked:
1. What does a segment-local order require? Is a successor cheaper than a rank?
2. Does it remove the reorder from A while staying within 8.73 ns per run?
3. Does delivery fit in A_10 = 72.0 ms (4.76 ns/run), together with the cheapest known acquisition and the consumer?

## Mechanism or bound (exact)

Conventions (R1): F = sorted(L); x_0 = p (the primary row); x_{t+1} = psi[x_t]; T[t] = F[x_t]. Phrase i covers
[t_i, t_{i+1}), with l_i = t_{i+1} - t_i, start row x_i = isa[t_i] and end row e_i = isa[t_{i+1} - 1].

**M1. Lemma S (successor = resume row).** x_{i+1} = psi^{l_i}(x_i) = psi(e_i) = isa[t_{i+1}], and the last
record's successor is p.
- So "record i knows its successor" means exactly that record i carries the resume row of its phrase (the BWT row of
  the next phrase start), up to a row -> record-key map.
- Lean `jump_succ` states this, and `ssd_counts.py` checks it on every record of 8 blocks (226,650 records; true on
  all).

**M2. Information invariance.** Take K anchors. The stitch needs, for each segment, its follower (the next anchor), and
for each record inside a segment, its in-segment successor. Together these are (z_b - K) + K = z_b links: exactly the
full successor permutation sigma of the records.
- Segmentation changes the schedule (it gives memory-level parallelism) and never the information.
- A segment-local ordinal plus a segment id is the same log2 z_b bits per record: 7.84 + 6.58 = 14.42 at the median
  block. It is a time coordinate. Getting it from sigma is list ranking, which costs at least one dependent or batched
  gather per element (P6). Getting it from times is a sort.

**M3. Scoped IMPOSSIBILITY: a successor is not cheaper than a rank; it is one.** Producing sigma means producing the
resume rows of all phrase starts after time 0. That is z - 233 rows.
- By C1 (Lean `acquisitions_ge_resumes`, R1 visit-lower-bound) these are distinct rows at distinct resume times.
- They are non-local (P5).
  - Only 4.79% of successor rows lie within 4096 rows of the record's own start row.
  - Only 0.97% lie within 64 record indices in row order.
  - Row order carries no text-order information: 0.487 z ascending runs, against 0.5 z for a random permutation.
- A non-walk constructor therefore pays at least one resume-rank acquisition per record to obtain any segment-local
  order. The reorder is converted into acquisition, not removed. Only a walk-shaped constructor gets successors free,
  because it arrives at them.
- This is P11.2's ISA-sampling obstacle in linked form. Delivery and ISA sampling are one obstacle, not two side
  obstacles.

**M4. Delivery mechanisms (exact; Open's `lanes.rs` / `out_tail_tour` machinery at record granularity).**

*D0, walk-shaped constructor* (tour lanes such as S_B's tour of R(L), or kempa mark-offset lanes):
- Each lane emits its records in text order, with segment-relative times, into its own slab.
- At its end anchor it writes follower[a], len_bytes[a] and len_recs[a].
- The stitch follows follower[] K steps from the root, which is the segment starting at p. A prefix sum gives base[a].
- The consumer K reads the slabs in chain order.
- Segment-relative copy sources are re-based as base[seg] + offset, using an L1 table of K entries.

*D-stitch, non-walk constructor emitting successor indices:*
1. Record table rec[0..z_b), 12 B each: a succ index (4 B, one bit for the anchor flag) and a payload (8 B: length,
   plus literal row or copy source (record j, offset o)).
2. Choose K index-arithmetic anchors k_a = (r0 + a z_b / K) mod z_b, where r0 is the record that starts at row p, and
   flag them (K stores).
3. Run 8 lanes, or 12 at small row widths as in Open. Each lane chases succ from its anchor, emits records, and writes
   (segment, reltime) into the visited record. That line is already loaded. The lane stops at the next flagged record
   and records its follower. Total steps are bounded by z_b.
4. Stitch as in D0. Accept only if the following all hold, otherwise route to the walk (Open's out_tail_tour rule):
   - the followers form one K-cycle from the root;
   - the lanes took exactly z_b records;
   - the segment byte lengths sum to n.
5. The consumer resolves each copy's source time as base[seg_j] + reltime_j + o. That is one gather of record j (L2 or
   L3) plus one L1 load. The distance is t - source.

*D-rows*: as D-stitch, but successors arrive as rows. Add a row -> index rank over a bitvector of record start rows.

*D-time*: absolute times, delivered by radix (2 passes) or by scatter into n slots (the OPL check's methods).

**M5. Segments must share one global source space (scoped STOP for segment-independent parsing).** If each segment is
parsed with sources inside itself, the exact segment-local LZ77 count is z_seg/z = 1.887, 3.524 and 5.184 at K = 16, 96
and 256 (8 blocks, exact). At K = 1 it reproduces z exactly.
- That raises K_class copies alone (19.43 ms, OPL) to >= 36.7, 68.5 and 100.7 ms, which is dead at every K >= 16.
- With global sources, only 15.8% of copies at K = 96 (32.8% of copied bytes) have their source in their own segment.
- So a lane cannot execute most copies itself. Delivery is two-phase: the producer emits records, then one sequential
  consumer runs per block.
- Forced cuts at anchors cost almost nothing. z_forced - z is +81, +419 and +447 for 128, 768 and 725 anchors (Open
  D-rank K=16, K=96, bucket heads). This respects the bound z_forced <= z + |A|: cutting a valid phrase at an anchor
  leaves a valid prefix and a valid suffix, and greedy is optimal per segment.

## Exactness

**Laws (core Lean, `Stitch.lean`).** Checked with `lean Stitch.lean`: exit 0, silent. The axioms are propext,
Classical.choice and Quot.sound, with no sorry.
- `walk_add`: walk f x (a+b) = walk f x a ++ walk f (f^a x) b.
- `stitch`: (segs f x ls).flatten = walk f x (total ls). This holds for any anchors and any segment lengths.
- `anchor_base`: the anchor of segment j is f^(prefix sum of earlier lengths) x. Absolute positions are the prefix sums.
- `jump_succ`: anchor (i+1) = f^(l_i)(anchor i). This is Lemma S.
- `walk_period` / `walk_repeat`: if f^c x = x then walk f x (q c + s) = (replicate q (walk f x c)).flatten ++ walk f x s.

**Delivered sequence = reference walk.** This holds when every link is an exact psi-identity (Lemma S): `stitch` from
the root (row p) gives walk(p, n).
- The acceptance test is then a free single-cycle certificate. A cycle of psi through p with length c < n would bring
  the chain back to p's record after c bytes. That is a revisit, which the visited field detects, or an early close
  with sum of bytes < n. Neither passes.
- D0 links are exact by construction, because the lanes walk psi.

**Periodic and multi-cycle columns (R1 periodicity contract).** The root chain closes with sum of bytes = c < n.
- Either route to the generic walk (Open's out_tail_tour convention: charge as fallback), or append one overlapping
  copy (distance c, length n - c).
- The copy is exact by `walk_repeat` for every n, including c not dividing n (the reference output is u^inf truncated
  to n). This is lanes.rs's `repeat` rule.
- Anchors on other cycles are ignored.

**Crafted L with inexact links.** D-stitch and D-rows links from a non-walk constructor are only as exact as that
constructor.
- On a crafted L with several psi cycles, the stitch test certifies the links' own permutation, not psi.
- The CRC is not a certificate.
- The constructor must certify its links, or route to the walk. This overlaps R7 cycle-certificate item (e),
  "by-products of the route's own acquisition".

**Malformed input.**
- Steps per block are bounded by z_b, and a revisit is detected through the visited field.
- sum(len) must equal n and every length must be >= 1. Any violation routes to the walk, as in Open's bounded
  steps <= m and bytes <= n, else `emit`.

**Primary row, RLE1, CRC.**
- Primary row: the root is the record at row p (time 0 always starts a phrase).
- RLE1 and CRC stay in the sequential consumer K (fused settle), so stitch seams are never RLE1 seams.
- Counted for completeness: bucket-head anchors split 4-21 RLE1 patterns per block. The first row of a bucket lies in
  that byte's longest run. Index and Open D-rank anchors split 0.

## Counts

The blocks are fit 20, 56, 91, 178 and held-out 229, 278, 297, 361 (`B.split()`). All 8 are fresh relative to R5
band-record-floor and R6 a-ind-census. Block 297 is shared with R5 parse-vs-ranks' extension set; the other 7 are
fresh relative to it.

Commands:
- `python3 ssd_counts.py --zseg 1,16,96,256 20 56 91 178 229 278 297 361 > counts8.jsonl` (~2 s per block)
- `python3 ssd_agg.py counts8.jsonl > agg.out`

sa, lcp, T and isa are used only as counting oracles. The parse is census-text's `ct.lpf` + `ct.greedy` (z cross-checks
census-text on all 8 blocks).

| pooled (8 blocks) | all | fit | held-out |
|---|---:|---:|---:|
| n / r / m / z | 7,199,934 / 602,044 / 1,007,652 / 226,650 | | |
| z / r | 0.3765 | 0.3739 | 0.3793 |
| walk law, Lemma S on every record | true | true | true |
| ascending runs of record times in row order / z (random 0.5) | 0.4873 | 0.4887 | 0.4859 |
| successor row within 4096 rows of own start row | 0.0479 | 0.0477 | 0.0482 |
| successor within 64 record indices (row order) | 0.0097 | 0.0097 | 0.0098 |
| successor row is a run head / retained (Open tag) | 0.683 / 0.860 | 0.689 / 0.861 | 0.677 / 0.860 |
| segment-local LZ77 z_seg/z, K = 16 / 96 / 256 | 1.887 / 3.524 / 5.184 | 1.878 / 3.513 / 5.097 | 1.895 / 3.536 / 5.280 |
| forced-cut z_forced - z: ret16 / ret96 / bucket (anchors) | +81 (128) / +419 (768) / +447 (725) | | |

| anchor rule (per block) | lane eff. 8 / 12 lanes | max seg / mean | copies (bytes) with source in own segment | extra records |
|---|---:|---:|---:|---:|
| index arithmetic K=16 | 0.572 / 0.411 | <= 4.0 | 0.354 (0.562) | 0 |
| index arithmetic K=96 | 0.875 / 0.785 | <= 6.6 | 0.158 (0.328) | 0 |
| index arithmetic K=256 | 0.949 / 0.900 | <= 11.7 | 0.103 (0.209) | 0 |
| index arithmetic K=1024 | 0.984 / 0.973 | <= 9.8 | 0.049 (0.069) | 0 |
| Open D-ranks K=96 (retained rows) | 0.863 / 0.757 | <= 11.1 | 0.192 (0.331) | 76-83 |
| F-bucket heads + p (sigma 84-97) | 0.744 / 0.614 | <= 17.7 | 0.213 (0.413) | 52-71 |
| p only | 0.125 / 0.083 | 1 | 1 | 0 |
| (Open's own tour visits, 96 D-ranks) | 0.887 / 0.823 | | | |

Per block:

| block | split | r | z | asc/z | succ <= 4096 | z_seg 16 / 96 / 256 | eff idx96 8/12 | rle1 split by bucket anchors |
|---|---|---:|---:|---:|---:|---|---|---:|
| 20 | fit | 53,087 | 21,334 | 0.497 | 0.055 | 2.16 / 4.47 / 6.65 | 0.86 / 0.76 | 12 |
| 56 | fit | 134,923 | 48,593 | 0.489 | 0.040 | 1.55 / 2.42 / 3.37 | 0.96 / 0.88 | 19 |
| 91 | fit | 70,176 | 26,131 | 0.488 | 0.051 | 2.02 / 3.84 / 5.51 | 0.91 / 0.80 | 5 |
| 178 | fit | 58,381 | 22,317 | 0.482 | 0.054 | 2.16 / 4.59 / 6.90 | 0.81 / 0.73 | 7 |
| 229 | held | 50,257 | 20,170 | 0.495 | 0.053 | 2.21 / 4.23 / 6.52 | 0.88 / 0.74 | 6 |
| 278 | held | 132,011 | 47,224 | 0.479 | 0.041 | 1.51 / 2.46 / 3.60 | 0.79 / 0.72 | 21 |
| 297 | held | 53,169 | 21,027 | 0.483 | 0.054 | 2.13 / 4.60 / 6.73 | 0.90 / 0.82 | 6 |
| 361 | held | 50,040 | 19,854 | 0.497 | 0.054 | 2.24 / 4.26 / 6.48 | 0.89 / 0.83 | 4 |

**Record-table residency on all 233 blocks** (census-text z per block):
- 8 B per record: 199/233 blocks fit the i9's 256 KiB L2, holding 76.0% of records.
- 12 B per record: 112/233 blocks fit, holding 39.9% of records.
- 16 B per record: 0/233 blocks fit.
- z_b ranges from 18,756 to 59,392, median 21,930.

**Anchor choice is cost-irrelevant.**
- Index arithmetic on records is free and balances best.
- Open's D-ranks are equivalent, plus about 0.35% split records.
- Bucket heads balance worse and land inside RLE1 runs.
- p alone gives no memory-level parallelism: a single dependent chain costs 22.8-124 ms.

## Charged budget

All figures are x1 ms pf over 233 blocks at i9 10T prices. Source: `python3 ssd_price.py > price.out`.

| component | low | high | price basis (cited) |
|---|---:|---:|---|
| E record emission, 8-16 B per record | 1.81 | 5.41 | B x 0.017 stores floor (prices.md s0) + control from cmp8_ssse3 0.175 (s5) to 8 uops x A-uop 0.0513 x P9.3 1.6 (R5 band-record-floor F0 method) |
| E pessimistic | 29.12 | 29.12 | P10.2 measured emission 5 ns per band record (VM; includes word copies), rejection-only |
| C segment control, 96 anchors | 0.08 | 0.45 | 22,368 starts x branch_miss 3.65 (i9p:5146) to 20 ns (P10.2 band start, VM, realised) |
| P prefix sums | 0.01 | 0.01 | psum_avx2 0.296 (s5) |
| RB re-basing, segment-relative sources (conditional) | 0 | 3.89 | copies x rand_hop_mlp_open_l1 0.67 (i9p:4954) |
| CH successor chase, 96 anchors | 5.43 | 11.92 | chase floor 0.9326 (s3) to max(Open chase stage 1.433 pf (i9f:56-58), residency L2 1.33 / L3 4.45 (i9p:4961/4968) at 12 B, L3 share 0.147, / lane efficiency 0.875) |
| CH sensitivity | 16.0 | 16.6 | L2 share 192 KiB; or each hop at P9.3 2.85 |
| G source-time gathers ((record, offset) sources, conditional) | 7.29 | 10.39 | copies x the same residency prices; low end scaled to the chase floor |
| CV successor row -> index | 7.75 | 29.53 | z x 1.33 (i9p:4961) to rank512 5.07 (s5) |
| RX radix reorder | 33.78 | 33.78 | 2 z x 2.9 (i9p:5111; OPL check) |
| SC scatter reorder | 26.07 | 26.07 | z x 4.45 (i9p:4968; OPL check) + n/8 bitmap scan x 0.006 |

**P9/P10 realisation applied.**
- No record is priced at a store alone. E carries R5 band-record-floor's uop floor with P9.3's x1.6, and P10.2's 5
  ns per record as the pessimistic column.
- The successor chase is not an interval-walk event: one load per hop, no interval arithmetic, and a data-dependent
  exit only at segment ends. Its price is the measured shape of Open's own chase stage and the 8-lane interleaved hop
  rows. Pricing each hop at P9.3's 2.85 ns would give 16.6 ms (sensitivity row).
- Segment starts carry P10.2's 15-20 ns per-start control at the high end.

| variant | x1 ms | ns/run | share of A_10 72.01 | left of A_10 for acquisition, ns/run | share of the 8.73 ns/run bar |
|---|---:|---:|---:|---:|---:|
| D0 walk-shaped, absolute sources | 1.90-5.86 | 0.13-0.39 | 2.6-8.1% | 4.37-4.63 | 1.4-4.4% |
| D0, segment-relative sources | 1.90-9.75 | 0.13-0.64 | 2.6-13.5% | 4.11-4.63 | 1.4-7.4% |
| D0 at P10.2 pessimistic emission | 29.21-33.46 | 1.93-2.21 | 40.6-46.5% | 2.55-2.83 | 22.1-25.3% |
| D-stitch(96), absolute-time sources | 7.33-17.78 | 0.48-1.17 | 10.2-24.7% | 3.58-4.27 | 5.5-13.4% |
| D-stitch(96), (record, offset) sources | 14.62-32.06 | 0.97-2.12 | 20.3-44.5% | 2.64-3.79 | 11.1-24.3% |
| D-stitch(256), (record, offset) sources | 14.77-31.89 | 0.98-2.11 | 20.5-44.3% | 2.65-3.78 | 11.2-24.1% |
| D-rows(96) | 22.36-61.59 | 1.48-4.07 | 31.1-85.5% | 0.69-3.28 | 16.9-46.6% |
| D-time radix, absolute / (record, offset) sources | 33.78 / 41.07-44.17 | 2.23 / 2.71-2.92 | 46.9 / 57.0-61.3% | 2.52 / 1.84-2.04 | 25.6 / 31.1-33.4% |
| D-time scatter, absolute sources | 26.07-31.48 | 1.72-2.08 | 36.2-43.7% | 2.68-3.03 | 19.7-23.8% |

**Seed S4 answer.** Yes, the stitch removes the reorder.
- Like for like (both pay G, and the radix's last pass writes the stream), chase + emission + control costs 7.32-17.77
  ms against the radix's 33.78. The relief is **16.0-26.5 ms of A_10**.
- It stays within the bar at 0.48-2.12 ns/run of 8.73.
- It applies only to constructors that already emit successor links, which costs z resume ranks (M3).

**Fit with the cheapest known acquisition.** That is S_B bookkeeping-free stepping (VLB C4, with free sources as a
labelled assumption). It is walk-shaped, so D0 applies. It is two-phase, because 84% of copies cross segments (M5).
- **Cap basis.** The acquisition is >= 127.9 - 34.09 = 93.81 ms. With K 47.15 that is 140.96 against 119.16, over by
  21.80 before delivery and by 23.70-31.55 with D0. Excluded whatever delivery costs.
- **Hard floors** (R4 check s5: central +0.14, range -1.56..+1.84 over G_B 0.65-0.75 G_A and L 128/255). With D0 at
  floor prices (1.90-2.69 ms):
  - range -4.25..-0.06;
  - with S_B's own per-visit wiring store (0.2151 ns) credited against the z phrase-start records (D0 net
    0.65-1.44 ms): -3.00..+1.19;
  - the central case becomes -0.51..-2.55 in every accounting;
  - at P10.2 pessimistic emission: -35.0..-27.4.
- So delivery shrinks S_B's window and makes its central case negative. It does not close the most favourable corner
  (G_B about 0.65 G_A) unless the wiring credit is refused, and then only by 0.06 ms.
- **R5 parse-vs-ranks** (COMPLETE, scoped IMPOSSIBILITY): one-sided gap-arithmetic decoders are single-chain,
  text-order decoders. Their delivery is fused (D0 with no stream), so delivery adds nothing there, and their LB is
  already 5.83-5.86 ns/run > 4.76.

**Segment-independent parsing (M5).** It adds >= 17.2, 49.0 and 81.3 ms of copy work at K = 16, 96 and 256. STOP.

## Verdict

**CONDITIONAL** (scope: Runs -> Output F2 route, delivery sub-cost inside A_10 = 72.0 ms, pf x1, i9 10T).

The mechanism is exact: core-Lean stitch, prefix-sum and repeat laws, plus Lemma S checked on 226,650 records. Its cost
depends on the record form the acquisition delivers:
- **D0** (walk-shaped constructors: records emitted in text order per lane, stitched by prefix sums): 1.90-5.86 ms, or
  up to 9.75 with segment-relative sources. That is 2.6-13.5% of A_10.
- **D-stitch** (successor-linked records chased from 96-256 index anchors): 7.33-17.78 ms with absolute-time sources,
  14.62-32.06 ms with (record, offset) sources. That is 10-45% of A_10, and 16.0-26.5 ms cheaper than the radix
  reorder.
- **D-rows**: 22.4-61.6 ms. **Radix**: 33.8-44.2 ms.

Conditions:
- (a) The acquisition delivers that form.
- (b) Sources arrive as absolute or record-relative times. A source given as a row is an SA sample and belongs to
  acquisition.
- (c) For non-walk links, a cycle certificate (R7 cycle-certificate).
- (d) The A-uop emission allowance: unmeasured, pessimistic at P10.2's 29.1 ms.

Three scoped results:
1. **IMPOSSIBILITY (scoped): a segment-local order is never cheaper than a rank.** It is the full successor permutation
   (M2): z - 233 distinct, non-local resume rows (M1, M3; C1; P5). The premise "a successor is cheaper than a rank" is
   false. Segmentation buys memory-level parallelism, not information. Delivery is therefore not a separate F2
   obstacle: it is P11.2's ISA-sampling obstacle in linked form.
2. **STOP (scoped): segment-independent parsing.** z_seg = 1.9-5.2 z.
3. **Delivery is not the binding F2 constraint.** The cheapest known acquisition (S_B) is excluded at the cap basis by
   >= 21.8 ms before delivery. At hard floors it stays UNDECIDED only at its most favourable corner (+1.19 with the
   wiring credit, -0.06 without). D0 makes its central case negative (-0.51..-2.55).

**Overlaps.**
- **R5 parse-vs-ranks** (B2: >= r - 1 selects per block for gap arithmetic) reaches the same conclusion from the select
  side.
- **R5's STOP on the "SA-sample text order" (91.5 > 72.0)** is a different item. It covers 1.2833 r heads+tails by L3
  scatter; this file covers z = 0.385 r records delivered by chase.
- **R6 a-ind-census.** Its (pi_H, d) is a successor relation on r run heads. The same stitch prices its list ranking
  at 14.1 (floor), 21.7 (Open stage) or 43.6-49.8 (residency, 8 B entries, L3 share 0.496), plus emission 4.7-14.1,
  against a radix of r items at 87.8.
- **R7 cycle-certificate.** The stitch acceptance test is a by-product certificate exactly when links are psi-exact.
- **R6 hybrid-regions** (STOP). Its seams are already in R2's line items; at region boundaries the stitch law here is
  the one a hybrid needs.
- **kempa-lz check.** D0 is its mark-offset lanes, applied to records.
- **Open.** D-stitch is out_tail_tour at record granularity, with the same acceptance rule.

## Replay

Run from `/home/user/mibz2/research/inversion-discovery/rounds/R7/segment-stitch-delivery/`:

```
python3 ssd_counts.py --zseg 1,16,96,256 20 56 91 178 229 278 297 361 > counts8.jsonl   # ~16 s; walk law + Lemma S asserted per record
python3 ssd_agg.py counts8.jsonl > agg.out        # pooled / fit / held-out tables, 233-block L2 residency (census-text z)
python3 ssd_price.py > price.out                  # price list, variants vs A_10 / bar, S_B window, pi_H overlap
~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean Stitch.lean    # silent = checked (stitch, anchor_base, jump_succ, walk_repeat)
```
