# R1 visit-lower-bound: rigorous lower bounds on visits/probes for classes of decoders

State: COMPLETE (checkpoint 3, 2026-12-24). Build-free. Owner: R1 visit-lower-bound participant.
Scripts and raw outputs: `rounds/R1/visit-lower-bound/` (this file's directory). Lean: `VisitBounds.lean`
(core Lean 4.37.1, no Mathlib, no `sorry`, checks clean).

## Question

Where must the campaign NOT look? Scoped, rigorous lower bounds for (a) tour decoders over a retained set
R, (b) retained sets chosen by Pass-1 local rules, (c) copy-based decoders, (d) any decoder; each priced
against the hole budgets (BRIEF.md section 3) and against the central obstruction (a constructor of
phrase-end ranks without the chase).

## Mechanism (exact): decoder classes and the bound statements

Notation: rows `[0,n)`, `x_t = psi^t(p)`, R ∋ p retained, `pi_R` first return, `w(x)` return word,
V = |R|, k(R) = maximal row intervals (components) of R, D = distinct words, Lambda = total length of the
distinct words, z = greedy LZ77 phrase count of the linear text T (copy-of-earlier-factor or one fresh
letter, overlap allowed: "z_A"; classic copy+literal triples: "z_B").

Pieces of `pi_R` are counted in **row -> LF coordinates**: domain = R in row order, codomain = rank of
`LF(pi_R(x))` (the last row before the return) among `LF(R)`, labelled by the return word.
`P_rl_adj` (pieces that never cross a gap of R) **is Open's band count**: 72,463 vs census bands 72,605
on the 20-block sample (99.80%; block 1: 3,199 vs 3,204). In plain row -> row coordinates the same map
has ~0.95 r pieces (0.58 m, 12-block sample), so the coordinate is what makes Open's bands few.

| id | class | bound (statement) | proof |
|---|---|---|---|
| A1 | tour, inline words <= l | `n <= V*l`, so V >= ceil(n/16) = 13,106,104 (x1) = 0.493 m | Lean `visits_ge_of_cap` |
| A2 | any tour over any R | `V - D + Lambda >= z_A` | Lean `greedy_le_any_parse`, `lz_valid_suffix_closed` + paper step |
| A3 | any tour | `k(R) <= P_rl_adj(R) <= 3 k(R) + N_cut(R)`, `N_cut` = domain cuts c of psi with psi(c-1) or psi(c) not in R | paper proof; checked 12/12 (4 blocks x 3 families) |
| B1 | R = union of classes (run, run context radius a, +offset) containing S | `|R| >= X(cls,S)` = rows whose class meets S | Lean `class_containment` |
| B2 | ANY R containing S (no locality) | `c_v |R| + c_P k(R) >= c_v |S| + c_P + sum_{S-gaps g} min(c_v g, c_P)` | paper proof (below) |
| C1 | copy/step schedules, primitive block | rows needed at distinct resume times are distinct; acquired-row list >= #resumes | Lean `acquisitions_ge_resumes` |
| C2 | left-to-right copy decoders | `#copies + #stepped bytes >= z_A`; with rank-based source finding, pure-copy regime: rank acquisitions >= z_A - #fresh letters | Lean greedy lemmas + C1 |
| C3 | copy decoders in any output order | `#copies + #stepped bytes >= b >= gamma >= delta` | Kempa-Prezza 2018 (gamma <= b), Kociumaka-Navarro-Prezza 2020 (delta <= gamma) |
| C4 | stepping: rows only by tours of R(L) (runs <= L retained) + psi gap steps | cost >= V(L) c_v + G(L) c_gap (+ V c_bk source-time bookkeeping) | definitional; measured G(L) |
| D1 | any decoder | writes n bytes, CRCs n' = 209,691,304 post-RLE1 bytes, reads the run records | definitional |

## Exactness

- **A1** (`visits_mul_cap_ge`): induction on the word list; the words of a single-cycle tour sum to n
  (LeanBwt `spelledLength_bwt`, `tourLength_eq_totalWidth_of_singleCycle`).
- **A2**: walk the tour; a word already seen as an earlier visit's word is one phrase (an earlier factor);
  a first occurrence is spelled letter by letter. That is a valid copy-or-fresh-letter parse with
  `(V - D) + Lambda` phrases. `greedy_stays_ahead` (exchange argument: greedy boundaries stay ahead of any
  valid parse because validity is suffix-closed, `lz_valid_suffix_closed`) gives z_A <= V - D + Lambda.
- **A3** (upper): in row -> LF coordinates an adjacent retained pair (x, x+1) stays one piece unless, before
  the return, its parallel orbit straddles (i) a domain cut c of psi at a step that is not the
  pre-return step of both (so psi(c-1), psi(c) not both in R), or (ii) a boundary pair of R (<= 2k), or
  (iii) the pair is a gap of R (<= k-1). Each cut / boundary pair has at most one first adjacent-R-pair
  ancestor on its backward parallel orbit, so it is charged once. Cuts between two retained runs are
  **absorbed** - this is why Open's bands scale with strips, not runs. Lower: every component holds a
  piece; every piece one word. Numerical check (`analysis3.py`): holds on all 12 instances.
- **B1** (`class_containment`): filter monotonicity.
- **B2**: list S in row order; an S-gap (rows strictly between consecutive S rows) is either wholly in R
  (|R| pays its g rows) or contains a non-R row (the two S rows lie in different components, k pays 1).
  With P_adj >= k: any band-based tour over any R ⊇ S pays at least the right-hand side.
- **C1**: injectivity of t -> x_t on a single n-cycle (all 233 Open blocks are single-cycle, checked at
  extraction, LOG.md R0); `List.Nodup.length_le_of_subset`. A copied segment yields bytes, not rows.
  Periodic blocks (T = u^k): rows repeat with period |u|; C1 fails by design, but any such block is
  decoded by one period plus copies and routed as today.
- **C2**: a schedule is a parse whose copy segments are earlier factors and whose stepped bytes are unit
  phrases (`lzValid`), so greedy optimality applies. A copy directly after a stepped segment inherits the
  held row; every other copy that finds its source from its start rank needs an acquisition (C1: distinct).
- **D1**: necessary writes and checksum; CRC-32 is GF(2)-linear (CRC(A||B) = CRC(A) x^{8|B|} + CRC(B),
  init/xorout adjusted), so a copy decoder could in principle combine CRCs of copies: this is the only
  floor that is not strictly per byte. It is unpriced on the sheet (conditional) and worth at most the
  whole CRC floor, 10.09 ms (1.25 pf bars).
- Counterexamples to locality (B1): mixed classes exist at every bounded radius - X_off(a1) = 0.401 m
  exceeds |S_A| = 0.226 m, so no radius-1 (context, offset) rule retains exactly the phrase-start rows.
- RLE1: all bounds are on pre-RLE1 T; floors use post-RLE1 n' (12,026 RLE1 runs, -5,668 net bytes).
  Primary row: p is retained in every R (`mask[p] = True`), sa[p] = 0 starts every tour.
- LZ77 exactness: 0 bad copies (500 sampled phrases per block, all 20 blocks) and 0 non-maximal phrases in a
  200-phrase brute-force sample (block 1).

## Counts

Sample: 20 blocks (12 fit, 8 held-out): 1 26 52 79 110 139 165 194 218 274 332 384 12 38 63 93 233 259
285 315; n = 17,999,414 (8.58% of x1), m = 2,362,743 (8.89% of x1 m). x1 values scale by the m ratio
(11.244; n-ratio differs by 3.6%). Raw: `counts.jsonl`, `counts_b.jsonl`, `counts2.jsonl`,
`counts3.jsonl`, `gaps2.jsonl`; summaries `aggregate.out`, `families_priced.json`, `stepping_priced.out`.

LZ77: z_A = 533,306 (n/z_A = 33.75; per block 18.3-45.2 B/phrase); z_B = 408,548. x1: z_A = 6.00M
(m-ratio 5,996,696; regression z = 0.2374 m - 0.00153 n gives 5,985,491, max block error 17.8%),
z_B = 4.59M. **The brief's 42.5 B/phrase (4.93M) came from the first 12 corpus pieces; across the corpus
the phrase count is ~22% higher.** delta >= 0.0143 n (delta/z_A = 0.48).

Containment (B1), S_A = phrase-start rows (85.4% of them in thin runs):

| rule granularity | X(S_A) | X/m | X(S_B) |
|---|---:|---:|---:|
| per run (any rule deciding whole L-runs, even global) | 0.6006 n | 4.576 | 0.4572 n |
| (byte, width), radius 0 / 1 / 2 / 3 | 0.7548 / 0.6242 / 0.6010 / 0.6007 n | 5.75 / 4.76 / 4.58 / 4.58 | 0.6242 n (a0) |
| (byte, width, offset), radius 0 / 1 (block-tailored best case) | 0.1177 / 0.0526 n | 0.897 / 0.401 | |

Tour families (x1, `families_priced.json`): V, k, bands P_rl_adj, D, Lambda/n(sample), long visits:
open16 26.57M / 0.54M / 0.815M / 0.20M / 0.036 / 1.75M; runstarts 15.75M / 4.36M / 6.67M / 0.95M /
0.342 / 1.25M; phrase-start tour (R = S_A) 6.00M / 4.35M / 5.99M / 3.52M / **0.804** / 1.03M;
offset rule a0 23.82M / 3.72M / 6.57M / 1.50M / 0.276; a1 10.65M / 4.01M / 7.55M / 2.19M / 0.583;
F-bucket of '"' 30.50M / 1-2 components per block / 1.28M. P/V: Open 0.031; run-splitting or scattered R 0.28-1.00.

Stepping (C4), x1, targets S_A: L=16 V 26.57M G 41.39M; 64: 40.81/14.00; 128: 50.00/6.54;
255: 60.25/3.62; 512: 74.76/1.48; 1024: 100.74/0.53 (S_B: G about 0.7x).

Gap-filling (B2), any R ⊇ S_A, x1: 23.7 ms (c_v = chase+wiring floors 1.1477 ns, c_P = seal floor
5.9209 ns); 33.4 ms adding the strip floor 7.7853 ns per component; 67.1 ms at measured direct prices.
S_B: 20.0 / 29.3 / 59.1 ms.

## Charged budget (x1 ms, 233 blocks)

Prices: i9-floors.json `headroom` floors (10t): chase 0.9326 ns/row, wiring 0.2151 ns/row, spelling
0.830 ns/row (spell_settle_bundle 1.1842 = 4.05 cyc spelling + 1.73 cyc settle at 4.881 GHz), seal
5.9209 ns/band, strip construction 7.7853 ns/strip, elimination 5.3268 ns/step. i9-prices.json
`atlas_primitives`: word_copy_chunk32_byte 0.017, crc_unfused_byte 0.0481 (1t; as holes.py),
seq_read_l1l2_byte 0.006, rank_wavefront_op 5.2, word_copy_le64_avx2 1.02, word_copy_long_exit 14.11,
word_copy_le16 0.52, put_byte 0.095, wire_band 8.65 ns. release-prices.json first_touch 3049+892
cyc/4 KiB page. Stage ms and budgets: holes-output.txt.

**D1 absolute floor.** stores 3.565 + CRC 10.086 + run records read (16.32M x 2 B x 0.006) 0.196 =
13.85 ms (par_fused); + first touch 41.34 = 55.19 ms (direct). Maximum possible saving: Runs->Output
175.05 pf / 216.38 direct (replaced span minus floor), i.e. 167.0 / 205.8 ms above the bar;
Links->Output 76.96 / 104.90; Tour->Output 38.88 / 62.26. Any tour body over Open's own m rows also pays
m x (chase + spelling floors) = 46.83 ms: room in Links->Output 30.13 ms (pf); Tour->Output room 16.83 ms
(m x 0.830 = 22.05 ms spelling floor).

**A (tour decoders).** A1: an inline-only tour visits >= 13.11M rows: consumption >= 13.11M x 1.978 ns
= 25.92 ms. Open's chase + wiring + spelling at stage prices less the per-byte floors = 94.0 ms, so no
retained-set redesign with inline words can save more than 68.1 ms there, before construction; the
measured families price at 70.6-116.6 ms tour floors (open16 81.8). A2+A3: a tour with phrase-sized
visits (R = S_A) is not cheaper: its dictionary holds 80.4% of the text (Lambda), 58.7% of its words are
distinct and it has one band per visit (5.99M bands: >= 35.4 ms at the seal floor) - return-word tours
cannot emulate LZ77, because LZ77 copies arbitrary earlier substrings while a tour can only repeat whole
return words.

**Copy budget (C2).** holes.py oracle formula with the corpus-wide z_A = 6.00M: oracle net 93.45 ms
direct (not 96.24), 65.72 pf (not 68.33); constructor budgets **82.87 ms direct / 57.67 ms pf**
(brief's z: 85.66 / 60.28; classic triples z_B: 86.56 / 61.12). Per entry: **13.8 ns per phrase-start
rank (direct), 9.6 ns (pf)**; per maximal run (r = 15,141,602): 5.47 / 3.81 ns. Count floor: >= 6.00M
entries (left-to-right), >= 3.0M (any order, delta).

**B/C priced against the constructor budget** (navigation only; no words needed):

| constructor class | charged (floors unless noted) | budget | result |
|---|---:|---:|---|
| tour of any per-run local R ⊇ S_A | >= 121.6M x 1.1477 = 139.5 (chase floor alone 113.4) | 82.87 | IMPOSSIBLE |
| same for literal rows S_B | >= 92.5M x 1.1477 = 106.2 | 86.56 | IMPOSSIBLE |
| stepping over R(L) + rank-op gaps + time bookkeeping, best L | A: 100.9 (L=255); B: 92.1 (L=128) | 82.87 / 86.56 | IMPOSSIBLE |
| same without bookkeeping (labelled: sources found otherwise) | A 88.0; B 81.4 | 82.87 / 86.56 | A excluded by 5.1; B fits by 5.2 at floors, excluded at stage prices |
| tailored (byte,width,offset) rule a0 / a1 (with bookkeeping) | 68.3 / 58.4; +strip floor 97.3 / 89.6 | 82.87 (pf 57.67) | pf excluded (a0 by 10.6, a1 by only 0.7; without bookkeeping a1 56.2 fits pf); direct excluded only with the Open arena law (CONDITIONAL) |
| any R ⊇ S_A (oracle R) | 23.7; 33.4 with strips; 67.1 at prices | 82.87 | not excluded - but R presupposes the parse |

Conditional allowance labels: "Open arena law" = each maximal eliminated row interval costs one strip at
the construction floor (census: init_nodes >= 2 strips on 233/233 blocks); "time bookkeeping" = one store
per visited row at the wiring floor so that a later phrase can find its source; gap steps at the
rank-op price (no floor on the sheet; a materialised psi instead costs >= n x 0.2151 = 45.1 ms).

## Verdict

**IMPOSSIBILITY (scoped).** Where not to look:
1. No decoder can go below 13.85 ms (pf) / 55.19 ms (direct); CRC combination is the only non-per-byte
   escape and is worth <= 10.09 ms.
2. Tour decoders: inline-only tours need >= 0.493 m visits (max 68.1 ms consumption saving, oracle R);
   phrase-sized tours need an 80%-of-text dictionary and one band per visit.
3. Phrase-rank constructors that tour a per-run (Pass-1 record-granular) retained set: >= 139.5 ms, dead.
   Stepping constructors over width-threshold sets: >= 92.1-100.9 ms, dead (88.0 / 81.4 without source
   bookkeeping: excluded at stage prices by > 40 ms). Offset-granular local rules: dead on pf with
   bookkeeping (radius-1 margin only 0.7 ms), and on direct under the arena law (CONDITIONAL).
4. Open window, precisely: a phrase-start-rank constructor that is neither a tour of a locally chosen
   retained set nor a walk, delivering each of 6.0M ranks for <= 13.8 ns (direct) / 9.6 ns (pf) all-in
   (<= 5.5 / 3.8 ns per run).

Single most informative next step: apply this admission test (<= 13.8 ns per phrase-start rank direct,
<= 9.6 pf, not a local-R tour, not a walk) to every phrase-rank or RLBWT -> LZ77 constructor proposed in
R1/the literature map before any build; if none passes, close the copy route for the campaign and move
wave 2 to the measured residual windows (Links->Output tour bodies <= 30.1 ms at floors, Strips->Bands
39.8 ms).

## Replay

```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound
python3 analysis.py 1 26 52 79 110 139 165 194 218 274 332 384 > counts.jsonl        # ~40 s
python3 analysis.py 12 38 63 93 233 259 285 315 > counts_b.jsonl                      # ~27 s
python3 analysis2.py 1 26 52 79 110 139 165 194 218 274 332 384 12 38 63 93 233 259 285 315 > counts2.jsonl
python3 analysis3.py 1 26 52 79 110 139 165 194 218 274 332 384 12 38 63 93 233 259 285 315 > counts3.jsonl
python3 gaps2.py 1 26 52 79 110 139 165 194 218 274 332 384 12 38 63 93 233 259 285 315 > gaps2.jsonl
python3 aggregate.py > aggregate.out; python3 price_families.py; python3 price_stepping.py > stepping_priced.out
python3 totals.py > totals.out        # census x1 totals (block-costs.tsv)
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 VisitBounds.lean   # silent = checked
```
Inputs: shared captures via tools/blocks.py; census research/cost-map/results/block-costs.tsv; prices
as cited. Pins: master 9792490c; hole pricer e7c6cb45; corpus SHA-256 82f65ace...
