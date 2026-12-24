# R1 check / group-motion-lcp — independent adversarial check

Status: FINAL 2026-12-24. Build-free (Python 3 + numpy on the captures; no cargo, no corpus or capture rebuild).
Checked: `rounds/R1/group-motion-lcp.md` (FINAL, CONDITIONAL for V5-D direct under A1) and its scripts.
Checker files: `rounds/R1/checks/group-motion-lcp-check/` (replay at the end).

**Verdict of the check:**
- Exactness: **CONFIRMED** for V5-D under A1. An executable D-space implementation reproduces T on all 233
  captured blocks and in 57,805 exhaustive small-block runs. Two law statements are false beyond the group
  depth, and the mechanism has one specification gap; neither breaks V5-D.
- Counts: **CONFIRMED**. The parse counts are identical on 233/233 blocks. The candidate's D-space work model is
  slightly conservative.
- Charging: **margin mostly consumed**. Uncharged pre-pass control work (1.27 ms) and the direct-route RLE1
  screen (0.46 ms) bring the decisive direct line from +1.81 to **+0.63 ms over the bar**.
  - The fit half is -0.06 ms; the >= 128 B line is +0.10 ms.
  - The whole A1 parse would have about 17 ns per group.
- Corrected verdict: **STOP** on pf (confirmed, -1.22 ms). Direct is **CONDITIONAL only nominally; treat it as
  STOP** (see the end).

## Question
Try to refute V5-D (group-aligned COPY links with D-space piece motion):
1. Exactness: find counterexamples, or confirm the proof, on small exhaustive blocks (every origPtr, periodic
   blocks, RLE1) and on real blocks.
2. Charging: list the operations the mechanism needs from runs + primary that the candidate did not charge.
   Recompute the decisive counts independently on at least 3 captured blocks. Re-price the saving against the
   right budget (Links -> Output, bar 8.05 pf / 10.58 direct).

## Method (all independent of the candidate's code)
- `openmirror.py` is a decoder-legal mirror of Open, built from (L, p, LIMIT) only:
  - retained set R, arena, right-end elimination, seal (bands), and the links = Q o tau;
  - adapted from map/open-structure/verify.py.
  - Its tour reproduces T (t_mirror.py on blocks 1, 47 and 218).
- `v5d.py`, part 1: an own A1 parse.
  - Own code throughout: LPF (stack PSV/NSV plus range-min), greedy LZ77, LCP-group bounds, and the candidate's
    selection rule.
  - The rigid prefix sp of a pair is computed **explicitly** from isa differences, not by the brk formula.
- `v5d.py`, part 2: the V5-D mechanism, executed in D-space.
  - Pieces of located members move by head-link plus tail-link reads.
  - Certification uses the band-start bitmap on (d_h, d_t] and the link difference.
  - Failed pieces split by bitmap, or by bisection on member links.
  - Members are located at their A1 level f_i, at d_{i-1} + (x_i - x_{i-1}).
  - The leader fills the dictionary; y_last links are read at the phrase end.
  - Then link[y_first] := COPY(e), and the main chase runs from the mark.
  - Checks: tracked D-ranks against the oracle at every pre-pass step, and output == T.
  - Every link read, piece-step, split event and bookkeeping event is counted.
- `small.py` enumerates every string over 2 or 3 letters up to a length bound, so it covers every rotation and
  hence every origPtr.
  - It checks the laws explicitly and runs the full mechanism with LIMIT 1/2/3/16, so thick runs and a
    thick-run primary occur.
- `price.py` and `halves.py` re-price with the candidate's own prices (map/prices.md section 4) plus labelled
  additions.

## 1. Exactness

**V5-D is exact under A1 (CONFIRMED).**
- Real blocks:
  - >= 64 B: output == T on 233/233 blocks (209,697,662 bytes). The tracked D-ranks equal the oracle at every
    pre-pass step.
  - >= 128 B: the same, 233/233.
  - The exact band structure of every block is used, so the "Not replayed" certification lemma is now
    replayed on Open's real bands.
