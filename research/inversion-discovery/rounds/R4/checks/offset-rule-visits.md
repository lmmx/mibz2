# Check: R4 offset-rule-visits (adversarial, independent)

State: DONE. Build-free. The scripts and raw outputs are in `rounds/R4/checks/offset-rule-visits/`.

## Verdict

**Confirmed.** The a0/a1 STOP, Lemma T and Lemma L2 hold. I recounted each on fresh blocks, held-out blocks included.

**RIF "CONDITIONAL, about one bar": NOT SUSTAINED. It is a STOP at the cost bound as specified (scoped).**

- **Cited prices only (METHOD).** The mechanism the file specifies (decoder code test, 96 anchors protected) cannot clear the 8.05 ms pf bar at any event price. With free events it nets +7.37 ms x1: 23.09 saved minus 15.72 fixed.
- **With allowance A1.** It needs realised interval-walk events of 3.56 ns or less on links tables that live in L3. That is below one L3 MLP hop (4.45).
- **A1 plus a new, unpriced chase change** (the 96 anchors moved onto kept rows). It needs events of 4.78 ns or less. That is about one MLP hop per event, the allowance that P9 says realises at 3.5-16x the hop.
- **At the P9 scalar realisation (7.9 ns/event)**, the three variants net -4.76 / +1.39 / +4.12 ms x1 pf.

The corrected Links->Output pf stage with RIF as specified is 98.66 + 4.76 = **103.4 ms x1**, against a bar budget of 90.61. Even with free events it is 91.3.

**Exactness.** RIF is byte-exact on 60/60 decoder-view replays. However, the file's periodic/multi-cycle argument is **false**. Two families of counterexamples are accepted with taken == m*. Output stays correct only because of downstream code in Open, and a zero-cost repair (abort unless walked == |Y|) is required.

## Question

This is an independent adversarial check of `rounds/R4/offset-rule-visits.md`:
1. The a0/a1 STOP (keys learned elsewhere lose containment): arithmetic and scope.
2. Lemma T (bookkeeping-free S_B IMPOSSIBILITY).
3. Lemma L2 (chase-time skip rules are dominated).
4. RIF CONDITIONAL, about 1 bar:
   - exactness: primary row, periodic and multi-cycle blocks, RLE1 seams, bucket boundaries, a decoder-realisable twin test;
   - uncharged operations and free oracles;
   - a recount on fresh blocks;
   - cost against the right hole (Links->Output, bar 8.05 pf / 10.58 direct), with P9 applied.

## Method: a decoder view, independent of the inventor's code

**`openc.py`** builds Open's retained set, arena, elimination and seal from (L runs, p) only. It mirrors `map/open-structure/verify.py`.
- It uses the real seal codes: a literal band's code is its byte, an inline band gets a fresh code, and a long band is deduplicated by content.
- Dedup is assumed perfect, which favours RIF. Open's 1024-entry hash can miss duplicates, and every miss removes twins.
- `links = code << bits | succ`.
- `sanity.py` confirms it. On blocks 63 and 248:
  - m, bands, short, long and steps equal `block-costs.tsv`;
  - succ, word lengths and words equal the oracle tour.

**`rifc.py`** runs RIF on those links.
- The twin test is the one the decoder can realise: **code equality**, not lcp word equality.
- **The 96 anchors are protected**, as the file specifies (sentinel links at `(root + i*m/N) % m`, out_tail_tour.rs:978).
- Composite words are built from code words only.
- The replay is spelled from codes; T is used only for the comparison.
- A lane simulation follows Open (taken, sentinels, one 96-cycle, out_tail_tour.rs:1505-1588).

**Families.**
- code4/6/8: anchors protected.
- cont6: oracle content test, anchors protected.
- cont6_markonly: only p protected. This equals the inventor's counting. It matches the inventor's rif3 static6 counts **exactly** on block 9 and on all 8 fresh blocks: removed, events, heads, content groups and long_after (`inv_rif3_fresh8.jsonl`).

**Blocks.** 20 in total, 10 of them held-out; m = 2,127,885 (scale to x1: 12.485).
- Fresh, never used by the inventor: fit 3, 63, 128, 190; held-out 248, 321, 386, 403.
- The inventor's 12, recounted in the decoder view: fit 9, 57, 99, 143, 178, 206; held 237, 280, 342, 380, 413, 427.

## 1. Exactness of RIF

**Replays.** 60/60 are byte-exact: 20 blocks x Wmin {4, 6, 8}, code test, anchors protected. The lanes accept with taken == m* and one 96-cycle, and walked == |Y| and visits == m* in every case.

