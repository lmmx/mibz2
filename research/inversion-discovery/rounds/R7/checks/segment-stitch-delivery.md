# Check: R7 segment-stitch-delivery (independent, adversarial)

State: FINAL (2026-12-24), round R7 check, build-free. Scripts and raw outputs are in
`rounds/R7/checks/segment-stitch-delivery/`. None of them imports the inventor's `ssd_*.py`. The parse oracle is
census-text `ct` (sa, lcp, T and isa are used for counting only), cross-checked by an independent `bytes.find` LZ77.

**Verdict: CONDITIONAL, narrowed.**
- Exactness holds for orbit-local links and walk-shaped lanes. There are three unstated requirements, all cheap or
  already named elsewhere.
- The headline economics are overstated:
  - S4's "the stitch removes the reorder (relief 16.0-26.5 ms)" holds only for successor INDEX links. M1/M3 show that
    a non-walk constructor holds successor ROWS. With rows the reorder comes back as a row->index rank:
    - realised D-rows is 41.0-68.1 ms, against radix + G at 46.0-49.5;
    - the relief is -22.1..+8.6, so the reorder is not removed.
  - Realised D-stitch with index links is 30.4-38.6 ms, not 14.6-32.1. Its relief is 7.4-19.2 ms over the radix and
    -0.3..+17.3 over the scatter.
- S_B: D0 inside S_B's walk, at 10.9 visits per record, needs per-visit emission control. That closes the S_B window at
  every hard-floor corner under the campaign's additive convention. The candidate's "+1.19 (wiring credit) / -0.06"
  becomes -1.9..-4.5 at the most favourable corner.
- The scoped IMPOSSIBILITY (M3, a corollary of C1 + P5) and the STOP for segment-independent parsing (M5) stand.

## Question
Is the candidate's CONDITIONAL exact, fully charged and correctly budgeted against A_10 = 72.01 ms (4.76 ns/run)?
- Exactness: primary row, periodic and multi-cycle crafted L, RLE1 seams, bucket boundaries, acceptance test.
- Uncharged operations and free oracles.
- Recounts on fresh blocks.
- Repricing with the P9/P10 realisation evidence.

## 1. Exactness

**Lean.**
- The candidate's `Stitch.lean` re-checked: `lean Stitch.lean` (v4.37.1) is silent, exit 0.
- Own `Revisit.lean` (core Lean, silent, exit 0). It proves `walk_get`, that position i of the walk is f^i x, and
  `revisit_of_short_cycle`: a closed cycle of length 0 < c < n through the root puts the root at walk positions 0 and
  c. So the visited-field test sees every short root cycle. It also proves `no_early_return`.

**End-to-end functional D-stitch on real blocks** (`chk_counts.py`; `chk_counts.jsonl`).
- Setup:
  - record table in start-row order, succ indices, K index anchors rooted at the record at row p;
  - 8 or 12 interleaved lanes with a visited field and (seg, reltime) written back;
  - followers stitched by prefix sums, then the acceptance test;
  - a sequential consumer rebuilds T from (record j, offset o) sources, overlapping copies included.
- Result: **T byte-exact on all 5 fresh blocks x {K 96, 256} x {8, 12 lanes} (20/20)**. The rebuilt record times
  equal the parse's start times. Lemma S is true on all 167,023 records.

**Crafted inputs** (`chk_crafted.py`; `crafted.out`).
- 831 cases:
  - 150 random texts and 60 periodic u^k;
  - 1-3 unequal-byte transpositions of each (F unchanged, psi cycles change);
  - block 244's full L, plus 1- and 2-swap crafted variants.
- 657 of the 831 cases are multi-cycle.

| test | result |
|---|---|
| D0 (lanes walk psi from anchor rows) + acceptance + repeat rule (one overlapping copy, distance c) | equals the reference walk(p, n) on **831/831** (174 accept, 657 repeat) |
| D-stitch with psi-exact (orbit-local) links: acceptance on multi-cycle psi | **0/657** accepted; 174/174 single-cycle accepted |
| root chain closes at exactly p's cycle length | 831/831 |
| **non-orbit-local "row-covering" links** (`chk_rowcover.py`, own code) | D-stitch test **accepts 395/395** multi-cycle cases; output differs from the reference on **394** |