- Small blocks: 57,805 mechanism runs, all output == T, with 0 tracking mismatches.
  - Binary n <= 12, L0 2: 5,723 runs.
  - Binary n <= 14, L0 3, LIMIT 1/2/3/16: 30,334 runs.
  - Ternary n <= 9, L0 2: 21,748 runs.
  - Exercised cases: leader at the root (time 0, f0 = 0) in 11,837 runs; single-visit members (y_first =
    y_last) in 31,701; a thick-run primary in 7,552.

**Laws.** Within the group depth there are 0 violations over all suites, for each of:
- G1: 2.58M intervals.
- G3 and G6: every maximal LCP interval and level < l.
- G4 for J <= lcp.
- brk <= lcp+1.
- G7 at levels 1..l-1, apart from the stated primary-row exception (which occurs only through wrap-around rows).

**Counterexample D1: G4 and G7 are false as stated at level lcp+1.**
- Ternary n <= 9 has 4,340 pairs where the two rows stay adjacent at level lcp+1 although psi^(lcp+1)(x+1) is a
  head.
- Smallest case, T = aabc, pair (0,1): lcp = 1 and brk = 2, but the rows are adjacent until level 3. At level 2
  the rows (2,3) lie in different L-runs.
- Cause: at level lcp the rows sit at a bucket boundary, and L's last 'a' directly precedes its first 'b'.
  This is impossible over a binary alphabet, where L would have to be sorted.
- The "iff" therefore holds only for J <= lcp. V5-D is unaffected, because sp = min(brk, l) with l <= lcp, and
  the explicit sp equals greedy4's on every block.

**Specification gap D2 (exactness-relevant).**
- The mechanism text certifies a piece only "to the next retained level". At the phrase end it does not say
  how each member's y_last is found.
- If y_last is set from the head's word length without a band test, the output is wrong. My first
  implementation did this and produced 899,995 bytes instead of 899,931 on block 1. The failing case was a
  member located at the final level whose band, and so word length, differed from the head's: its true y_last
  was 14 bytes earlier.
- Fix: apply the band test at the final level too, which costs no extra test. v5d.py does this and is exact.

**Primary row.**
- p is at time 0, so no taken member's strand meets it at a level >= 1.
- It can enter a piece's D-interval only through untaken wrap-around rows. There the band test splits the piece
  correctly; this is exercised on thick-run primaries.

**Periodic blocks.**
- 452 periodic strings x LIMITs: all caught by Open's own guards. Either taken != m, or (220 + 219 + 460 cases)
  taken == m but the spelled length is short, with self_close > 0.
- With COPY the count guard must become taken + skipped == m. A COPY in another psi cycle can never make it pass
  falsely, because each member's y_first is never skipped.

**RLE1 and CRC.**
- pf: COPY writes pre-RLE1 T, the settle (RLE1 + CRC) is unchanged, and exactness follows from output == T.
- Direct: `edited_length` (src/open/interval_rle.rs:387) reads the links (`edges`) and edits the shared
  dictionary in place. This creates two obligations:
  - COPY rewrites must be invisible to it (a side table, or ordering);
  - the copies must be screened for quartets and for the resync at the copy start.
  The candidate leaves this uncharged; it is priced below as (d).

## 2. Counts recomputed (independent code, 233 blocks; candidate values in parentheses)

**Parse (A1).** All 13 greedy4 keys are identical on every block, at >= 64 B and at >= 128 B. At >= 64 B:

| key | value |
|---|---:|
| kept non-leaders | 140,746 |
| visits V | 4,953,858 |
| rigid visits | 4,577,826 |
| chase_sv | 4,437,080 |
| spell_sv | 4,813,112 |
| long_sv | 286,164 |
| non-leader bytes | 36,282,882 |
| ps_multi | 1,451,034 |
| splits | 101,591 |
| leaders | 36,642 |
| leader bytes | 9,521,069 |
| leader visits | 1,536,960 |
| sum of f0 | 750,943 |