**F1: the acceptance argument is false.** The file says "on a periodic block a fully removed cycle is caught by taken != m*". It is not caught. A cycle whose rows are all in Y adds 0 to m* = m - |Y| and holds no head, so taken == m* still holds. `synth.py` (`synth.jsonl`) gives two families:
- **(A) A valid libbzip2 block X = u^6** (h = 960, n = 5,760), with the real origPtr and also all six in-group offsets of p. RIF runs without the Q1 gcd reduction, which happens if RIF is placed before the R1 periodicity contract.
  - Open's chase rejects (taken 960 != 5,760).
  - RIF static6 removes 5,664 rows, so m* = taken = 96, and it **accepts** with 960 B.
- **(B) A malformed g = 1 multi-cycle L** = BWT(v)[20,000] ++ stretch6(BWT(u)[20]), with p = 0 and p = 291. The Q1 reduction does not apply because g = 1.
  - Open rejects (20,000 != 20,120).
  - RIF removes the whole stretched cycle (120 rows) and **accepts** with 20,000 B.

**Repair (required).** In every case walked != |Y| (864 vs 5,664; 0 vs 120). Adding "abort RIF unless walked == |Y|" rejects all 8 cases. It costs one compare, about 0 ms.

**Why there is no wrong output today** (`synth_repeat.py`, 8/8 cases). The accepted output is a prefix of the reference, namely p's cycle W. A chain from a head stays on the head's own cycle, so it returns to a kept row, and a removed cycle holds no head.
- The pf settle path checks the raw length in `PageSettlement::complete` and returns RetryFromRuns (out_tail_tour.rs:142-148).
- The no-settle `finish` truncates and calls `repeat(n)`, which produces W^inf cut at n (out_tail_tour.rs:1951, open.rs:3247). That is the reference semantics: `repeat_n_equals_reference` is true in 8/8 cases.

So exactness rests on downstream checks the file never states, not on its own argument. An integration that trusted taken == m* without those checks would be unsafe without the repair.

**Direct Program path: not addressed.** `program.rs capture` calls `interval_rle::edited_length` (interval_rle.rs:387). That call edits row link codes, using seal-time rle_meta (raw_mass, ret_start, aa_bands, suffix bands) and single-hop comparisons along edges. RIF must therefore either run after those edits, on the edited codes, or stay confined to the settle path. All counts here are on seal codes.

**No counterexample found in the remaining cases.**
- The primary row and the anchors are protected.
- Bucket boundaries: twins need equal codes, hence the same word and terminating byte.
- RLE1 seams on the settle path: T is unchanged, and composite words are ordinary inline or long words.
- u16 page codes (out_tail_tour.rs:285-300): after RIF the code space is at most 0.587 of 2^(31-bits) for code6 and 0.797 for code4. Codes therefore stay below `widths.len()` and 2^16.
- Code test vs the oracle content test: removed is 0.26% lower and twins 0.006% lower. This oracle was not material.

**Lean.** `RifMerge.lean` compiles: lean v4.37.1, no sorry and no axiom, `lean_check.out` empty. It is a list-concatenation law (`composite_eq_of_parts` is `rw [h]`). It does not cover acceptance or closure, which is where F1 lives.

## 2. Recounted counts (decoder view, code6, anchors protected)

