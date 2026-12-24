# R1 / group-motion-lcp — Group motion law and LCP-interval sharing with monotone resume

Status: FINAL 2026-12-24. Build-free.
Verdict: **CONDITIONAL**, for V5-D on the direct route only, and only under allowance A1 (the group-aligned
parse is free). Every other variant is **STOP**: V1 (psi-level), V2 (LZ77-induced groups), V3 (= twins #283),
V4 (= Phi chains #119/#141), and V5-D on pf without A4.
Scripts and raw outputs are in `rounds/R1/group-motion-lcp/`. Analysis oracles used: sa, lcp, isa, T. Prices
come only from map/prices.md and the census-text Open split.

## Question
Can a decoder emit each shared prefix of an LCP interval once and resume each member strand by rank
arithmetic on whole groups? Here a group is a set of rows moved together through run space by psi or LF,
split only at L-run boundaries, with its images kept as sorted lists. The aim is charged work that scales with
compressed structure (runs r, groups, splits) rather than with per-row probing of n or m rows.

## Mechanism (exact)

### Laws (all checked numerically; see Exactness)
Conventions are as in BRIEF section 1. Heads are the rows h with h = 0 or L[h-1] != L[h] (r of them). Phi cuts
are the times sa[h] for h a head.
- **G1 (psi motion of a group).** Let G = [a,b) lie inside F-bucket c. Then psi(G) = the occurrence ranks
  a-C[c] .. b-1-C[c] of c in L (stable sort), and psi is order-preserving on G. psi(G) is an interval iff psi(a)
  and psi(b-1) lie in the same maximal L-run; otherwise there is one piece per c-run it meets.
- **G2 (LF motion of a run).** An L-run [s,s+w) of c maps by LF onto [C[c]+rank_c(s), +w) and never splits.
- **G3 (LCP sharing).** If lcp[y] >= l for every a < y < b, then all rows of [a,b) spell the same l bytes, and
  psi^i is order-preserving on [a,b) for i <= l.
- **G4 (pair persistence = remaining Phi phrase).** For adjacent rows x, x+1 with lcp[x+1] >= 1:
  psi^j(x+1) = psi^j(x)+1 for j = 1..J iff none of psi^1(x+1) .. psi^J(x+1) is a head.
  - Proof: by stability, psi(y+1) is the next c-occurrence after psi(y), so it equals psi(y)+1 iff it is not a
    head.
  - Hence brk(x) = (next Phi cut strictly after sa[x+1]) - sa[x+1], and brk(x) <= lcp[x+1]+1.
  - Two non-adjacent rows x < y are rigid at level j iff every pair between them is rigid, because psi^j is
    strictly increasing on the group.
- **G5 (no merge).** Inside a group, the pieces of psi^{i+1}(G) refine those of psi^i(G).
- **G6 (piece formula).** pieces_i(G) = 1 + #{x in [a,b-1) : brk(x) <= i}, and therefore
  PS(G) = l + sum_x max(0, l - brk(x)).
- **G7 (uniform retention).** A rigid piece at level >= 1 lies in one maximal L-run. All of its rows are
  therefore retained or none is; the only exception is the primary row inside a thick run.
  - Counterexample at level 0: the rows of a group at level 0 are consecutive F-rows of different L-runs, so
    their retention is NOT uniform there.

### Variants analysed
- **V1, psi-level group motion (no Open).** Groups move one psi lookup per piece per level. This is per-byte
  navigation.
- **V2, band-level pre-pass on Open with LZ77-induced groups.** Each LZ77 copy target is resumed by rank
  arithmetic from its source's group: rigid while sp > level, then its own links.
- **V3, the leader is the main strand itself.** This is the twin copy from the adjacent rank, i.e. #283.
- **V4, merged groups after splits.** This is the Phi-phrase chain of #119/#141.
- **V5, an oracle group-aligned parse.**
  - The groups are the LCP intervals (depth l) of every greedy LZ77 copy phrase >= L0, with ALL their members.
  - Groups are taken in decreasing order of member visits. Within a group, members are taken in text order
    when their occurrence is linear and disjoint from those already taken; a group with fewer than 2 taken
    members is released.
  - The leader is the first taken member in row order.
- **V5-D, the exact D-space realisation of V5.** It needs no text positions. The changed premise against
  BRIEF section 4 is that #4020/#4024 replaced Open's visits by prefix-group cells; V5-D keeps Open intact and
  uses long groups only to share the chase between members.
  1. Pre-pass, per group.
     - The leader's Open chase starts at its first visit inside its phrase (D-rank d0 at level f0). This
       start state is part of A1.
     - The leader's words are spelled into a dictionary.
  2. Taken members move as pieces in D-space, with certification. At each retained level, a multi-member
     piece [d_h, d_t] is certified to the next retained level iff two conditions hold:
     - no band boundary lies in (d_h, d_t] (an m-bit band-start bitmap);
     - links[d_t].next - links[d_h].next = d_t - d_h, read from the tail's link.

     Lemma: inside one band all rows share the edge word W, so they have the same return time, and they have
     I-consecutive successors (a band is a translation piece of Psi_R). Q_a is increasing, so the successors
     are D-consecutive iff the endpoint difference is d_t - d_h. Code equality alone is NOT sufficient, because
     distinct bands can share a code; that is a counterexample, and it is why the bitmap is needed.

     A failed test splits the piece; split search costs about 2 link reads in a <= 16-row piece, and the new
     heads continue on their own links.
  3. Locatability recurrence. Member i is located at f_i = the first retained level of strand i in
     [max(f_{i-1}, 1), sp_i), with sp_i = the rigid prefix of the pair (i-1, i). Otherwise it is INF, which is
     absorbing.
     - Its D-rank there is the D-rank of the piece head plus the row offset. This uses G7: at levels >= 1 a
       rigid piece lies in one thin run, so its D-ranks are consecutive.
     - Members that cannot be located are not taken.
  4. For each taken occurrence, the leader included, the pre-pass rewrites link[y_first] := COPY(e). The entry
     e holds:
     - the dictionary offset of level f and the length l - f;
     - the original link of y_last, the last visit inside the phrase, read by the pre-pass;
     - the offset of s+l inside y_last's word.

     A member's post-break visits up to y_last are read by the pre-pass on the member's own links.
  5. Main pass: Open's chase, unchanged except for this branch. Reading a COPY link triggers:
     - copy the bytes from the dictionary;
     - spell y_last's word from the stored offset;
     - continue at y_last's stored successor.

## Exactness
- **Laws, C233** (`gm.py`, logs `c233_fit.log`/`c233_held.log`, summed in `c233.agg.txt`):
  - G4: brk formula against explicit psi^j adjacency on 932,000 pairs, 0 mismatches; bound brk <= lcp+1,
    0 violations.
  - G6: piece formula against the explicit pieces of psi^i(G) on 46,600 groups, 0 mismatches.
  - G3: order preservation asserted at every level.
  - G1: interval iff same run, 0 mismatches.
- **Census cross-checks.** Phrase counts 1,030,434 / 582,015 / 222,526 (>= 16 / 64 / 256 B) equal census-text
  exactly. Visits inside >= 64 B phrases are 0.3987 m and bytes 0.8485 n, both equal.
- **V5-D correctness argument.**
  - Each retained row is visited exactly once by the tour (one cycle; Open's own condition), so a rewritten link
    is read at most once, and only if the chase reaches y_first.
  - Taken occurrences are disjoint by selection.
  - Dictionary bytes T[s_lead+f, s_lead+l) equal T[s_i+f, s_i+l) by G3.
  - The resume is exact: y_last's word covers s_i+l, it is spelled partially from offset s_i+l-t_last, and the
    chase continues at y_last's original successor.
  - **Primary row:** p is retained alone in a thick run, so it sits in its own band and the band test splits
    any piece containing it.
  - **Periodic blocks (T = u^k):** Open falls back to the generic walk (open-structure 1.7) and V5-D is off
    (no saving).
  - **RLE1 and CRC:** in the stream route (pf) the copies write pre-RLE1 T and the settle runs unchanged, so
    seams across copies are parsed by the settle. In the direct route the dictionary is edited in place for
    RLE1 counts (`src/open/interval_rle.rs` edited_length). A copy is then exact only after the leader's and
    the member's RLE1 parses resynchronise (<= 4 bytes after a position whose 4 preceding bytes are not all
    equal). The copy must start there, with the prefix spelled normally. This is uncharged and lowers direct
    value slightly.
  - **CRC** is unchanged, computed over the bytes as written.
- **Not replayed:** the certification lemma has not been checked numerically against Open's real band structure.
  Row rigidity is used as its proxy, which is conservative for value because D-rigidity can outlast row
  rigidity across thick-only gaps.
- **Counterexamples found:**
  - (i) Level-0 retention is non-uniform, so offset location starts at level >= 1.
  - (ii) 237,775 of the 918,500 non-leaders at >= 64 B have no visit inside their phrase (the phrase sits
    inside one long word: zero value).
  - (iii) Code equality is not a band test.
  - (iv) Keeping every member with >= 1 rigid visit relative to its immediate predecessor (greedy3)
    over-counts: a predecessor that cannot be located breaks the chain. That is why greedy4 applies the exact
    recurrence.

## Counts (C233 = 233 blocks, n 209,697,662, m 26,567,581, r 15,141,602, z 5,824,154 unless stated)

LZ77-induced groups. Each group is the LCP interval at depth l of a greedy copy phrase, whose source is always
a member. Sources: `c233.agg.txt`, `c233.anatomy.txt`, `ceiling.out`; S12 in `s12.agg.txt`.

| copy phrases >= | 16 B | 64 B | 256 B |
|---|---:|---:|---:|
| phrases; distinct groups; sharing factor | 1,030,434; 803,515; 1.282 | 582,015; 455,098; 1.279 | 222,526; 185,553; 1.199 |
| groups serving exactly one phrase | 84.2% | 84.4% | 85.8% |
| mean k; rigid share of depth | 26.4; 0.533 | 13.4; 0.547 | 8.9; 0.557 |
| splits per group (per group-level); mean pieces per group-level | 6.16 (0.0314); 2.851 | 5.05 (0.0158); 2.667 | 4.68 (0.0077); 2.558 |
| psi-level PS per served byte (served-only pruning) | 2.324 (0.889) | 2.182 (0.887) | 2.131 (0.897) |
| PS_band / visits served (served-only) | 1.865 (0.9143) | 1.619 (0.9069) | 1.366 (0.8886) |
| net sharing (visits - PS_band_served - jumps) / m | +0.0032 | +0.0152 | +0.0200 |
| source-rigid visits / served; best-twin / served | 0.676; 0.724 | 0.724; 0.764 | 0.790; 0.815 |

- k histogram over the >= 64 B groups: 2: 146,577 | 3: 75,116 | 4: 41,978 | 5-8: 79,957 | 9-16: 57,480 |
  17-64: 39,709 | 65-256: 10,571 | 257-1024: 3,670 | >1024: 40.
- Fit and held-out agree: PS_band/vis is 1.674 / 1.570, and net sharing is +1.42% / +1.62% of m.

V5, group-aligned parse, row-space accounting (`greedy2.py`, `g2.price.txt`):
- At >= 64 B: 47,601 groups and 966,101 taken phrases, of which 918,500 are non-leaders.
- Non-leaders carry 0.674 n bytes (mean 153.8 B) and 0.2417 m visits, of which 0.2051 m are rigid.
- Saved: chase 4,843,541, spell 5,741,223, long spells 793,715.

V5-D (`greedy3.py`, `greedy4.py`, `g3.price.txt`, `g3b.price.txt`, `g4.allkept.txt`, `g4.ub.txt`,
`g4.sums.txt`):

| L0 | 64 B | 128 B | 256 B |
|---|---:|---:|---:|
| exact-locatable non-leaders kept / groups | 140,746 / 36,642 | 102,213 / 27,518 | 72,296 / 18,945 |
| their visits / m (rigid / m); visits per member | 0.1865 (0.1723); 35.2 | 0.1663 (0.1519); 43.2 | 0.1510 (0.1400); 55.5 |
| saved chase / spell / long | 4,437,080 / 4,813,112 / 286,164 | 3,933,205 / 4,317,250 / 317,946 | 3,647,233 / 3,939,849 / 295,823 |
| certified piece-steps; splits | 1,451,034; 101,591 | 1,280,051; 84,113 | 1,184,763; 63,510 |
| profit-filtered groups / members (direct) | 25,730 / 107,106 | 22,213 / 86,419 | 16,231 / 64,944 |

The greedy3 variant (R >= 1 relative to the immediate predecessor, chain not enforced) at >= 64 B splits the
918,500 non-leaders into 605,113 kept, 237,775 with no visit and 75,612 with no rigid visit.

## Charged budget (x1 core ms, 233 blocks; bars 8.05 pf / 10.58 direct; Links -> Output replaced 98.66 pf / 170.47 di)

**Prices** (map/prices.md section 4, 10T unless noted):
- Chase hop h: 1.4331 pf (Open chase stage) and 1.6051 direct.
- Open spell per visit: 1.1225 pf (0.4935 x 60.43 ms / m) and 2.0330 direct (0.4846 x 111.45 ms / m).
- Long spell: 9.428 ns (= long visit 9.43, release-prices:43).
- branch_miss 3.65 (i9p:5146).
- word_copy_le64 1.02 (i9p:4996-5004).
- chunk32 copy 0.017 ns/B (i9p:4989).
- MLP L1 0.67 (i9p:4954): bitmap test and bit set.
- MLP L2 1.33 (i9p:4961): scattered link rewrite.
- word_copy_le16 0.52 (i9p:4975): entry write.
- sel64 0.745 per word (section 5).

**V1 (psi level), STOP.**
- Served-only pruning needs 0.904 lookups per served byte (>= 64 B), so the allowance is 0.405 ns per lookup.
  The fastest measured chase is 0.450 ns (chase_k4, on a small hot table), and the run tables are L3-sized
  (MLP 4.05).
- With full groups it needs 2.003 lookups per byte, an allowance of 0.183 ns.

**V2 (LZ77-induced groups), STOP** (`ceiling.out`, `ceiling_opt.out`).
- At >= 64 B: removed 5.44 - post-break moves 0.67 - jumps and copies 4.45 = +0.32 ms pf (-1.81 ms with
  detection).
- Optimised, with groups, parse, leaders and text positions all FREE: +3.19 pf / +4.66 direct (margins -4.86 /
  -5.92).
- The best threshold is still -4.65 pf.
- The decisive count: 84.4% of groups serve one phrase (sharing factor 1.279), so sharing cannot pay for the
  motion.

**V3 = twins #283, STOP.**
- The source-rigid part is 72.4% of served visits, but rigid co-travel with the source IS the adjacent-rank twin
  copy.
- The #283 screen measured per-visit bookkeeping at 3.213x the plain chase: 71.73 ms against 17.59 allowed.

**V4 = Phi chains, STOP.**
- After splits, group motion is the chain of remaining Phi phrases (G4).
- Its global certificate is the run-boundary SA samples at 1.68r (#119 FAIL; #141 STOP).

**V5-D, charged per item.**
- Per taken phrase (leader included): 2h (rewritten link read + entry read) + 3.65 + 1.02 + 1.33 + 0.52
  = 9.39 ns pf / 9.73 ns direct.
- Bytes: 0.017/B for copies, plus 2 x 0.017/B for leader bytes (dictionary write and copy out).
- Per certified piece-step: h + 0.67. Per split: 3.65 + 2h.
- Band bitmap: 827,858 x 0.67 = 0.55 ms.
- Value: saved chase x h + saved spell x spell price + saved long spells x 9.428.

| V5-D line (C233) | >= 64 B pf | >= 64 B direct | >= 128 B pf | >= 128 B direct | >= 256 B pf | >= 256 B direct |
|---|---:|---:|---:|---:|---:|---:|
| greedy3, every R >= 1 member kept (chain not enforced) | +5.33 (-2.72) | +10.65 (+0.07) | +6.42 (-1.63) | +11.06 (+0.48) | +6.62 (-1.43) | +10.87 (+0.29) |
| greedy4, exact locatability, all located members kept | +7.59 (-0.46) | **+12.39 (+1.81)** | +7.44 (-0.61) | +11.76 (+1.18) | +7.01 (-1.04) | +10.97 (+0.39) |
| greedy4, profit-filtered upper bound | +8.02 (-0.03) | **+12.72 (+2.14)** | +7.65 (-0.40) | +11.93 (+1.35) | +7.12 (-0.93) | +11.05 (+0.47) |
| upper bound with A4 (optimistic certification) | +9.23 (+1.18) | +14.26 (+3.68) | +8.76 (+0.71) | +13.30 (+2.72) | +8.13 (+0.08) | +12.30 (+1.72) |

- Each cell is the net saving in ms, with the margin over the bar in parentheses. All of it is under A1.
- Ledger for the bolded greedy4 all-located line at >= 64 B:
  - direct: value 19.60 - phrases 1.73 - piece-steps 3.30 - splits 0.70 - bytes 0.94 - bitmap 0.55
    = +12.39;
  - pf: value 14.46 - 1.66 - 3.05 - 0.66 - 0.94 - 0.55 = +7.59.
- Fit and held-out, upper bound at >= 64 B: pf -0.54 / +0.47, direct +1.36 / +2.90.
- At >= 16 B every V5 line is negative (-8.32 pf with row-space accounting).

**CONDITIONAL allowances (labelled):**
- **A1:** the whole group-aligned parse is free. That covers which groups, which members, the depths, the
  leader's start D-rank and level f0, and (for the upper bound) the profit filter.
- **A4** (pf only): the L_R byte-change bitmap over D-ranks, about 14.4M thin-run boundary bits, is free. This
  allows two L1 bitmap tests per piece-step (1.34) and a sel64 split location (3.65 + 0.745).
- **Uncharged:** the RLE1 resynchronisation trim in the direct route.

**What the parse may cost (A1 residual):**
- Direct: <= 2.14 ms in total, i.e. <= 83 ns per used group (25,730 groups, 107,106 members), or 1.81 ms
  (49 ns per group over 36,642 groups) with all located members kept.
- pf: nothing without A4 (-0.03 ms); 1.18 ms (47 ns per group) with A4.

## Verdict
**CONDITIONAL** (V5-D, direct route, under A1). Every other variant is **STOP**.

**Decisive counts:**
- With LZ77-induced groups, 84.4% of groups serve one phrase. Group motion then costs 0.907 of the visits it
  replaces (net +1.5% of m), and even with every acquisition free V2 tops out at +3.19 ms pf < 8.05.
- With an oracle group-aligned parse, the exact mechanism V5-D keeps 140,746 located members (35.2 visits each,
  18.6% of m) in 36,642 groups. It nets +12.39 ms direct (+12.72 ms upper bound) against 10.58, but +7.59 /
  +8.02 ms pf against 8.05.
- The mechanism's own work consumes 37% of the direct value: per-phrase 1.73, certification 3.30, splits 0.70,
  bytes 0.94, bitmap 0.55.
- The parse constructor must therefore find about 25.7k-36.6k long co-travel groups, with their leaders' start
  states, for <= 49-83 ns per group without the chase. That is about 2 ms in total, the price of a single 2.6 ns
  probe per sealed band (827,858 bands).

**Comparison:**
- Twins (#283) are the same rigid co-travel, discovered online at 3.2x the chase. V5-D removes the per-visit
  bookkeeping, but only by assuming the groups are known.
- Phi chains (#119) are the same break law (G4). V5-D needs no SA samples, because certification uses Open's
  bands plus a tail link read per piece-step.

**Single most informative next step:** a locator census.
- For the 25,730 upper-bound groups, record the D-space signature at the leader's first located visit: band
  width, word class (literal / inline / LONG and its dedup class), and Q-rigidity of the next 1-2 steps.
- Test whether a predicate that Open's seal or wiring already computes (for example, a LONG band of width >= 2
  whose successor interval is Q-rigid for 2 steps) recalls >= 80% of the upper-bound value while selecting
  <= ~1M candidates at <= 2 ns each.
- If it does, V5-D becomes PROMISING on direct and earns a native replay of the certification lemma. If not,
  it is STOP.

## Replay (from `research/inversion-discovery/rounds/R1/group-motion-lcp/`; fit.ids / held.ids from B.split())
```
python3 gm.py --laws 47                                              # law checks, one block
python3 gm.py s12.jsonl 47 120 194 85 5 41 359 367 305 321 399 387; python3 agg.py s12.jsonl
python3 gm.py c233_fit.jsonl $(cat fit.ids); python3 gm.py c233_held.jsonl $(cat held.ids)   # ~3.5 min, with laws
cat c233_fit.jsonl c233_held.jsonl > c233.jsonl; python3 agg.py c233.jsonl
python3 gm.py --nolaws v2_fit.jsonl $(cat fit.ids); python3 gm.py --nolaws v2_held.jsonl $(cat held.ids)
cat v2_fit.jsonl v2_held.jsonl > v2.jsonl; python3 ceiling.py v2.jsonl; python3 ceiling_opt.py v2.jsonl   # V1/V2
python3 greedy2.py g2_fit.jsonl $(cat fit.ids); python3 greedy2.py g2_held.jsonl $(cat held.ids)
cat g2_fit.jsonl g2_held.jsonl > g2.jsonl; python3 greedy2_price.py g2.jsonl                 # V5 row-space
python3 greedy3.py g3_fit.jsonl $(cat fit.ids); python3 greedy3.py g3_held.jsonl $(cat held.ids)
cat g3_fit.jsonl g3_held.jsonl > g3.jsonl; python3 greedy3_price.py g3.jsonl [--opt]         # V5-D, R>=1 kept
python3 greedy3.py --L0=128,256 g3b_fit.jsonl $(cat fit.ids); python3 greedy3.py --L0=128,256 g3b_held.jsonl $(cat held.ids)
python3 greedy4.py g4_fit.jsonl $(cat fit.ids); python3 greedy4.py g4_held.jsonl $(cat held.ids)   # ~3 min
cat g4_fit.jsonl g4_held.jsonl > g4.jsonl; python3 greedy3_price.py g4.jsonl; python3 greedy4_price.py g4.jsonl
```
Each corpus half runs in about 1.5-2 minutes on one core, using numpy only. `greedy.py`/`greedy_price.py`
(`g12.*`) are the first S12 screen of V5 and are superseded by greedy2.
