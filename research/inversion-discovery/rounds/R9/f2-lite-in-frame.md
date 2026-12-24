# R9 f2-lite-in-frame (W7-1): copy only LZ77 phrases >= 64 B inside Open's frame

Status: FINAL, 2026-12-24. Build-free (Python + numpy on captures; core Lean). Raw outputs, scripts:
rounds/R9/f2-lite-in-frame/. Verdict: **STOP (scoped)**, with one typed-hole reopen line (Open-internal price).

## Question
R6 RANKING seed W7-1 / untested premise U6. Keep Open's tour (chase + spell) for literals and short phrases, and
acquire (S, Len, resume row) only for LZ77 phrases >= 64 B: 582,015 phrases x1, 10.51M of the 26.57M visits,
worth 11.75 ms at T2 floors with (S, Len) free (frontier T3 80.76 ms). Allowance: <= 20.2 ns/phrase all-in at
floors (sources ready), <= 34.9 ns/phrase at stage prices for one bar (8.05 ms). Kill lines: per-row registration
(P7: >= 0.46 m stores >= 6.1 ms); source-readiness penalty > 15% of phrases; (S, Len) > 2 realised events per
phrase; R7 cycle-certificate contract for skipped rows. Asked: (1) census on 8 fresh blocks; (2) invent an
acquisition from the run/band co-travel structure and price it exactly; (3) full ledger, or a scoped impossibility.

Blocks (fresh: none used by the R1-R8 files read): fit 53, 101, 137, 165; held-out 229, 263, 313, 375
(n 7,199,777; m 1,025,228; r 607,447). All per-block results scale to x1 by m (25.91) unless stated.

## Mechanism or bound (exact)

### A. Census of the premise (census1.py; oracles sa/isa/T/lcp used for counting only)
| quantity (>= 64 B LZ77 phrases, oracle parse of R1 OPL) | all 8 | fit | held-out |
|---|---:|---:|---:|
| phrases / bytes share of n | 21,084 / 0.816 | 11,622 / 0.775 | 9,462 / 0.857 |
| visits inside (groups) / m | 0.358 | 0.314 | 0.418 |
| end row isa[e] is a **run head** (resume a per-run constant) | **0.442** | 0.477 | 0.399 |
| end row run tail / head-or-tail / retained | 0.490 / 0.601 / 0.750 | 0.519 / 0.636 / 0.800 | 0.453 / 0.559 / 0.688 |
| continuation rows of target and source are consecutive c-occurrences | 0.001 | 0.001 | 0.002 |
| **source executed before the target's decision, Open's split** (96 anchors, 12/8 lanes, list schedule) | **0.672** | 0.665 | 0.680 |
| source in finished lane segments | 0.257 | 0.260 | 0.255 |
| source distance <= 32 KiB / <= 256 KiB | 0.619 / 0.909 | 0.600 / 0.895 | 0.642 / 0.925 |

Length hist [64,128) [128,256) [256,512) [512,1K) [1K,4K) >=4K: 0.484 0.220 0.144 0.143 0.007 0.002 (mean 278.6 B).
Visits inside per phrase 0 / 1 / 2-3 / 4-7 / 8-15 / 16-31 / 32-63 / 64-127 / >=128:
0.016 0.032 0.126 0.419 0.203 0.066 0.100 0.029 0.010 (mean 17.3). Median segment length 565-1582 visits.
Group counts cross-check all233.jsonl exactly on 53 and 229.

Consequences.
1. **Readiness kills every asymmetric chase-time acquisition** (target looks up an LZ77 source that must already be
   chased): penalty 0.328 > 0.15 (fit 0.335, held-out 0.320); with finished segments only 0.743. Ready phrases
   alone keep <= 7.89 ms (exec) / 3.02 ms (finished) of the 11.75 even with (S, Len) free.