| block | split | m | removed (code6) | /m | events code6 (mark-only) | groups | dict KiB | max depth | METHOD net @3.77 / A1 @7.9 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | fresh fit | 112,070 | 43,474 | 0.388 | 7,244 (6,435) | 1,690 | 120.0 | 86 | +5.4 / +4.5 |
| 63 | fresh fit | 90,620 | 21,675 | 0.239 | 4,434 (3,627) | 906 | 108.5 | 137 | -0.7 / +0.1 |
| 128 | fresh fit | 94,192 | 30,972 | 0.329 | 6,606 (4,863) | 1,141 | 92.2 | 295 | +2.2 / +0.6 |
| 190 | fresh fit | 83,393 | 20,634 | 0.247 | 4,202 (3,302) | 828 | 92.4 | 73 | -0.8 / -0.1 |
| 248 | fresh held | 87,894 | 26,893 | 0.306 | 4,019 (3,536) | 1,043 | 82.3 | 70 | +3.2 / +4.3 |
| 321 | fresh held | 110,695 | 44,264 | 0.400 | 7,514 (6,340) | 1,483 | 121.2 | 269 | +6.1 / +4.8 |
| 386 | fresh held | 125,293 | 33,508 | 0.267 | 7,043 (5,009) | 1,531 | 110.3 | 367 | -2.4 / -2.4 |
| 403 | fresh held | 123,334 | 45,360 | 0.368 | 8,468 (7,450) | 1,696 | 118.1 | 410 | +3.5 / +2.1 |
| 9 | inv fit | 99,505 | 36,808 | 0.370 | 5,987 (5,326) | 1,390 | 123.4 | 127 | +5.9 / +5.4 |
| 57 | inv fit | 109,923 | 30,291 | 0.276 | 6,252 (5,601) | 1,925 | 87.3 | 160 | -4.0 / -4.1 |
| 99 | inv fit | 107,784 | 28,219 | 0.262 | 7,135 (5,184) | 1,011 | 73.4 | 414 | -1.3 / -2.5 |
| 143 | inv fit | 93,872 | 27,931 | 0.298 | 4,621 (3,738) | 1,077 | 102.6 | 134 | +2.9 / +3.7 |
| 178 | inv fit | 95,202 | 30,843 | 0.324 | 8,975 (5,161) | 861 | 120.0 | 564 | +0.5 / -3.7 |
| 206 | inv fit | 87,065 | 23,344 | 0.268 | 3,937 (3,455) | 913 | 81.2 | 62 | +1.1 / +2.3 |
| 237 | inv held | 96,306 | 36,447 | 0.378 | 5,463 (4,686) | 978 | 75.6 | 80 | +6.9 / +6.8 |
| 280 | inv held | 148,276 | 27,242 | 0.184 | 5,041 (4,879) | 1,775 | 68.7 | 57 | -4.0 / -1.6 |
| 342 | inv held | 98,396 | 35,555 | 0.361 | 5,377 (4,560) | 1,348 | 103.9 | 77 | +5.2 / +5.4 |
| 380 | inv held | 168,897 | 44,202 | 0.262 | 8,815 (7,365) | 2,375 | 95.8 | 439 | -2.3 / -1.8 |
| 413 | inv held | 95,575 | 36,637 | 0.383 | 6,862 (5,630) | 1,183 | 116.1 | 219 | +6.1 / +4.4 |
| 427 | inv held | 99,593 | 32,763 | 0.329 | 5,032 (4,686) | 1,279 | 100.9 | 60 | +4.0 / +4.6 |

Pooled over the 20 blocks:
- **Removed share.** removed/m = 0.309 (fit10 0.302, held10 0.314; the 4 fresh held-out blocks 0.335). The inventor's 0.300 / 0.302 is reproduced.
- **Anchor effect.** The file's own design protects 96 anchors, but the inventor counted with only p protected. Protecting them raises:
  - events by **+22.5%** (x1: 1.26M to 1.54M; events per removed row 0.153 to 0.187);
  - group parts by +27%;
  - long composite bytes by +20.5%;
  - dictionary bytes by +17.7%: +85.8 KiB/block with p only, +99.7 KiB/block with anchors, so Open's dictionary goes from about 37 to about 137 KiB/block.
  - Anchors split chain intervals at every deeper level; chains reach depth 57-564.
- **Groups.** 26,433 groups (1.24% of m) with 186,513 parts. The put charge (inline 5.55, long 13.8 + 0.095/B) is larger than a per-part charge (inline parts 0.52 + long parts 9.43 + 0.017/B), so composite building is not undercharged.

## 3. Corrected ledger

Scope: pf, x1 ms, the Links->Output hole. That hole is replaced at 98.66, has a bar budget of 90.61 (bar 8.05) and a 10 GB/s cap of 28.92 (prices.md §2).

**Saving side.** I kept the inventor's reuse-adjusted saving model, which is the generous one:
- near-reused removed visits are priced at 0.933 and the rest at c_far, from chase 1.433;
- spell 0.493 x 60.43 / m = 1.121 per removed visit;
- each added long visit costs 9.448.
- The floor-consistent alternative saves only 17.69.

**Construction side** (`price_check.py`, `price_check_all20.txt`):