V2's decisive count, recomputed on blocks 1, 47, 120, 218, 291 and 399: 13,699 phrases, 10,850 groups and 9,255
groups serving one phrase (share 0.853). All are identical to gm.py, so V2 STOP stands.

**D-space work (executed mechanism), >= 64 B, 233 blocks:**

| quantity | simulated | candidate model |
|---|---:|---:|
| piece-steps (tail reads) | 1,452,628 | 1,451,034 |
| pair splits | 101,810 (52 spurious, 0 lost visits) | 101,591 |
| split events (one mispredict each) | 53,082 (band 5,800 + link difference 47,282) | 101,591 |
| split link reads | 99,403 | 203,182 |
| all link reads saved | 2,654,887 | 2,428,088 (model double-charges the tail's last read) |
| spells saved | 4,813,112, with the leader's copy extended over its y_last overhang (430,051 B) | 4,813,112 |
| leader dictionary bytes | 9,200,177 | 9,521,069 charged |
| non-leader head steps (need a word-length lookup) | 372,169 | not charged |
| piece ends (data-dependent loop exits) | 138,452 | not charged |
| location events | 140,746 | not charged |
| skipped visits | 6,313,430 = 23.76% of m | not stated |

The candidate's concern D2, that band boundaries which are not translation breaks would split rigid pieces, is
empirically negligible: 52 of 101,810 pair splits.

## 3. Charging (x1 ms, 233 blocks; candidate's prices; bars 8.05 pf / 10.58 direct)

`price.py c233_64.jsonl`:

| line (>= 64 B, all located) | pf | direct |
|---|---:|---:|
| MODEL (candidate ledger, recomputed: identical) | +7.59 (margin -0.46) | +12.39 (+1.81) |
| SIM: simulated work at the same prices | +8.10 (+0.05) | +12.94 (+2.36) |
| (a) word-length lookup per non-leader head step, 372,169 x 0.67 (i9p:4954) | -0.25 | -0.25 |
| (b) loop-exit mispredict per piece end, 138,452 x 3.65 (i9p:5146) | -0.51 | -0.51 |
| (c) mispredict per location event, 140,746 x 3.65 | -0.51 | -0.51 |
| (d) direct RLE1 screen of dictionary bytes, 9,200,177 x 0.0496 (count0_avx2, catalogue) | 0 | -0.46 |
| **NET** | **+6.83 (margin -1.22)** | **+11.21 (margin +0.63)** |
| NET, fit / held halves (`halves.py`) | -1.64 / -0.82 | **-0.06 / +1.30** |
| NET at >= 128 B | +6.84 (-1.21) | +10.68 (+0.10; fit -0.66 / held +0.82) |

How the SIM line is built:
- Value = saved link reads x h + saved spells x the spell m-part + long_sv x 9.428.
- Cost: 6.52 ns per taken phrase (mispredict 3.65, le64 copy 1.02, L2 link rewrite 1.33, entry write 0.52), plus
  split events x 3.65, piece-step bitmap tests x 0.67, bytes x 0.017, and the 0.55 ms band bitmap.
- Every pre-pass, entry and main-pass read is priced at h.

Corrected cost on the candidate's basis (gross value minus net): direct 19.60 - 11.21 = **8.39 ms** (candidate
7.21); pf 14.46 - 6.83 = 7.63 (candidate 6.87).

**Residual for A1 (the whole parse: groups, members, depths, leader start D-ranks, plus member row offsets and
location levels, 391,418 items):**
- All-located direct: +0.63 ms, i.e. **17 ns per used group** (36,642 groups) and 3.6 ns per kept phrase.
- Profit-filtered upper bound (estimated, not re-run):
  - Basis: the candidate's UB increment (+0.33), plus the dropped members' share of (a)-(c) (about 0.3), plus
    the simulation's split savings on the kept set.
  - Result: about **+1.0 to +1.3 ms** (40-50 ns per group over 25,730 groups).
