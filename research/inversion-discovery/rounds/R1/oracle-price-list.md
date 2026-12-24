# R1 oracle-price-list: price list of oracle representations (final, 2026-12-24)

Status: COMPLETE (build-free). Verdict: **CONDITIONAL**. Only a *full left-to-right copy parse*, acquired
from the runs alone and consumed by a copy loop, survives the cost-bound stage. Everything that keeps Open's
upstream, every bidirectional (BMS-type) input, and every anchor, cylinder or tour-shaped input is rejected
by arithmetic. Scripts and raw outputs: `rounds/R1/oracle-price-list/` (out/*.jsonl, out/*.md, out/*.txt).
Pins: master 9792490c, cost map 0.5.35 (`CostPlanner(release="0.5.35")`), holes.json e99e340b (map/prices).

## Question
For each representation a new decoder might take as input, we want two quantities.
1. **V**, its value as a FREE oracle: the replaced stage ms minus the charged consumer ms. The typed hole
   valued LZ77 at 96.2 ms net on 10t_direct.
2. **A_max = V - 3% bar**: the most any acquisition may cost and still clear the bar. **A_10** is the same
   quantity measured against the 10 GB/s cap.
The consumer is specified and charged in full: the copy loop by length class, resumes, RLE1, CRC and stores.

## Mechanism (exact): consumers and frames
**Law.** For a representation R whose consumer costs K_R, with K_R including settle:
V(frame) = replaced(frame) - K_R, A_max = bar budget(frame) - K_R, and A_10 = cap(frame) - K_R.
Frames (x1 ms; map/prices.md s2):

| frame (acquisition reads) | pf replaced / budget / cap | direct replaced / budget / cap |
|---|---|---|
| Runs -> Output (no BWT stage kept) | 188.90 / 180.85 / 119.16 | 271.57 / 260.99 / 90.72 |
| ThinQ+Bands -> Output (pass1..seal kept) | 107.65 / 99.60 / 37.91 | 183.78 / 173.20 / 2.94 |
| Links -> Output (pass1..wire kept) | 98.66 / 90.61 / 28.92 | 170.47 / 159.89 / none |
| Tour -> Output (chase kept) | 60.58 / 52.53 / none | 127.83 / 117.25 / none |

**K_class: the copy loop by length class (10T prices from i9-prices.json atlas_primitives).**
- Copy price by phrase length:
  - <= 16 B: word_copy_le16, 0.52 ns.
  - 17-32 B: le32_avx2 0.72 + branch_miss 3.65.
  - 33-64 B: le64_avx2 1.02 + 3.65.
  - > 64 B: the measured long visit, 9.4305 ns (release-prices.json long_visit, 10T; equal to the
    spell_settle long weight per long visit). Add 0.017 ns/B (chunk32) beyond 99.8 B, and 3.12 ns more
    when the source lies beyond L2.
- Independent source gather by distance d (i9 per-core caches), plus a record read of 8 B x 0.006 ns:

  | source distance d | price (ns) | source |
  |---|---:|---|
  | <= 32 KiB | 0.67 | rand_hop_mlp_open_l1 (i9p:4954) |
  | <= 256 KiB | 1.33 | rand_hop_mlp_open_l2 (i9p:4961) |
  | beyond 256 KiB | 4.45 | rand_hop_mlp_open_l3 (i9p:4968) |

- Literal: one le16 store.
- Settle on pf: 0.24 x spell_settle 60.427 + rle1 0.134 + crc 0.025 = 14.66 (fused RLE1+CRC in L1 tiles).
- Settle on direct: rle1 3.628 + crc 12.752 + first touch 41.34 = 57.72.
- Stores are inside the copy-word prices.
- Pessimistic variant: every copy is an L3 gather and every copy pays a mispredict.

**F2: hybrid on Open (partial oracles, "phrase-end ranks").** Open runs pass1..wire unchanged. Backward
copy phrases with length >= LAMBDA are copied; everything else is chased and spelled.
- Saved, per skipped visit (a visit word lying inside a copy group):
  - pf: chase 1.4331 + spell 1.1224, plus 9.4305 if the visit is > 16 B.
  - direct: 1.6051 + 2.0328, plus 9.4305.
- Paid:
  - the copies, priced as K_class;
  - 16.2 ns per copy group: stop-flag scatter 4.45 (Open's anchor-flag mechanism), lane end/restart
    3.65, restart link load 4.45, and spell-side switch 3.65.
- The oracle supplies, per group, the retained rows at the stop and resume times. These are the
  phrase-end ranks.

**Other consumers.**
- Typed-hole consumer (holes.py copies()): z hops at the chase price + z x le64 + n x chunk32.
- k-cylinder walker: n/k steps. Each step costs an L3 MLP gather (tables > 256 KiB) + a k-byte copy +
  0.534 fast-forwards x 3.65 (capped move structure, literature s2.2). It is optimistic: it gets perfect
  lanes for free.
- SLP: memoised first-expansion decoder = the LZ copy loop + g rule visits. A rule visit costs an L2
  gather 1.33 + 0.5 x 3.65 = 3.155 ns.

## Exactness
- **LZ77 (exact linear greedy, census-text ct.lpf).**
  - Sources are the most recent earlier occurrence, found by an SA-interval scan.
  - The first 2,000 copies of every block were verified byte-exactly (overlap semantics): 0 mismatches
    on 233 blocks.
  - The most-recent distance is <= census-text's source distance on every copy.
  - z = 5,824,154 exactly, which equals census-text's whole-corpus total.
- **LZ-End.** Kreft-Navarro greedy, run by backward search on BWT(reverse T) with a sorted list of marked
  phrase-end rows.
  - Two bugs were caught by a brute-force check against the definition on 300 random strings
    (test_lzend.py; now OK).
  - Bug 1: "ends at a mark" is not monotone in l. Extension must run while *any* occurrence ending before
    p exists (a prefix-closed test, done by range-max on SA(R)), keeping the longest marked l.
  - Bug 2: an SA key collision for n < 257.
  - Every copy is verified byte-exactly: 0 bad on 5 blocks.
- **Phi-BMS** (cuts at sa[L-run heads], plus a cut at text 0 when the primary row is no run head: 9
  blocks; Phi stays continuous across it).
  - Byte-exact against T except one explicit byte per F-bucket head: 0 other mismatches on 233 blocks.
- **Lex-parse.** Copies are exact by definition (lcp).
- **Sweep law for bidirectional parses** (bms_sched.py).
  - Statement: f(j) = 1 + #(forward edges with a non-explicit target on j's source chain). Processing each
    byte in sweep f(j), in text order, is exact.
  - The first statement (all forward edges) was wrong. The fixed-point assert caught it and it was
    corrected; the assert now holds on all 12 blocks.
  - Chains are acyclic because rank strictly decreases along src.
- **Phrase-level dependency DAG** (bms_dag.py, iterative Tarjan): one giant SCC.
  - Lex: 81-86% of phrases and 92-93% of bytes.
  - Phi: ~100%.
  - So no phrase-level topological decode order exists.
- **Left-to-right resolution** (bms_resolve.py). r(j) is the first earlier or explicit element of j's
  chain, and T[r(j)] == T[j] was asserted on all bytes of 12 blocks.
- **Settle and malformed input (RLE1 seams, CRC, primary, periodicity).**
  - The settle runs over the pre-RLE1 T stream exactly as in Open. RLE1 seams cross phrase boundaries
    freely, and CRC, RLE1 overrun and CRC-mismatch exits are unchanged.
  - A bad origPtr is checked before acquisition.
  - None of the 233 blocks is periodic (captures are single-cycle). A copy decoder handles T = u^k as one
    self-overlapping copy. In F2, Open's existing periodic handling and fallback remain.
  - F1 on direct keeps T in a block buffer, then runs separate RLE1+CRC passes; these are the priced
    direct stages.
  - F2 on direct: Open spells into the post-RLE1 destination. Copies touching one of the 4,710
    LZ-cut-split RLE1 patterns must be chased instead. This is labelled and negligible.

## Counts (exact x1 = all 233 Open blocks unless marked)
- Totals: n 209,697,662; r 15,141,602; m 26,567,581 (n, r, m equal the cost map).
  - LZ77 z 5,824,154: **n/z = 36.0, not the 42.5** the BRIEF used.
  - lex v 5,754,608; Phi phrases 15,141,611; long visits (> 16 B) 1,708,133.
- LZ77 copies by length class (<= 16 / 17-32 / 33-64 / > 64): 82.3 / 3.2 / 4.2 / 10.0% of phrases.
  - Source class shares L1 / L2 / L3: 54.1 / 34.6 / 11.3%.
  - K_class copies = 19.43 ms, i.e. 3.34 ns per phrase or 0.093 ns/B (out/f1_lz77_breakdown.txt).
- 12-block sample (fit 47, 120, 194, 85, 5, 41; held-out 359, 367, 305, 321, 399, 387):
  - LZ77 with a trailing byte: z77c = 0.767 z.
  - LZ-End (5 blocks: 47, 5, 41, 387, 359): z_end = 136,118 = 1.135 z77c = 0.875 z_fact.
- Cylinders: pieces P_k of psi^k labelled by the next k bytes (P_1 = r exactly):

  | k | 1 | 4 | 8 | 16 | 32 | 64 |
  |---|---:|---:|---:|---:|---:|---:|
  | P_k / n | 0.0722 | 0.1088 | 0.1422 | 0.1957 | 0.2776 | 0.3958 |

- Bidirectional parses, 12 blocks:

  | parse | exact sweeps | sub-phrases | resolved one-pass pieces |
  |---|---|---:|---:|
  | lex | 221-826 | 0.971 n | 2.32 z |
  | Phi | 30,680-64,276 | 0.996 n | 3.30 z |

  Resolution is per-byte chain following: up to 1,329 (lex) and 128,328 (Phi) vectorised rounds.

## Charged budget: THE PRICE LIST (x1 ms; pf = 10t_par_fused, di = 10t_direct)
| # | representation (units) | consumer K / frame | V pf | A_max pf (per unit) | A_10 pf | V di | A_max di | cost-bound verdict |
|---|---|---|---:|---:|---:|---:|---:|---|
| 1 | LZ77 factorisation (z 5.82M) | K_class 34.09 (di 77.15), Runs->Output | 154.81 | **146.76** (25.2 ns/phrase, **9.69 ns/run**) | **85.07** (5.62 ns/run) | 194.42 | 183.84 | CONDITIONAL: only if acquired from runs alone |
| 1p | same, pessimistic consumer | K 70.00 (di 113.05) | 118.90 | 110.85 (7.32 ns/run) | 49.16 | 158.52 | 147.94 | |
| 1b | same, ThinQ+Bands -> Output | pass1..seal kept | 73.56 | 65.51 (11.2 ns/phrase) | 3.82 | 106.63 | 96.05 | 10 GB/s only if acquisition <= 3.8 ms |
| 1c | same, Links -> Output (= F2 LAMBDA 1) | pass1..wire kept | 64.57 | 56.52 (9.7 ns/phrase) | -5.17 | 93.32 | 82.74 (14.2 ns) | never 10 GB/s, even free |
| 1d | same, Tour -> Output (post-chase parse) | chase kept | 26.49 | 18.44 (3.2 ns/phrase) | none | 50.68 | 40.10 | STOP |
| 2 | LZ77 with trailing byte (0.767 z) | K 31.50 (12-sample delta) | 157.40 | 149.35 (9.86 ns/run) | 87.66 | 197.02 | 186.44 | best LZ form; = row 1 class |
| 3 | LZ-End (0.875 z = 1.135 z77c) | K 34.53 (5-sample delta) | 154.37 | 146.32 | 84.63 | 193.97 | 183.39 | dominated by row 2 (-3.0 ms) |
| 4 | typed-hole LZ77, holes.py consumer | z = n/42.5 / **true z** | 68.33 / **66.15** | 60.28 / **58.09** (9.97 ns/phr) | | 96.24 / **93.90** | 85.66 / **83.32** (14.3 ns/phr) | BRIEF's 85.7 corrects to 83.3 |
| 5 | phrase-end ranks (F2, LAMBDA = 2 / 8 / 64 / 256) | Open frame, copy groups | 61.97 / 27.85 / 23.87 / 16.29 | 53.92 / 19.79 / 15.82 / 8.24 (373 / 27 / 34 / 38 ns per group) | < 0 at every LAMBDA | 90.54 / 42.80 / 35.24 / 23.51 | 79.96 / 32.22 / 24.66 / 12.93 | STOP unless <= 24-40 ns/group incl. sources |
| 6 | lex-parse (v 5.75M) as given | exact sweeps; DAG one SCC | -470.9 | < 0 | < 0 | -431.3 | < 0 | STOP |
| 6r | lex resolved one-pass (2.32 z) | resolution free | 128.21 | 120.16 | 58.47 | 167.82 | 157.24 | dominated by row 1; resolution per-byte |
| 6h | lex, Open-fallback hybrid (F2 best) | backward copied | 15.69 | 7.64 | < 0 | 31.40 | 20.82 | STOP |
| 7 | Phi-BMS (r phrases) as given | exact sweeps; DAG one SCC | -495.9 | < 0 | < 0 | -456.3 | < 0 | STOP |
| 7r | Phi resolved one-pass (3.30 z) | resolution free | 113.33 | 105.28 | 43.59 | 152.95 | 142.37 | dominated; resolution per-byte |
| 7h | Phi, Open-fallback hybrid (F2 best) | LAMBDA 32 / 24 | 11.65 | 3.60 | < 0 | 18.74 | 8.16 | STOP |
| 8 | SA samples at run heads (+tails) (r or 2r) | = Phi coordinates in row order | <= 13.29 | <= 5.23 | < 0 | <= 17.86 | <= 7.28 | STOP: text-order sort alone >= 72.4 (scatter) / 87.8 (radix); as toeholds <= anchors |
| 9 | tour of retained rows as word codes (m) | spell unchanged | 47.06 | 39.01 (from Bands); 120.27 (from Runs) | from Runs 58.58; from Bands/Links none | 55.96 | 45.38; 133.16 | from Runs only; never 10 GB/s from Bands/Links |
| 9b | tour as row ids only | + link gather per visit | -10.33 .. 19.64 | <= 11.6 | | -5.76 .. 24.21 | | STOP |
| 10 | band itineraries (m codes) | = row 9 (Open's 16-bit codes are the band/word identity) | 47.06 | 39.01 | none | 55.96 | 45.38 | as row 9; compressed itineraries are rows 1/12 |
| 11 | cylinder tables, depth k = 8 / 16 / 32 / 64 | k-step walker (optimistic) | -7.13 / 83.56 / 127.59 / 149.93 | -15.18 / 75.51 / 119.54 / 141.88 (<= 2.07 ns/piece) | 13.82 / 57.85 / 80.19 (k >= 16) | 32.49 / 123.17 / 167.20 / 189.54 | 21.91 / 112.59 / 156.62 / 178.96 | STOP: table write floor 12.2 / 22.3 / 47.5 / 112.9 leaves <= 1.3 ns/piece |
| 12 | SLP of size g | copy loop + 3.155 ns/rule | <= 154.81 - 3.155 g | 146.76 - 3.155 g: 128.38 at g = z, 91.63 at 3z; break-even g = 46.5M = 7.99 z = 0.222 n | g <= 27.0M = 4.6 z | | g <= 58.3M | dominated by row 1 (g >= z); BWT-derived RLSLP 0.274 n: A_max -34.5, dead even free |
| 13 | anchors: time of every k-th retained row | Open lanes (already 8, pseudo-random anchors) | <= 13.29 (chase 1.433 to the 10T floor 0.933) | <= 5.23 | < 0 | <= 17.86 | <= 7.28 | STOP |

### Rejection rules at the cost-bound stage
1. Any mechanism that keeps Open's pass1..wire has a ceiling of chase + spell row weight: 84.0 ms pf,
   112.8 di. Every oracle in that frame is <= 67.2 pf even when free (LZ77 with byte), and none reaches
   10 GB/s (A_10 <= -2.6).
2. A partial copy oracle (LAMBDA >= 4) is worth <= 32.6 pf. It must cost <= 24-40 ns per copy group,
   counting sources and lengths. In repetitive regions Open's long visits are already copies.
3. BMS-type inputs (lex-parse, Phi-BMS, SA samples at run heads/tails) have no cheap exact consumer.
   Their only exact cheap use is the Open fallback, worth <= 15.7 pf.
4. Anchors or lane starts are worth <= 13.3 pf. Cylinder tables leave <= 2.1 ns per piece.
   Tour-shaped inputs are worth <= 47.1 pf and never reach 10 GB/s from Bands or Links.
5. The only open class is a full left-to-right copy parse (LZ77 / LZ77-byte / LZ-End / SLP with
   g <= 8 z) acquired from the runs + primary alone. It needs <= 146.8 ms pf, which is 9.7 ns/run
   (7.3 ns/run with the pessimistic consumer) and 25 ns/phrase. For 10 GB/s it needs <= 85.1 ms,
   i.e. 5.6 ns/run.
   - Calibration: one dependent L3 hop per run (21.27 ns 10T) is over budget by 2.2x.
   - One MLP L3 gather + one mispredict per run (122.6 ms) clears the bar but not 10 GB/s.
   - Every published RLBWT -> LZ77 route is a Theta(n) LF/Phi traversal (literature s2.3).

## Verdict
**CONDITIONAL.** Row 1 survives only on the condition stated in rejection rule 5. Every other row is a
cost-bound STOP, and the table is ready to reject mechanisms.

Corrections to prior constants:
- z is n/36.0 (5,824,154), not n/42.5.
- The typed-hole LZ77 value is 66.15 ms pf / 93.90 ms direct. The BRIEF's "phrase-end ranks < 85.7 ms"
  becomes < 83.3 ms direct (14.3 ns/phrase) and < 58.1 ms pf (10.0 ns/phrase).
- A free LZ77 oracle in Open's frame cannot reach 10 GB/s (A_10 = -5.17).

**Single most informative next step:** the visit-lower-bound lane should take row 1 as its target. Prove,
or refute with a constructor, that emitting the source *time* of Theta(z) copy phrases from the run list
needs Omega(m) dependent probes or row->time scatters. Equivalently, exhibit an acquisition of a full
left-to-right parse at <= 9.7 ns/run without traversing the retained rows. Everything else in this list
can already be rejected by arithmetic.

## Replay (build-free; ~12 min single core in total)
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/oracle-price-list
./run_all233.sh                                   # census.py on all 233 blocks -> out/all233.jsonl (~5 min)
python3 census.py 47 120 194 85 5 41 359 367 305 321 399 387   # 12-block sample -> out/census.jsonl
python3 price.py out/all233.jsonl                 # -> out/price_all233.{json,md}  (rows 1, 4-11, 13)
python3 test_lzend.py && python3 lzend.py 47 5 41 387 359      # LZ-End (+ brute-force check) -> out/lzend.jsonl
python3 lz77c.py 47 120 194 85 5 41 359 367 305 321 399 387    # LZ77 with trailing byte -> out/lz77c.jsonl
python3 bms_sched.py 47 120 194 85 5 41 359 367 305 321 399 387 # exact sweep law -> out/bms_sched.jsonl
python3 bms_resolve.py 47 120 194 85 5 41 359 367 305 321 399 387 # one-pass resolution -> out/bms_resolve.jsonl
python3 bms_dag.py 47 41                          # phrase-level SCCs -> out/bms_dag.jsonl
python3 price2.py                                 # -> out/price_extra.{json,md} (rows 2, 3, 6, 7, 12; 10 GB/s caps)
```
Frame-ladder arithmetic: out/frame_ladder.txt. Class breakdown and pessimistic consumer:
out/f1_lz77_breakdown.txt. Delete out/*.jsonl before re-running, because the scripts append.