| step (20 blocks) | save | fixed | net @2.85 / 3.77 / 4.45 / 7.9 / 10.86 | ev* for bar |
|---|---:|---:|---|---:|
| inventor model, recounted (oracle words, p only, C1 = (m - twins) x 0.282) | 23.19 | 11.91 | +7.69 / +6.54 / +5.68 / +1.34 / -2.39 | 2.57 |
| + C1 per **input** element: m x 0.2815 = 7.48 | 23.19 | 15.27 | +4.33 / +3.17 / +2.31 / -2.03 / -5.76 | none (-0.11) |
| + code test + 96 anchors protected (**as specified**) | 23.09 | 15.72 | +3.00 / +1.58 / +0.54 / -4.76 / -9.31 | **none (-0.44)** |
| as specified + A1 (C1 fused, 0.05/row; conditional) | 23.09 | 9.57 | +9.15 / +7.73 / +6.69 / +1.39 / -3.16 | **3.56** |
| A1 + anchors moved onto kept rows (chase change, conditional) | 23.19 | 9.12 | +10.48 / +9.32 / +8.46 / +4.12 / +0.39 | **4.78** |
| code4 as specified / + A1 | 30.00 | 20.43 / 14.28 | +1.38 ... -21.63 / +7.53 ... -15.48 | 0.53 / 2.67 |
| code8 as specified / + A1 | 18.25 | 13.26 / 7.11 | +2.16 ... -5.80 / +8.31 ... +0.35 | none / 3.11 |

**Row 1 reproduces the inventor.** On the inventor's 12 blocks my recount of the inventor model gives +6.01 at 3.77 and ev* 2.11. The file's figures are +6.1 and 2.18.

**Why the C1 unit is per input element.** cmp32_avx2 is the catalogue primitive dp_stream_compact_vpermd_u32, and its unit is a "run" *scanned*: ms_233 4.262 / 0.2815 ns = 15.14M = r input elements. A twin scan over m links therefore costs m x 0.2815.

**The result holds on both splits.**

| variant | fit10 | held10 |
|---|---:|---:|
| METHOD, net with free events | +7.26 | +7.46 |
| A1, ev* | 3.31 | 3.80 |
| A1 + moved anchors, ev* | 4.68 | 4.85 |

**Per block.** At 3.77, 7 of the 20 blocks are negative under the corrected METHOD (63, 190, 386, 57, 99, 280, 380).

**Event price with P9 applied.**
- The links table per block is 4 B x m = 326-660 KiB, which does not fit the 256 KiB L2.
- 4.45 is literally one L3 MLP hop (rand_hop_mlp_open_l3, i9p:4968).
- 3.77 is P9.3's SIMD full-kernel price, measured on tables that fit L1/L2.
- P9: realised dependent interval-walk steps cost at least 7.9 ns scalar. The SIMD floor is 2.82-2.88 on L1/L2 tables, which is 3.5-6x the hop.
- A break-even of 3.56 ns therefore needs an L3-resident event cheaper than one L3 hop, and 4.78 needs exactly one hop per event. No P9 measurement supports either.

**Direct path.** The hole there is replaced at 170.47 with a bar of 10.58 and no 10 GB/s cap.
- The removed-visit saving is larger: 1.605 + 0.485 x 111.45 / m = 3.64 ns per visit.
- Break-even ev*, reuse-adjusted in parentheses:

  | variant | ev* (reuse-adjusted) |
  |---|---:|
  | as specified | 4.42 (3.47) |
  | + A1 | 8.43 (7.47) |
  | + A1 + moved anchors | 10.74 (9.57) |

- So the only variant that clears the direct bar at the P9 scalar 7.9 needs two conditionals. It also needs RIF to run after the interval_rle edits, which is not modelled. Direct is not the 10 GB/s route: this hole has no cap there.

**Missing charges.**
1. The C1 unit: +3.37 ms.
2. The anchors the file itself specifies: +0.45 ms fixed, plus 22.5% more events (+1.07 ms at 3.77). They are avoidable only by an unpriced chase change.
3. The walked == |Y| abort: about 0.
4. Direct path ordering after the interval_rle edits: not modelled.
5. Already acknowledged but still unpriced:
   - the dictionary grows to about 137 KiB/block with anchors;
   - kept visits lose the cache warming their removed neighbours gave them;
   - construction is wasted on fallback blocks;
   - imperfect long-code dedup in Open (1024-entry hash) removes twins, while my counts assume perfect dedup.

## 4. a0 / a1: STOP confirmed

**Leave-one-out recount** with the inventor's `defs.py` / `defs2.py` on the 8 fresh blocks (`defs_fresh8.jsonl`, `defs2_fresh8.jsonl`):

| rule | phrase starts missed | file | X/m (rows kept per Open row) | repair at 2.85 | repair at L2 hop 1.33 |
|---|---:|---:|---:|---:|---:|
| a0 | 14.1% | 13.1% | 1.107 (file 1.064) | 61.9 ms | 28.9 ms |
| a1 | 57.0% | 54.9% | n/a | 1.86 s | 868 ms |