- The candidate's own proposed next step, a locator predicate over <= 1M candidates at <= 2 ns (about 2 ms),
  already exceeds this residual.

**Break-even for unpriced loop overhead (direct, >= 64 B):**
- +0.18 ns per pre-pass link step (3,481,155 steps), or +0.43 ns per piece-step.
- The pre-pass is a new loop: worklist state, level tracking, certification branches and the leader's dictionary
  spelling. Yet its moved steps are priced at Open's pipelined chase-hop h, and its piece-steps at h + 0.67.
- The closest measured analogue, the #283 twin bookkeeping screen, ran at 3.213x the plain chase (VM,
  reject-only evidence; stops-ledger H).

**Design obligations, not priced (not decisive if solved as noted):**
- Anchors: 23.76% of m is skipped by COPY, so about 23.3 of Open's 96 fixed chase anchors per block land on
  skipped visits.
  - Anchors must be re-placed at COPY rows (231 of 233 blocks have >= 96 COPY rows; 2 need a fallback test).
  - The acceptance check must add the skipped visits.
- The direct route's `edited_length` ordering (above).
- COPY entries fit the link code field: at most 1,377 per block against >= 8,192 codes of room at bits <= 18.

**Price-basis risks, carried from the candidate:**
- The direct value rests on the direct spelling m-part, 2.033 ns per visit, a stale model split
  (prices.md sections 3 and 8). The direct line is CONDITIONAL only because this is 1.8x the pf price.
- Copies are priced at the hot chunk32 rate, 0.017 ns/B. The dictionary is about 40 KB per block, which is
  L2-sized on the i9 but competes with the output and the links.

## Corrected verdict
- **pf: STOP.** The net is +6.83 ms against a bar of 8.05, even with free A1 and a mechanism cheaper than modelled.
- **Direct: CONDITIONAL only nominally. Treat it as STOP.**
  - Under a free group-aligned parse (A1) the net is +11.21 ms against 10.58: margin +0.63 ms, -0.06 on the fit
    half, and +0.10 at >= 128 B.
  - That leaves about 17 ns per group (UB about 40-50 ns) to construct 36.6k long co-travel groups. Each group
    needs a leader start D-rank, which is the central phrase-rank obstruction, plus a row offset and location
    level per member, all without the chase.
  - It also leaves <= 0.18 ns per pre-pass step for unpriced loop overhead.
- V1, V2, V3 and V4 STOP: confirmed, not contested; V2's decisive count was recomputed exactly.

## Replay (from `rounds/R1/checks/group-motion-lcp-check/`)
```
python3 t_mirror.py 1 47 218                                     # mirror tour == T
python3 v5d.py s12.jsonl 64 47 120 194 85 5 41 359 367 305 321 399 387; python3 cmp_g4.py s12.jsonl
python3 v5d.py c233_64.jsonl 64 $(cat fit.ids) $(cat held.ids)   # ~2.5 min, one core
python3 cmp_g4.py c233_64.jsonl; python3 price.py c233_64.jsonl; python3 halves.py c233_64.jsonl
python3 v5d.py c233_128.jsonl 128 $(cat fit.ids) $(cat held.ids); python3 price.py c233_128.jsonl
python3 small.py 2 12 2 1,2,16; python3 small.py 2 14 3 1,2,3,16; python3 small.py 3 9 2 1,2,16   # 11 s / 56 s / 28 s
python3 v2count.py 1 47 120 218 291 399
```
Outputs:
- c233_64.{jsonl,cmp.txt,price.txt,price.json,halves.txt} and c233_128.* (the .log files duplicate the jsonl);
- small_b12.json, small_b14_L3.json, small_t8.json, small_t9.json, v2count.out, s12.jsonl, t1.jsonl.

Source pins: the candidate's scripts are as in `rounds/R1/group-motion-lcp/` at check time (greedy4.py,
greedy3_price.py); src/open/interval_rle.rs:387 is from the working tree.