The last row independently replicates R7 cycle-certificate's overlap (121,817 exploitable pairs). The acceptance test
is a certificate only for orbit-local link facts. The candidate states this ("certifies the links' own permutation, not
psi"), but its condition (c) has a price:
- a class-H certificate costs >= 6.81 ms (H floor) and 55.51 ms for the cheapest found (Open's split at floors);
- with that certificate, D-rows plus certificate is 47.8-123.6 ms against A_10 = 72.0.

**Unstated requirements (cheap).**
1. Per-copy bounds check in the consumer: 0 <= src < t, with the source's segment on the root chain. This is needed for
   memory safety on crafted input and on the repeat path, where a row-space source can lie on another cycle with no
   base[]. It costs 2 uops x 1.6 per copy = **0.95 ms**, uncharged.
2. K = min(K, z_b), so that index anchors are distinct on tiny blocks. Without it a valid block is routed to the walk.
   This is free.
3. RLE1, CRC, primary row and bucket boundaries: no counterexample. The consumer is sequential, so stitch seams never
   become RLE1 seams, and the root is the record at row p (`x[0] == p` asserted).

## 2. Recounts (5 fresh blocks; none in the inventor's 8; 3 held-out)

Source: `chk_agg.out`.

| block | split | z (= census-text) | succ row <= 4096 | asc/z | eff K96 8/12 | eff K256 8/12 | copies with source in own seg (K96): ct SRC / ANY source (bytes) | z_seg96/z |
|---|---|---:|---:|---:|---|---|---|---:|
| 130 | fit | 18,756 yes | 0.0595 | 0.501 | 0.892/0.797 | 0.963/0.944 | 0.167 / 0.316 (0.425) | 3.914 |
| 165 | fit | 49,076 yes | 0.0406 | 0.483 | 0.889/0.777 | 0.942/0.914 | 0.177 / 0.312 (0.374) | 2.457 |
| 244 | held | 20,689 yes | 0.0546 | 0.499 | 0.807/0.695 | 0.983/0.975 | 0.172 / 0.320 (0.492) | 4.015 |
| 270 | held | 59,392 yes | 0.0421 | 0.487 | 0.804/0.711 | 0.936/0.898 | 0.077 / 0.192 (0.175) | 1.971 |
| 350 | held | 19,110 yes | 0.0525 | 0.493 | 0.845/0.783 | 0.948/0.912 | 0.172 / 0.337 (0.469) | 4.388 |
| pooled | | 167,023 | 0.0464 | 0.490 | 0.847/0.753 (mean) | 0.954/0.929 | 0.139 / 0.274 | 2.862 |

- **z_seg confirmed independently.** A `bytes.find` greedy with no SA and no ct (`chk_zseg_naive.py`) gives exactly the
  SA-based z_seg on 130 (73,416) and on 270 (117,034). A 60 KB prefix also agrees (2,792 and 5,721). The M5 STOP stands:
  z_seg96/z is 1.97-4.39 per block, so even at the minimum K_class copies rise by >= 18.8 ms.
- **Minor correction.** The candidate's 15.8% "copies with source in own segment" uses one nearest-in-rank source. Any
  full-length source is in-segment for 19-34% of copies (17-49% of copied bytes), about 2x. "Most copies cross
  segments" still holds.
- **Lane efficiency** in the simulated chase, measured as the makespan of the interleaved loop: 0.847 at K96/8 lanes,
  against the inventor's modelled 0.875. This repricing uses 0.847.
- **Residency (233 blocks)** reproduced: 199/112/0 blocks fit 256 KiB at 8/12/16 B; z_b ranges 18,756 / 21,930 / 59,392.

## 3. Uncharged operations and free oracles found

1. **Index-form links are a free conversion.** The S4 "yes" assumes it. By the candidate's own M1/M3, a non-walk
   constructor obtains each successor as a resume ROW psi(e_i).
   - Turning rows into record indices costs a rank per record (10.6-29.5 ms realised) or a radix (33.8 ms). That is
     the reorder again.
   - D-stitch, as priced, has no known producer. Condition (a) hides this.
2. **The D0 re-basing low of 0 is impossible for K > 1.** Lanes cannot know absolute times before the stitch, so
   re-basing costs at least 2 uops per copy.
3. **In-walk emission control for D0 when lane steps are not records.**
   - In S_B stepping, V = 50.00M visits (L=128) or 60.25M (L=255) carry z_B = 4.594M records, which is 10.9 or 13.1
     visits per record.
   - Emission and the reltime counter need >= 1-2 uops per visit (predicated) or one mispredict per record
     (z_B x 3.65 = 16.8 ms).
   - P10.2 is the realisation evidence for this: data-dependent exits inside a dependent walk cost 15-20 ns on the
     VM. The candidate charges control only per segment start.
4. **The wiring credit is double use.** The 0.2151 ns per visit builds the link table before the walk; it cannot
   also be the walk's record store. The credit is refused.
5. **Record count for S_B.** The candidate prices D0 for S_B with z = 5.82M, but S_B delivers classic-triple records,
   z_B = 4.59M (VLB). This alone moves the no-credit best corner from -0.06 to +0.32. Item 3 dominates.
6. **G residency.** G is priced L2-resident inside the consumer, but the consumer's 900 KB output window evicts the
   257 KB record table.
   - Resolving sources needs its own pass: 11.2-14.8 ms.
   - Otherwise G rises up to copies x L3 MLP = 25.8 ms.
   - G cancels in the relief comparison but not in the shares of A_10.
7. **Consumer bounds check** (section 1): 0.95 ms.
8. **Mispriced pessimistic column.** P10.2's 5 ns is per BAND: word copies plus 5 record pushes. That is about 1 ns per
   pushed record, so the "E pessimistic 29.12 ms" and "D0 at P10.2 pessimistic 29.2-33.5" rows are about 5x too
   pessimistic. They are not a valid rejection basis. The realised E is 5.4-5.8 ms.

## 4. Repricing (x1 ms pf, 233 blocks, i9 10T; `chk_price.py` -> `chk_price.out`)

Prices:
- Open chase stage: 1.433 (i9f:56-58).
- rand_hop_mlp_open_l1/l2/l3: 0.67 / 1.33 / 4.45 (i9p:4954/4961/4968).
- branch_miss: 3.65 (i9p:5146).
- radix_pass_4b: 2.9 (i9p:5111).
- rank512: 5.07; psum_avx2: 0.296 (prices.md s5).
- Stores floor: 0.017 ns/B (s0).
- A-uop: 0.0513 x P9.3 1.6.
- P10.2: 1 ns per pushed record, 20 ns per segment start.

| variant | candidate | realised (this check) | basis of the change |
|---|---:|---:|---|
| D0, lane step = record | 1.90-9.75 | **7.77-11.12** | E 5.41-5.82; RB >= 2 uops x 1.6 per copy; check 0.95 |
| D-stitch(96), index links, (record, offset) sources | 14.62-32.06 | **30.35-38.56** | CH 12.31-16.54 (Open stage / residency at 256-192 KiB / 0.847); G own pass 11.23-14.80 |
| D-stitch(96), without G | 7.33-17.78 | 19.12-23.77 | |
| **D-rows(96)**, the form M3 implies | 22.36-61.59 | **40.97-68.09** (central 54.5) | + CV 10.61-29.53 |
| radix + G + check (comparator) | 41.07-44.17 | 45.96-49.53 | |
| scatter + G + check | 33.36-36.46 | 38.26-47.65 | |
| D-rows + certificate (non-orbit-local links) | not priced | 47.78-123.60 | R7 cycle-certificate 6.81-55.51 |

Relief (comparator minus variant, same G and check):
- D-stitch (index links): **7.4..19.2 ms** over the radix and **-0.3..17.3** over the scatter. The candidate claims
  16.0-26.5.
- D-rows: **-22.1..+8.6** over the radix and -29.8..+6.7 over the scatter. The reorder is not removed.

Shares of A_10: D-stitch (index links) 42-54%; D-rows 57-95% (2.71-4.50 ns/run of 4.76).

**S_B window** (R4 check s5: central +0.14, range -1.56..+1.84 at hard floors, additive). D0 for S_B at floors is:

> z_B x 8 B stores + per-visit control + C (branch-miss floor) + P + RB floor (2 uops per copy)

| per-visit emission control (L=128) | D0 | S_B range | central |
|---|---:|---:|---:|
| 1 uop/visit (ptr += flag; extreme floor) | 3.75 | -5.31..-1.91 | -3.61 |
| 2 uops/visit (store + ptr add) | 6.31 | -7.87..-4.47 | -6.17 |
| branchy, 1 mispredict per record | 17.95 | -19.51..-16.11 | -17.81 |

At L=255 it is worse (4.27 / 7.37 / 17.95).
- **The S_B class is excluded at every hard-floor corner under the additive convention.**
- It stays UNDECIDED only under fused accounting (R4 check s6), where per-visit uops may hide under the memory-level
  chase floor.

## 5. Overlaps (named)
- **R7 cycle-certificate.**
  - Its overlap claim is replicated: the row-covering route passes D-stitch's test on 395/395 multi-cycle cases.
  - Its prices turn the candidate's condition (c) into 6.81-55.51 ms for non-orbit-local constructors.
- **R4 check s5.** That S_B window is re-closed here by delivery.
- **R5 band-record-floor.** It supplies the F0 uop method used for E.
- **R5 parse-vs-ranks.** It is consistent: single-chain decoders fuse delivery.
- **R6 a-ind-census.** The pi_H stitch prices inherit the same objections:
  - its links are on run heads;
  - a row->index map is again needed unless the links are already head indices.

## 6. Verdict (data for the principal)

**CONDITIONAL, narrowed** (scope: Runs -> Output F2 route, delivery sub-cost inside A_10 = 72.0 ms, pf x1, i9 10T).

Exactness:
- Exactness holds: Lean stitch and revisit laws; 20/20 end-to-end real-block rebuilds; 831/831 crafted and periodic
  cases for walk-shaped lanes and for orbit-local links.
- Two requirements must be added: a per-copy bounds check (0.95 ms) and K = min(K, z_b).

What survives:
- D0 for lanes whose step is a record (7.8-11.1 ms realised).
- D-stitch for index-form orbit-local links (30.4-38.6 ms realised, relief 7.4-19.2 over the radix). No constructor is
  known to emit that form.

Two claims are refuted as stated:
1. "S4: yes, the stitch removes the reorder": for the successor-row links that M3 itself derives, D-rows costs about
   as much as the reorder.
2. "S_B UNDECIDED at its most favourable corner": D0's in-walk emission control closes it at every additive
   hard-floor corner.

Unchanged: the M3 scoped IMPOSSIBILITY (a corollary of C1 and P5, not a new bound), the M5 STOP, and "delivery is not
the binding F2 constraint".

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R7/checks/segment-stitch-delivery
python3 chk_counts.py 350 > c_350.jsonl; python3 chk_counts.py 130 165 270 244 > c_rest.jsonl
cat c_350.jsonl c_rest.jsonl > chk_counts.jsonl                   # ~1 s/block
python3 chk_zseg_naive.py 130 > zseg_naive_130.json; python3 chk_zseg_naive.py 270 > zseg_naive_270.json
python3 chk_crafted.py > crafted.out                              # ~5 s
python3 chk_rowcover.py > rowcover.out                            # ~10 s
python3 chk_price.py > chk_price.out                              # arithmetic
~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean Revisit.lean   # silent = checked
python3 chk_agg.py > chk_agg.out                                  # recount table
```