**Larger pools** (`poolcov.py`, keys from `keydump.py`, never including the target's own). This tests the file's stated gap, "keys learned from all 116 held-out blocks". Pools grow from 7 to 39 other blocks:

| rule | coverage (7 to 39 blocks) | X/m (7 to 39) | repair at 1.33 (7 to 39) |
|---|---|---|---|
| a0 | 0.859 to 0.904 | 1.107 to **1.434** | 28.9 to 14.8 ms |
| a1 | 0.430 to 0.521 | 0.314 to 0.394 | 868 to 425 ms |

**Reading.**
- a0 keeps more rows than Open's m at every pool size, and the excess grows with the pool.
- a1's coverage gains slowly, about +0.05 per doubling of the pool. Its repair stays two orders of magnitude above its 1.47 ms margin, R1's tailored no-bookkeeping 56.2 against 57.67.
- By monotonicity, full coverage requires the target's own S_A keys to be in the pool, so R' contains the tailored R'.
- Excluded on both routes.

## 5. Lemma T: confirmed in scope

**Recount** (`zb_copies_fresh8.jsonl`):
- 99.76% of variant-B phrases have a non-empty copy (the file has 99.79%).
- Copy phrases per Open row: 0.1695, so 4.50M at x1 (the file has 4.58M).

**Price.** The source-time tables are n-sized or links-sized, i.e. at least L2. One event per copy therefore costs at least:

| price per event | basis | total | vs margin 5.15 |
|---:|---|---:|---|
| 1.33 | L2 hop floor | 5.99 ms | excluded |
| 2.85 | P9.3 SIMD | 12.84 ms | excluded |
| 0.67 | L1 hop | 3.02 ms | would not exclude, but L1 tables do not apply |

The margin at the floor is thin: 0.84 ms.

## 6. Lemma L2: confirmed, by magnitude

`l2_cover.py` measures the share of visits where code(x) alone determines (code of next, next(next) - next):
- per code, the information a chase-time rule actually has: 1.5-2.6% of visits (pooled about 2.2%);
- per band, an upper bound that ignores code sharing: 2.5-4.2%;
- `rifc` rigid cover: 0.2-1.9%.

Even if the lookup were free, the saving is at most 0.026 x 26.57M x (1.433 + 1.121) = 1.8 ms. That is far below the 8.05 bar, whether or not the per-visit dominance argument is tight.

## 7. Strongest objection against this check

Successor intervals are monotone within a code class (stability of psi), so a level-sorted BFS frontier could read links as about 256 merged monotone streams rather than as random L3 hops. In that case realised events could fall below 4.45, toward P9.3's 3.77.

Even granting that:
- The METHOD version needs **negative** event cost to clear the bar. No event price rescues it.
- The A1 version as specified needs 3.56 ns or less. The P9.3 full-kernel price is 3.77, measured on L1/L2 tables.
- Only A1 plus moved anchors, with a measured streaming SIMD event of 4.78 ns or less on L3-resident links, clears about one bar. That is three stacked conditions, and at the P9 scalar realisation it falls to 0.5 bar (+4.1).

RIF stays a constant-factor lever that is irrelevant to 10 GB/s: the best case saves 9.3 ms, against the 69.74 the cap needs.

## Replay

Run from `/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits`. Each script takes under 2 minutes and at most 8 blocks.

```
python3 sanity.py 63 248 > sanity.jsonl                                  # openc vs TSV and oracle tour
python3 rifc.py 63 128 190 248 321 386 3 403 > rifc_fresh8.jsonl         # decoder-view RIF, replays, lanes
python3 rifc.py 9 57 99 143 178 206 > rifc_inv_fit6.jsonl
python3 rifc.py 237 280 342 380 413 427 > rifc_inv_held6.jsonl
python3 synth.py > synth.jsonl; python3 synth_repeat.py > synth_repeat.jsonl   # F1 counterexamples + downstream
python3 price_check.py rifc_fresh8.jsonl rifc_inv_fit6.jsonl rifc_inv_held6.jsonl > price_check_all20.txt
python3 l2_cover.py 63 128 190 248 321 386 3 403 > l2_cover.jsonl
INV=../../offset-rule-visits; python3 $INV/defs.py fresh8 63 128 190 248 321 386 3 403 > defs_fresh8.jsonl
python3 $INV/defs2.py 63 128 190 248 321 386 3 403 > defs2_fresh8.jsonl; python3 $INV/zb_copies.py 63 128 190 248 321 386 3 403 > zb_copies_fresh8.jsonl
python3 keydump.py IDS (5 batches of 8, see keydump*.txt) ; python3 poolcov.py 63 128 190 248 321 386 3 403 > poolcov.jsonl
```
