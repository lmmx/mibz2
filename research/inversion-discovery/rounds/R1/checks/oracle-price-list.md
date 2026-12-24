# Adversarial check: R1 oracle-price-list (checker, final, 2026-12-24)

Status: COMPLETE (build-free). **Result: not refuted. CONDITIONAL is confirmed, but the allowance is
narrower than claimed.** Row 1's exactness holds. All decisive counts reproduce exactly on all 233 blocks
from an independent implementation. The arithmetic reproduces to the cent. The consumer under-charges
by about 13 ms pf (range 4-20), so the acquisition allowance is 133.7 ms pf (8.83 ns/run), not 146.76,
and the 10 GB/s allowance is 72.0 ms (4.76 ns/run), not 85.07. On direct, 10 GB/s is out of reach even
with a free parse. There is also one exactness counterexample, confined to STOP rows 7/8, and two
acquisition conditions are missing from rejection rule 5.

Checker scripts and raw outputs live in `rounds/R1/checks/oracle-price-list/` (out/*.json, *.jsonl,
lz77_bNNN.npz). Pins: master 9792490c, cost map 0.5.35, holes.json e99e340b (as in the candidate);
candidate file as of 16:23.

## 1. Exactness

### Row 1 holds
**Independent LZ77 recount.** `lz77_indep.py` uses the capture T only: no sa, lcp or isa, and none of the
census-text code. It builds a bigram index, filters candidates character by character, then takes a
vectorised lcp of the survivors, choosing the most recent source.
- It matches brute force on 3,000 random strings (n <= 40, sigma <= 3) and on 14 periodic or repetitive
  strings (n 600-900).
- On **all 233 blocks** it matches the candidate's all233.jsonl on every block, with 0 mismatching blocks:
  - z = 5,824,154;
  - literals 20,533;
  - the full 4x3 length x distance histogram;
  - long-excess bytes 122,736,776.
- **Every copy of every block decodes byte-exactly.** The candidate checked only the first 2,000 copies
  per block.

**End to end.** `endtoend.py` takes the records alone (literal bytes plus distance/length copies) and
runs copy decode, then bzip2 RLE1, then CRC-32. On blocks 1, 270 and 359 the result equals the stored
block CRC. 10-18 RLE1 patterns per block straddle a phrase cut, and the stream settle carries them.

**Small exhaustive tests:**
- ct.lpf + ct.greedy + census.most_recent_source against brute force, on every binary string n 2..12 and
  every ternary string n 2..8 (18,025 strings, periodic included): 0 errors.
- lzend.lzend against brute-force greedy LZ-End, on every binary n 1..12 and ternary n 1..8 (18,030):
  0 errors.
- bms_sched.schedule (its sweep-law asserts) and the bms_resolve resolution, on every primitive binary
  n 2..11 and ternary n 2..7 (7,232 strings, lex and Phi): 0 failures.

**Walk semantics.** Tested on every (L, p) for binary n 1..11 and ternary n 1..7: 62,286 inputs, against
blocks.plain_inverse. The LZ77 copy decode, RLE1 expansion and CRC equal the reference on every input.

### Counterexample: the Phi lemma on periodic blocks (rows 7/8 only)
**Example.** Take T = 0101 with rotation ties broken by index. This is the repository's reference
convention (bulk-operation-synthesis/blocks.py:50 `bwt_last_and_orig`). Then sa = [0,2,1,3] and
L = 1100. The cuts are {0,1}. The phrase at 1 copies from Phi(1) = 2, which reconstructs T[2] and T[3]
wrongly.

**Extent:**
- 183 of 293 small periodic strings fail under the index order. All 17,732 primitive strings pass.
- Over all tie orders (`tests_periodic.py`, 89 periodic strings), none makes the decoder's stable LF
  equal isa[sa-1]. The copy index would have to be invariant under a k-cycle, which no linear order is.
- Phi-BMS is exact under every tie order for only 29 of the 89.

**Consequence.** Phi-BMS and SA-sample mechanisms depend on an encoder tie order that the decoder
cannot see from (L, p). They must detect periodic blocks and route them to the fallback, and that
routing must be charged. The candidate's "0 mismatches on 233 blocks" covers single-cycle captures
only. Row 1 is unaffected, because it is a parse of the walk output and T = u^k is a single
self-overlapping copy.

### Missing acquisition condition: walk semantics
Of the 62,286 small (L, p) inputs above, 55,049 have a multi-cycle psi. In 38,112 of them, p's cycle
length does not divide n, so today's decoder outputs u^inf truncated to n.
- **Why it binds.** A crafted stream whose CRC is computed over that output decodes successfully today.
  An acquisition that assumes "L is the BWT of a primitive text" can therefore change accepted output.
- **Why a fallback is not enough.** Falling back to Open on CRC mismatch does not repair this, because a
  crafted CRC can match the wrong parse.
- **Required condition.** The acquisition must be exact on every (L, p), or certify that psi is a single
  cycle from the runs, and pay for that certification out of A.

## 2. Recount: decisive counts (exact x1, 233 blocks, independent)

| count | checker | candidate |
|---|---|---|
| z | 5,824,154 | 5,824,154 |
| n/z | 36.005 | 36.0 |
| z/r | 0.3846 | |
| copies by length class <= 16 / 17-32 / 33-64 / > 64 B | 82.34 / 3.15 / 4.19 / 9.97 % | same |
| source distance classes <= 32K / <= 256K / beyond | 54.06 / 34.65 / 11.30 % | same |
| K_class copies | 19.422 ms | 19.43 |
| r | 15,141,602 | 15,141,602 |
| m | 26,567,581 | 26,567,581 |

**Bytes by class.** Phrases > 64 B (mean 306 B) carry 84.8% of the bytes. Phrases <= 16 B carry 8.0%.
71.5% of all phrases are <= 4 B (4,165,720 phrases, 11.86M B). Most phrase sources an acquisition must
supply are therefore for tiny fragments between long copies.

**Hazards the candidate did not count:**
- 4,863 overlapping copies (d < l, 15,292 B), all but 8 with d < 16, so they need a pattern fill;
- 168,788 copies with d < 16;
- 416,484 with d < 64;
- 1,096,672 with d < 1024.

**Origin of the BRIEF's 42.5 B/phrase.** It came from 12 raw 900,000-byte corpus pieces
(holes-wt `results/links-copy-parse.txt`), not from the 233 Open blocks. The candidate's correction to
n/36.0, and the typed-hole figure of 83.32 ms direct, are confirmed.

## 3. Charging: what the consumer omits
The candidate's K_class is reproduced exactly: copies 19.422 + literals 0.011 + settle 14.661 = 34.09 pf,
and 77.15 direct. The table below lists the omissions in ms x1 pf (`corrections.py`).

| omitted or optimistic item | central | low | high | basis |
|---|---:|---:|---:|---|
| settle at the measured primitive `settle_l1_byte` 0.095 ns/B (i9p:5220) instead of the 0.24 x spell_settle model split (0.069 ns/B, a floor) | 5.42 | 0 | 5.42 | prices.md s3-s4 |
| T-buffer cache window (the last 32 KiB "L1" / 256 KiB "L2" are the whole caches, shared with records, tiles and output); class shift at 16K/128K (range 24K/192K to 8K/64K) | 2.44 | 0.98 | 4.92 | windows.py over all 233 parses |
| branch tree beyond the charged one mispredict per > 16 B phrase (gshare and bimodal replay of the record stream, 3.65 ns, i9p:5146) | 1.83 | 1.36 | 2.84 | branch_sim(.py), all 233 blocks; a proxy, not a measurement |
| store-forwarding stalls on sources inside the last 64 B (ESTIMATE ~3 ns each; range d < 16 to d < 1024) | 1.25 | 0.51 | 3.29 | counts above; no sheet primitive |
| T block buffer (900 KB/block) dirty writeback L1 -> L2 -> L3, n bytes, which Open's L1-tile spell does not have (ESTIMATE 0.01 ns/B; 0.005 to chunk32 0.017) | 2.10 | 1.05 | 3.57 | no sheet primitive |
| pattern fills for d < l (repeat_ssse3 0.0251/B + 1 mispredict) | 0.02 | 0.02 | 0.02 | prices.md s5 |
| **total** | **13.06** | **3.91** | **20.04** | |

Other charging points:
- **Direct-route settle is mislabeled.** The text says "F1 on direct keeps T in a block buffer, then runs
  separate RLE1+CRC passes; these are the priced direct stages". Open's direct rle1 stage (0.0173 ns/B,
  3.63 ms) is an in-place fix-up, not a pass over a block buffer. Truly separate passes cost
  rle1_unfused_byte 0.25 + crc_unfused_byte 0.0608 ns/B (i9p:5227, 5234), i.e. 52.4 + 12.75 ms. Only an
  L1-tile fused settle on direct (14.66-20.08 + first touch 41.34) keeps the candidate's direct numbers
  roughly intact.
- **Text order is a hidden acquisition cost.** The consumer needs records in text order. An acquisition
  that discovers phrases in row or run order pays at least 25.9 ms (scatter, z x 4.45) or 33.8 ms (radix,
  2 x z x 2.9), out of A.
- **Composition overlap.** With the cost map's overlap haircut (plan.py:51, alpha 0.1641) applied to the
  bar test, A_max falls by a further 1.58 ms. holes.py does not apply it, so this is labelled optional.
- **Stale stage prices.** The replaced stage prices are stale: shipped V6b, BM8 and P6/T5 postdate them.
  The likely effect is a smaller replaced ms and therefore a smaller A. It is unquantified build-free and
  is a BRIEF-level caveat.

## 4. Recomputed value and allowance (x1 ms; `out/corrections.json`)

| quantity | candidate | checker central | range |
|---|---:|---:|---:|
| K pf | 34.09 | 47.15 | 38.0 - 54.1 |
| V pf | 154.81 | 141.75 | 134.8 - 150.9 |
| **A_max pf** | **146.76** | **133.70** | 126.7 - 142.8 |
| A_max per maximal run / per MTF record / per phrase | 9.69 / 8.99 / 25.2 ns | **8.83 / 8.19 / 22.96 ns** | 8.37 - 9.43 per run |
| **A_10 pf** (cap 119.16) | **85.07 (5.62 ns/run)** | **72.01 (4.76 ns/run)** | 65.0 - 81.2 |
| A_max pf with the overlap haircut (labelled) | | 132.12 | 125.1 - 141.3 |
| A_max di, fused L1-tile settle | 183.84 | 172.50 | 165.5 - 181.6 |
| **A_10 di**, fused settle | **13.57** | **2.23** | **-4.76 - 11.37** |
| A_10 di, separate RLE1+CRC passes as the text describes | | -42.87 | -49.9 to -39.1 |
| pessimistic consumer (all L3 + mispredict per copy) A_max pf / A_10 pf | 110.85 / 49.16 | 102.06 / 40.37 | |

The candidate's calibration still holds. One MLP L3 gather plus one mispredict per run (122.6 ms) clears
the corrected bar, by 11 ms instead of 24, and misses 10 GB/s.

## 5. Scope and criterion inconsistencies in the verdict
The verdict says "every other row is a cost-bound STOP". That is true only against the 10 GB/s cap,
not against the 3% bar that row 1's headline uses.

Rows with a positive bar allowance:

| row | A_max pf |
|---|---:|
| 1b ThinQ+Bands (A_10 3.8) | 65.5 |
| 1c Links | 56.5 |
| 5, LAMBDA 2 (373 ns/group) | 53.9 |
| 9 from Bands | 39.0 |
| 9 from Runs | 120.3 |
| 11, k >= 16 | 75-142 |

Two of these also have a positive 10 GB/s allowance:
- **Row 9 from Runs has A_10 = 58.58.** The candidate's own cell says "from Runs only", which contradicts
  "every other row is STOP".
- **Row 11 at k >= 16 has A_10 > 0.** It is a judgment STOP ("<= 1.3-1.4 ns/piece after the table-write
  floor"), not an arithmetic one.

The checkpoint should state, for each row, STOP-for-bar and STOP-for-10-GB/s separately.

## 6. Refinement: "best LZ form" (row 2) is dominated
The candidate does not price LZSS-lambda: copies of at least lambda bytes, with shorter phrases emitted
as literal runs. At the candidate's prices, plus one type-branch mispredict per literal run, its copy
loop beats LZ77-with-byte:

| form | lambda | records | literal bytes | copy loop | A_max pf |
|---|---:|---:|---:|---:|---:|
| LZ77-with-byte (row 2) | | | | | 149.35 |
| LZSS | 4 | 3.45M | 8.69M | 17.96 ms | 148.23 |
| LZSS | 8 | 1.98M (1.26M copies + 0.73M runs) | 14.03M (6.7% n) | 14.01 ms | 152.17 (76.7 ns/record) |

LZSS changes the acquisition target: far fewer sources, but explicit bytes that still need their ranks.
It belongs in the price list.

## 7. Conditions to add to rejection rule 5
1. The allowance is 133.7 ms pf (8.8 ns/run) for the bar and 72.0 ms (4.8 ns/run) for 10 GB/s. That
   includes putting the records into text order and choosing near sources; arbitrary sources cost about
   32-36 ms more.
2. The acquisition must be exact on every (L, p), including a multi-cycle psi, or pay for a single-cycle
   certification.
3. Direct-route 10 GB/s needs an acquisition of at most about 2 ms. On direct it is effectively dead.
4. SA-sample and Phi rows must route periodic blocks to the fallback.

## Verdict
**CONDITIONAL, confirmed and narrowed.** No exactness counterexample exists for row 1, and every count
and price recomputes. The only open class is still a full left-to-right copy parse acquired from runs +
primary alone. Its allowance is about 9% smaller (A_max 133.7 ms pf, 8.83 ns/run) and its 10 GB/s
allowance about 15% smaller (72.0 ms, 4.76 ns/run). On direct, 10 GB/s is out of reach even for a free
parse. The STOP list is right against 10 GB/s, but the wording mixes criteria, and row 9 from Runs is
open under both.

## Replay (build-free, about 8 min single core)
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/checks/oracle-price-list
rm -f out/lz77_indep.jsonl out/branch_sim.jsonl out/endtoend.jsonl
python3 lz77_indep.py $(cat out/all.ids)          # independent LZ77, all 233 (~4 min) -> out/lz77_indep.jsonl, out/lz77_bNNN.npz
python3 compare_all.py                            # vs the candidate's all233.jsonl -> out/compare_all.json
python3 tests_small.py                            # A/B/C exhaustive (ct.lpf, Phi lemma, walk semantics) -> out/tests_small.json
python3 tests_parses.py                           # LZ-End, sweep law, resolution -> out/tests_parses.json
python3 tests_periodic.py                         # all tie orders on periodic strings -> out/tests_periodic.json
python3 windows.py                                # cache-window sensitivity + LZSS-lambda -> out/windows.json
python3 branch_sim.py $(cat out/all.ids)          # branch proxy (guard d<width) -> out/branch_sim.jsonl
python3 branch_totals.py                          # totals + exact-guard (d<l) re-run -> out/branch_sim_{totals,guard_overlap}.json
python3 endtoend.py 1 270 359                     # records -> T -> RLE1 -> CRC == stored CRC
python3 corrections.py                            # corrected K, V, A_max, A_10, LZSS -> out/corrections.json
```
(branch_totals.py reproduces both totals files byte-identically to the in-session values.) The 233
`out/lz77_bNNN.npz` parses (31 MB) are regenerable by lz77_indep.py (about 4 min); leave them out of a
checkpoint bundle if size matters. Every other output is under 0.1 MB.