2. The LZ77 resume is non-local to the source's continuation row (0.001 adjacency): the P5 locality duality holds
   at phrase ends, so an LZ77-boundary acquisition always pays the non-local select (as the seed's budget assumed).
3. Only 44% of resumes are run heads, so "resume = per-run constant" covers under half the phrases.

### B. Invented mechanism: chain-end registration (CER), symmetric co-travel copies
Co-travel inside Open's frame is the twin relation of D-adjacent retained rows:
twin(a) := links[a+1] == links[a] + 1 (link = code<<bits | next, so this one compare checks equal code AND adjacent
successor; it is Open's own decoder test). Twins/m = 0.435. A long co-travel stretch = a chain of twin pairs along
the walk; it ends where an interloper row separates the pair.

- **Wiring** (once per row): pack the 2 twin bits (U: pair (a, a+1); L: pair (a-1, a)) into the 2 spare link bits.
- **Walker (whoever reaches either row first)** tracks, per side, the current twin run (start row, start code-page
  position, h). Two implementable forms:
  - *CER-page*: the chase already writes the u16 code; the twin bits ride along, plus a sequential 4 B row log per
    chased visit. When a 256-code page completes, a SIMD scan finds twin runs >= THETA and writes one record each:
    (partner start row = walker row +- 1, h, source code-page position, resume row = partner row at the first
    non-twin pair, partner's original link). It flags the partner's link word by reusing the sentinel/anchor code
    path (code = stop, next-field = record index > 95).
  - *CER-loop*: the same bookkeeping branchless in the chase loop, registration at the chain end (no row log).
- **Target**: its lane hits the flag through Open's existing sentinel branch (1 event + 1 record load), emits one
  COPY command into its code page, adds h to `taken`, and resumes at the recorded row by translation (no select).
  It writes a MARK into the walker's code page.
- **Spell** (text order): at a MARK it records the output offset/length; a COPY becomes a memcpy of pre-RLE1 bytes.
  When the walker is later in text than the target (31.5% of copies), roles flip at spell time: the earlier region
  spells the walker's codes (one remote page read) and the later region becomes the memcpy.
- **Source learned without per-row registration**: S is the walker's own code-page position, which the walker
  holds in-loop. Only chain ends >= THETA register: 0.008 m (theta 8) to 0.005 m (theta 16) records, against the
  P7 kill line of 0.46 m.
- **Events per copy**: target flag + spell boundary = 2, plus one page-scan loop exit per 256 codes amortised:
  2.69 / 3.23 / 4.04 per copy, i.e. **0.58 / 0.40 / 0.31 per >= 64 B phrase** (theta 8/16/32). This is within the
  2-event line per phrase; per copy it is at the line plus the amortised exits.
- **Readiness is escaped by symmetry**: either occurrence can walk. Under Open's lane split, CER loses about 1% of
  skipped visits against a single text-order lane (0.189 m vs 0.191 m at theta 8).

Simulated exactly (census2.py: Open's 96-anchor / 12-or-8-lane split, dynamic, a copy costs 1 tick, anchors break
twins; oracle-checked bytes and resume rows):

| design (lanes, Open split) | theta | copies / 1K visits | skipped / m | coverage of the >= 64 B visit set | h / B per copy | bad bytes / bad resumes | taken == m |
|---|---:|---:|---:|---:|---|---|---|
| CER (immediate registration) | 8 | 5.51 | 0.189 | 0.399 | 34.4 / 222 | 0 / 0 | 8/8 |
| CER (immediate) | 16 | 3.18 | 0.168 | 0.368 | 52.7 / 324 | 0 / 0 | 8/8 |
| CER-page (registration at page completion, PAGE=256) | 8 | 4.75 | 0.165 | 0.347 | | 0 / 0 | 8/8 |
| CER-page | 16 | 2.72 | 0.146 | 0.319 | | 0 / 0 | 8/8 |
| CER-page | 32 | 1.68 | 0.125 | 0.285 | | 0 / 0 | 8/8 |

Fit vs held-out (CER theta 8): skipped/m 0.162 / 0.226, coverage 0.367 / 0.432. For CER-page: 0.144 / 0.193.

### C. Why coverage stops at ~35-40%: source discoverability (ceiling.py, cable.py)
Of the in-set visits (367,180), 0.901 have some twin. 0.723 have an earlier-walked twin partner. 0.847 have an
earlier cable member at offset <= 15. The LZ77 source row is D-adjacent for only 0.515 of them (<= 4: 0.747; <= 16:
0.870). CER reaches about 0.40 because **copied rows are never walked and so never register**, which is the R1
cylinder-copies check's faithful-greedy obstruction (0.267 m there), and because D=1 sees only the nearest partner.

Cables (registering partners at offsets d <= D inside an unbroken twin stack; Lean `cable_delivers`; text-order
upper bound):

| theta | D | skipped / m | coverage | free-acquisition ceiling, floors / stage | break-even tracking tau*, stage = bar (sheet / real10) |
|---|---:|---:|---:|---|---|
| 8 | 1 | 0.191 | 0.466 | 7.29 / 14.32 | 0.110 / -0.008 |
| 8 | 15 | 0.284 | 0.696 | 10.48 / 20.95 | 0.378 / 0.162 |
| 16 | 15 | 0.250 | 0.641 | 9.71 / 18.88 | 0.370 / 0.261 |
| 8 | 15, caps from own 64-B link line only | 0.198 | 0.490 | | |
| 16 | 15, own line only | 0.127 | 0.330 | | |
| 8 / 16 | 2-bit up-only cap (the 2 spare bits) | 0.188 / 0.167 | 0.475 / 0.439 | | |

D=15 raises the free ceiling to 10.48 ms, near the T3 lever of 11.75, but the caps cannot be had cheaply:
- The link word has exactly 2 spare bits: bits-17 blocks have codes < 4096; 31 of the 46 bits-18 blocks have codes
  >= 2048. Spent as a 2-bit cap, those bits give no gain over U+L at D=1.
- Caps read from the walker's own link line are useless. The in-line offset re-randomises at every step, so long
  stacks almost never stay visible. At theta 16 this does worse than D=1.
- Out-of-band caps (8 bits per row) need either a side array (one more independent random load per visit,
  rand_hop_mlp_open_l2 1.33 ns, against tau* <= 0.378) or 64-bit links (twice the chase footprint, unpriced).

### D. Scoped bound for construction-time acquisition
Any (S, Len) table built before the chase from runs by single-text arithmetic is not orbit-local. It pays R7 class H:
>= r - 1 dependent events, >= 6.81 ms at the cheapest event (chase_k4 0.450) and 43.15 ms at the realised 2.85.
That leaves <= 4.94 ms (about 8.5 ns per phrase) before P5's non-local resume, and nothing at realised prices.
The orbit-local constructors are covered by stopped families: R1 cylinder-copies (static, 35.3 ms), R3
adaptive-retained-set (cable-to-strip conversion) and R7 run-signature-sources.

## Exactness
- **Law (core Lean, CER.lean; axioms: propext only).**
  - `chain_copy_upper` / `chain_copy_lower`: for ANY link map f and code map c, if twin holds at the walker's h
    visited pairs, the partner emits exactly the walker's h codes and lands on the walker's row +- 1.
  - `cer_delivers` / `cer_delivers_lower`: copy h, then walk k from the recorded resume row, equals the partner's
    own walk of h + k.
  - `stack_step`, `cable_copy`, `cable_delivers`: the same for offset d.
- **R7 contract.** Every record fact is a direct reading of the actual link array (twin bit = equality of two link
  words) composed along the walker's own walk. Each fact is therefore true for every L: an `allTrue` fact of class C
  (bundle rigidity verified, not assumed). Delivery is chained per lane segment, and copies never cross an anchor
  (sentinel links fail the twin compare; enforced in census2). So `chain_delivers` applies and no class-H
  certificate is needed. A target that arrives before registration simply walks, which is exact either way. A flag
  overwritten by a second registration must store the original link (from the earlier record), which is exact.
- **Multi-cycle / crafted L, periodic blocks.** Each lane's row sequence and `taken` (+= h) are identical to Open's
  walk by `cer_delivers`. Open's trace_cycle stitch (taken == m, followers form one 96-cycle) and its periodic or
  multi-cycle fallback therefore decide exactly as before, which keeps the R1 periodicity contract.
  CONDITIONAL: a per-lane step bound in Open must clamp h to the remaining steps.
- **Primary row.** The primary is a retained anchor root, so its pairs never register.
- **RLE1 seams, CRC.** Copies move pre-RLE1 bytes. RLE1 decode and CRC run over the delivered stream unchanged, so
  a seam inside a copy is invisible. CONDITIONAL: if Open's settle is fused into spell, the memcpy'd bytes must enter
  that same settle pass in text order. Overlapping copies use forward pattern-fill.
- **Malformed input.** Flag codes reuse the reserved sentinel code with ids > 95, so record indices fit the next
  field. On a CRC or stitch failure Open's error path is unchanged.
- **Code width.** CONDITIONAL: 31/233 blocks (bits 18, codes >= 2048) need a side path or one-side packing. This
  is an upper bound, since long codes were not deduplicated.
- **Counterexamples.** None in 8 blocks: 0 bad bytes, 0 bad resumes, taken == m in every lanes run.

## Counts
Directory rounds/R9/f2-lite-in-frame/:
- `census1.jsonl`, `census1.agg.txt`: section A.
- `c2_{text,lanes}_t{2,4,8,16,32,64}.jsonl`, `c2_lanesP_t{8,16,32}.jsonl`, `census2.agg.txt`: CER.
- `ceiling.jsonl`, `ceiling.agg.txt`: ceilings.
- `cable_t{8,16}_D{1,2,4,15}.jsonl`, `cable_t{8,16}_D15_line.jsonl`, `cable_t{8,16}_D3_uponly.jsonl`,
  `cable.agg.txt`: cables.
- `price.out`: ledger.
- `CER.lean`, `lean-check.out`: Lean proofs.

Key counts (x1, CER theta 8 lanes): copies 146,439; skipped 5.03M (long 0.332M); registrations 214,281;
chased 21.5M. CER-page theta 16: copies 72,196; skipped 3.87M; registrations 139,287.

## Charged budget
Prices:
- Floors: R6 frontier i9-floors.json — chase 0.9326 ns/visit, spell short 2.05 cyc = 0.4200, long extra 6.385,
  byte 14/64 cyc.
- Stage pf (OPL ROUTE, prices.md s3): chase 1.4331, spell 1.1224/visit, long 9.431.
- Copies: R1 OPL copy_ms (length x distance classes + long excess).
- Sheet primitives:
  - branch_miss 3.65 (prices.md s4, i9p:5146);
  - rand_hop_mlp_open_l2 1.33 (i9p:4961);
  - rand_hop_mlp_open_l3 4.45 (i9p:4968);
  - store floor 0.017 ns/B (prices.md s0, word_copy_chunk32, i9p:4989);
  - cmp32_avx2 0.282 per 8 lanes = 0.035 per row (catalogue s5, DERIVED).
- Realised control: P10.2, 10/15/20 ns per data-dependent event, applied in the rejection direction.
- tau (ns per chased visit): 0.068 row log; 0.103 row log + page scan; 0.410 in-loop tracking (2 cycles, ESTIMATE).

Itemised ledger, x1 ms, CER-page (the implementable design), tau 0.103, sheet prices:

| item | price | theta 8 | theta 16 | theta 32 |
|---|---|---:|---:|---:|
| saved, floors (hops + spell + long) | floors | 7.74 | 6.74 | 5.80 |
| saved, stage | pf | 13.87 | 12.11 | 10.42 |
| copies (memcpy) | OPL copy_ms | 1.40 | 0.97 | 0.71 |
| target flag hit + record load | 3.65 + 1.33 | 0.63 | 0.36 | 0.22 |
| MARK store into walker page | 4.45 | 0.56 | 0.32 | 0.20 |
| spell boundary | 3.65 | 0.46 | 0.26 | 0.16 |
| registration (flag store + 24 B record; page-loop exit 3.65 per 256 codes) | 1.33 + 24 x 0.017 | 0.74 | 0.57 | 0.49 |
| reversed copies, remote page read | 4.45 | 0.20 | 0.11 | 0.06 |
| tracking (row log + scan) per chased visit | 0.103 | 2.29 | 2.34 | 2.40 |
| wiring (twin bits per row) | 0.035 | 0.94 | 0.94 | 0.94 |
| **cost** | | 7.22 | 5.87 | 5.17 |
| **V floors** (budget 11.75) | | **+0.52** | **+0.88** | +0.62 |
| **V stage** (bar 8.05) | | 6.65 (0.83 bar) | 6.25 (0.78) | 5.24 (0.65) |
| V stage, realised 10 / 15 | | 4.66 / 2.96 (0.58 / 0.37) | 4.86 / 3.70 (0.60 / 0.46) | 4.16 / 3.26 |
| acquisition ns per >= 64 B phrase (excluding memcpy) | | 10.0 | 8.4 | 7.7 |

The acquisition is cheap per phrase: 7.7-10 ns, inside the 20.2 allowance. The value is missing because coverage
is about 35% and the per-visit tracking (2.3 ms) plus wiring (0.94 ms) is a fixed cost.

| other designs | V floors | V stage | bars | real15 V stage |
|---|---:|---:|---:|---:|
| CER immediate registration, theta 8 / 16, tau 0.103 (not implementable as is: upper bound) | 0.77 / 1.47 | 7.76 / 7.60 | 0.96 / 0.94 | 2.57 / 4.62 |
| best sheet point: theta 8 at the row-log floor tau 0.068 (no scan charged) | 1.53 | 8.52 | 1.06 | 3.33 |
| CER-loop, tau 0.410 ESTIMATE, theta 8 / 16 | -5.83 / -5.31 | 1.16 / 0.82 | 0.14 / 0.10 | -4.03 / -2.15 |
| **CER-loop, tracking fully hidden (tau = 0), theta 16** | 3.75 | 9.89 | 1.23 | 6.91 (0.86); real10 8.36 (1.04) |
| cable D=15 in-loop, tau 0.478 ESTIMATE, theta 16 | -3.26 | 5.90 | 0.73 | |

Break-even tracking price for one bar at stage (CER, lanes): 0.090 / 0.083 / 0.042 ns per chased visit
(theta 8/16/32) at sheet prices, below 0 at realised 15. That is about 0.4 cycles per visit, below the row log
plus scan (0.103). In the best case CER moves T2 92.51 to about 91.0 (rho about 1.309 against T3's 1.476).

## Verdict
**STOP (scoped)** for F2-lite in Open's frame, under the cited prices and the realisation evidence:
1. **Asymmetric chase-time (S, Len) acquisition** (look up an LZ77 source already chased): killed by readiness.
   Penalty 0.328 > 0.15, robust fit/held-out (0.335 / 0.320). <= 7.89 ms of the 11.75 survives even with (S, Len)
   free.
2. **Symmetric co-travel acquisition (CER, invented here)**: exact on every L by `cer_delivers`
   (R7 class C, no certificate). It passes the registration kill line (0.005-0.008 m), the readiness kill line
   (about 1% loss) and the events line (0.31-0.58 per phrase). It is still worth only **+0.5 to +0.9 ms at floors**
   against 11.75, and **0.65-0.83 bar** at stage sheet prices (0.37-0.60 bar realised). The binding obstruction is
   source discoverability: copied rows never register, and D=1 sees only nearest partners.
3. **Cables** (the co-travel generalisation that lifts the ceiling to 10.5 ms): the caps do not fit in the link
   word's 2 spare bits, and caps read from the walker's own link line are useless. Out-of-band caps cost at least
   one MLP hop per visit (1.33) against a break-even <= 0.378.
4. **Construction-time acquisition**: pays R7 class H (>= 6.81 ms), or falls into already-stopped families
   (R1 cylinder-copies, R3 adaptive-retained-set, R7 run-signature).

Changed premise against the earlier STOPs: this is the first in-frame, symmetric, orbit-local F2 acquisition priced.
It does not reopen R1 cylinder-copies, whose obstruction it reproduces.

**Reopen line (typed-hole handoff, Open-internal price):** CER-loop D=1 with its branchless bookkeeping (about
6 non-port-6 uops per visit) fully hidden in the chase's 10T latency slack (floor 4.55 cycles/row against a
port-6 floor of 2.71). At theta 16 that is worth +3.75 ms floors and 1.23 bars at sheet, but only 0.86 bar at
realised 15 (1.04 at realised 10). A native A/B of Open's chase with and without that bookkeeping decides it.
Thresholds: tau <= 0.083 ns/visit for one bar at sheet; tau ~ 0 and control <= 10 ns for one bar realised.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R9/f2-lite-in-frame
sh run_all.sh        # census1, census2 (text/lanes/lanesP), ceiling, cable variants, price.out, Lean check
# individually:
IDS="53 101 137 165 229 263 313 375"
python3 -B census1.py $IDS > census1.jsonl && python3 -B agg1.py census1.jsonl > census1.agg.txt
python3 -B census2.py lanes 8 0 $IDS > c2_lanes_t8.jsonl          # MODE THETA K IDS
PAGE=256 python3 -B census2.py lanes 16 0 $IDS > c2_lanesP_t16.jsonl
python3 -B cable.py 16 15 $IDS > cable_t16_D15.jsonl              # THETA D IDS (LINE=16 / UPONLY=1 variants)
python3 -B price.py > price.out
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 CER.lean
```
