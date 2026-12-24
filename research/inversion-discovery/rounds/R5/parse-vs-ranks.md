# R5 inventor: parse-vs-ranks (an LZ-type parse chosen against forced phrase-end selects)

Status: COMPLETE (build-free). Verdict: **IMPOSSIBILITY (scoped) for 10 GB/s, for every parse, in both frames**,
at every admissible price. Break-even fits only on contradicted or STOP allowances (CONDITIONAL, no mechanism).
Scripts and raw outputs are in `rounds/R5/parse-vs-ranks/`. The Lean core is in `parse-vs-ranks/lean/FirstVisit.lean`.

## Question
R1 phrase-end-ranks excluded chase-free arithmetic resume at 10 GB/s. Its argument:
- Lemma X forces a crossing at every run head (source below) or tail (source above) among a copy's target rows.
- On the greedy LZ77 parse this gives 13.07M forced selects x1. At L2 MLP 1.33 that costs 17.4 ms against the
  11.07 ms ceiling (the Links->Output cap 28.92 minus the LZ77 copy body 17.85).

Its check (point 4) left one escape untested: a parse chosen against min(H_in, T_in), not against z.

**Changed premise.** Choose the parse to minimise selects instead of phrases. That covers:
- the source side and occurrence per phrase;
- the boundaries, anywhere within one-sided reach;
- stepping single positions.

**Asked:**
1. Does any parse rule move forced selects below 11.07 ms?
2. Is there any acquisition route from runs within 4.76 ns/run (10 GB/s, 72.0 ms) or 8.83 ns/run (break-even,
   133.7 ms; R1 checks/oracle-price-list.md section 4)?

## Mechanism or bound (exact)
**Conventions** (R1):
- F = sorted(L); x_0 = p (the primary row); x_{t+1} = psi[x_t].
- A copy t <- s of length l (s < t) computes the target rows x_{t+d}, d = 1..l, by the gap law:
  x_{t+d} = x_{s+d} + g_{d-1} while both strands stay in one L-run.
- At a *crossing* (x_{t+d} and x_{s+d} in different runs) it needs x_{t+d} = select_c(rank_c(x_{s+d}) + g_{d-1}).
- A stepped position costs one psi select.
- Side sigma is available for (t, l) iff the lcp with the nearest earlier row on that side is >= l (`pvr.one_sided`).
  The reach t + L_sigma[t] is non-decreasing (asserted), so the exact DP below is a sliding-window minimum.

**B1. Lemma X floor (R1's objective).** Width-1 runs are both head and tail. So, for every parse,
forced + stepped >= W1 = the number of width-1 positions.
- x1 exact: W1 = 10,851,740 = 0.7167 r (R3 pass1-without-arena M5; R1 compressed-permutation-ops).
- At L2 1.33 that is 14.43 ms > 11.07.
- R1's check needed forced <= 8.3M = 0.55 r to get under 11.07. That is below the W1 floor, so no parse can do it.

**B2. First-visit law (new; proved; Lean core).**
- Statement: let q >= 1 be the first time a maximal L-run R is visited. A copy covering q (q = t + d) reads its source
  row at time s + d, with 1 <= s + d <= q - 1. That row is not in R, so q is a crossing for every source, side and
  boundary choice. If q is stepped instead, it costs a select anyway.
- Hence, for every parse: crossings + steps >= r - [x_0 is a width-1 run]. Per block this is >= r_b - 1; x1 it is
  >= 15,141,369.
- Pointwise exact form. Let c_sigma(q) = [x_q and x_{b+1} lie in different runs], where b is the nearest earlier row
  on side sigma of x_{q-1} (cost 1 if no such row exists). Then:
  - (i) c_sigma(q) lower-bounds the crossing at q of any sigma-copy covering q (nesting: the source row lies between
    x_{b+1} and x_q);
  - (ii) min_sigma c_sigma(q) = 1 iff q is a first visit (LF(R) holds an earlier row iff R was visited in [1, q-1]);
  - (iii) sum_q min_sigma c_sigma(q) = r - [x_0 singleton].
- The law holds in any decoding order: the first computed row of a run cannot come from gap arithmetic.
- It answers stops-ledger UNTESTED item 14 (a lower bound on dependent events per L-run) for the gap-arithmetic
  class: at least one select per maximal run.

**B3. Exact all-parse minima.** `pvr.dp_parse` is an exact DP over all one-sided parses (boundaries, sides, steps).
It uses monotone deques and per-position side costs. It minimises:

  p x (k_c x sum of c_sigma over copied positions + k_s x steps) + lambda x copies

The c_sigma are lower bounds for the true crossings, so the DP value is a lower bound for every parse. Models:
- *Frame L* (Links->Output; Open's pass1..wire kept). k_c = 2: the source row (a stored-row read or at least one walk
  step) plus the select. k_s = 1. lambda = copy body (hop 1.433 + le64 1.02) + one access for the minimal (S, Len).
  Then add bytes 0.017/B and the output floor, which R1 omitted (see Charged budget).
- *Frame R* (Runs->Output acquisition for the oracle-price-list consumer). k_c = 2. k_s = 1 + IDX/p: the psi step
  plus inserting the held row into the row-space source index. lambda = 1 search access + IDX. Add the per-run table.
- *Superseded variants*, kept as raw data: 1 access per crossing (dp_prices.py, dp_frameR.py) and the objective
  sweep (pvr.py).

## Exactness (proof/law, counterexamples, periodic/primary/RLE1/CRC)
**Proof.**
- B2 is three lines: source time s + d < t + d = q; "first visit" means no earlier time >= 1 maps into R; so the runs
  differ.
- `lean/FirstVisit.lean` (core Lean 4.37.1, checks clean) contains:
  - `source_time_earlier`;
  - `first_visit_is_crossing` (pointwise);
  - `first_visits_le_selects` (the countP counting step over any list of target times).
- The cardinality identity (iii) is checked exhaustively and on captures; it is not formalised.

**Exhaustive small strings** (`small_law.py`, out/small_law.txt). Laws A (head forces cB, tail forces cA), N
(nesting, for every earlier source), FV (pointwise, and the sum S = r - [x_0 singleton]) and W (W1 <= S) hold on
23,084 primitive strings:
- binary, n <= 12: 8,030;
- ternary, n <= 8: 9,702;
- quaternary, n <= 6: 5,352.

S equals the head count H on 77% of them; S - H = 1 otherwise (e.g. "010"). So the count is r - [singleton], not H.

**Captures (16 blocks).** Asserts in `pvr.py`, all passing:
- tiling, reach validity, src < start, side preserved along each copy;
- LPF = max(Lp, Ls);
- DP value = recount;
- Lemma X on every offset of every parse;
- lawFV: every first visit inside a copy is an actual crossing;
- fv_pointwise;
- first_visits = r - 1 per block.

The R1 lower_HT count reproduces exactly on blocks 47 and 359 (48,591 / 41,393). The primary row is a width-1 run
in 16 of 16 blocks.

**Counterexamples.** None to the laws. The only "counterexample" is to R1's argument as stated: dpL (row C2 below)
fits R1's CRC-free frame on forced counts.

**Edge cases:**
- *Primary row:* x_0 = x_n = p is known. Position n carries no flag; this is the singleton term.
- *Periodic blocks* (R1 periodicity contract): T = u^k has r_T = r_u and decodes u's cycle, so the bound is r_u - 1.
- *RLE1:* copies act on the RLE1-encoded BWT text, and inverse RLE1 runs in the settle. The parse choice does not
  change seams; the settle handles runs across phrase cuts.
- *CRC:* computed over post-RLE1 output in the settle. It is now charged inside the cap (Charged budget, C1).
- *Malformed input:* no new surface (analysis construct only).

## Counts
**Sample.**
- Primary 8: fit 47, 75, 132, 214; held-out 359, 376, 389, 425. 47 and 359 overlap R1 for reproduction; the other
  six are fresh, seed 2505.
- Extension 8: fit 22, 159, 188, 198; held-out 235, 279, 297, 369 (seed 25052).
- Primary totals: n 7,199,905; r 523,387; z 203,224; m 914,231. W1 = 0.7100 r (16 blocks: 0.7239 r).
- First-visit sum = r - 8 (16 blocks: r - 16).
- On LZ77 boundaries, unconstrained per-copy min(H, T) = 388,254 = 0.742 r.

**Parse sweep, primary 8** (out/priced.md; 16-block values in out/priced16.md agree to about 0.01 r):

| parse (rule) | copies (x z) | stepped (% n) | forced+stepped (x r) | actual crossings+steps (x r) | W_f / W_2 (x n) |
|---|---:|---:|---:|---:|---:|
| lz77_r1 (R1: greedy z-min, R1 side) | 0.997 | 0.01 | 0.8593 | 1.362 | 0.617 / 0.271 |
| lz77_best (z-min, per-copy best side) | 0.997 | 0.01 | 0.8208 | 1.361 | 0.617 / 0.271 |
| dodge (local greedy: longest flag-free reach) | 1.118 | 0.01 | **0.7125** | 1.308 | 0.513 / 0.239 |
| dp0 (exact min forced+stepped, lambda 0) | 1.348 | 0.01 | **0.7125** | 1.183 | 0.416 / 0.179 |
| dpL (exact, lambda = copy body / 1.33) | 0.409 | 4.50 | 0.8229 | 1.164 | 0.515 / 0.180 |
| dpc0 (exact min actual-crossing LB) | 1.260 | 0.01 | 0.8071 | **1.097** (DP = r - 8) | 0.448 / 0.182 |
| dpcL (c-costs, lambda copy body) | 0.275 | 5.51 | 0.9749 | 1.160 | 0.498 / 0.161 |
| dpcSL (c-costs, lambda copy body + (S,Len)) | 0.237 | 5.96 | 1.0115 | 1.193 | 0.507 / 0.161 |

Reading the sweep:
- Select-minimising rules cut forced selects 17%, from 0.859 r to 0.7125 r. That is W1 + 0.35% (16 blocks: 0.7263 vs
  0.7239 r).
- Actual selects never fall below r - 1 (dpc0 attains the bound in the DP model).
- z rises 12-35% for the no-step rules, and copied bytes stay 99.99% n. The stepping rules (dpL, dpcL, dpcSL) trade
  copies for steps: 0.24-0.41 z copies, 4.5-6.0% n stepped.

**Exact all-parse minima (16 blocks; primary-8 values in brackets).** Sources: out/dp_full.md, out/dp_prices.md,
out/dp_frameR.md, out/walk_R.md. Event mix of the frame-L optimum at L2: crossings 0.072 r, steps 1.017 r, copies
0.090 r. The minimum steps about one position per run and copies the rest nearly crossing-free.

## Charged budget (x1 ms, pf; prices from map/prices.md rows; conditional allowances labelled CA)
**Prices:**
- L1 MLP 0.67: i9p:4954. CA, contradicted: it needs a select structure <= 32 KiB, and the actual is >= 160 KB/block.
- L2 MLP 1.33: i9p:4961. CA, contradicted by Claim D (one dependent chain per block) and by structures >= 325 KB/block
  against a 256 KiB L2.
- P9.3 realised exact AVX2 gather: 2.85. This is the admissible floor. It needs 16 independent lanes, i.e. 16
  interleaved blocks, whose tables then exceed L2, so even 2.85 favours the idea.
- L3 MLP 4.45: i9p:4968.
- Screen nav 0.736: R1 STOP price, CA.
- Per-run table r x 0.86 = 13.02: pass1_thin_run i9p:5167-5174, analog, CA.
- Bytes 0.017/B = 3.56 (i9p:4989); CRC floor 10.09; fused RLE1+CRC settle 14.50 (map/prices.md s0).
- IDX 1.33 in every regime (favourable, CA).

**C1. Correction to R1's frame.** The Links->Output 10 GB/s cap 28.92 is computed with `chase` and
`spell+check` (spell_settle, spelling, rle1, crc) zeroed (map/prices/price_body.py OPSTAGES and replaced_ops). So
the body must pay its own output floor:
- holes-output.txt part2_links_output.par_fused.floors = {crc 10.09, stores 3.56};
- map/prices.md s6 charges the fused settle 14.50.

R1 charged the stores but not the CRC. Its consistent select ceiling after the LZ77 copy body is
28.92 - 17.85 - 10.09 = **0.98 ms** with the CRC floor, or **-3.43 ms** with the fused settle. R1's 10 GB/s
exclusion therefore holds even with free selects at LZ77-like copy counts.

**C2. Frame L, 10 GB/s (cap 28.92):**

| bound | L1 0.67 (CA) | L2 1.33 (CA) | RL 2.85 | L3 4.45 |
|---|---:|---:|---:|---:|
| R1's frame (no CRC), forced-LB, best parse dpL (copy body 9.40 + forced+stepped 16.57) | | 25.97 (fits) | | |
| R1's frame, B2 floor B: exact min of c x 1.33 + copy body + bytes | | 28.81 [28.62] | | |
| R1's frame, floor B' = B + minimal (S, Len) | | 30.70 [30.40]: over on every one of 16 blocks (1.919-2.185 vs 1.910 ns/run) | | |
| **consistent: exact all-parse LB (dp_full L) + bytes + CRC floor** | **29.87 [29.51]** | **42.64 [42.16]** | **71.55 [70.82]** | **101.62 [100.64]** |
| same + fused settle 14.50 | 34.28 [33.92] | 47.05 [46.57] | 75.96 [75.23] | 106.03 [105.05] |

The forced selects themselves: dodge/dp0 reach 0.7125 r (10.79M x1) = 14.35 ms at L2, and the W1 floor is 14.43 ms
x1 exact. Both are above 11.07, and above the consistent 0.98.

- Even in its CRC-free frame, R1's forced-count argument fails under this premise (dpL 25.97 < 28.92). B2 restores
  the exclusion: B' is over on every block.
- The consistent LB is excluded at every price, L1 included.
- At L1 the aggregate margin is thin (+0.95 / +0.59). With the CRC floor only, 4 of 16 blocks are individually under
  (1.864-1.902 vs 1.910 ns/run). All 16 are over with the fused settle. L1 is contradicted in any case.
- 1-access-per-crossing variant (source rows free, (S,Len) free; dp_prices): at L1 + CRC floor it gives
  28.07 < 28.92. It is excluded only after adding the source-row access (dp_full) or the settle. Any route that gets
  source rows without a random access (IPC state) adds >= 21.4 ms (hot, contradicted).

**C3. Frame L at the bar** (R1's frame, settle kept; ceiling = 75.95 - copy body). R1's thinnest variant uses actual
selects at L2 plus the 2-sided walk at screen 0.736. It is *under* for the select-minimising parses, e.g. dpcL
48.2 vs 68.46. It is over once any one of the following is charged:
- the psi+LF tables plus (S,Len): 76.4;
- the chase-floor walk: 83.0;
- the realised 2.85 price: 176.9.

So the bar is CONDITIONAL on CA L2 + CA screen + halved tables (about 63.4) together. R1's bar-level pf margin is
parse-dependent; its verdict survives only under realisation pricing.

**C4. Frame R, acquisition from runs** (allowance 72.0 / 133.7). The exact all-parse LB is dp_full R plus the
13.02 table:

| price | LB ms [16 blocks] | ns/run | per-block range | vs 72.0 | vs 133.7 |
|---|---:|---:|---|---|---|
| L1 0.67 (CA) | 43.71 [43.55] | 2.89 | | under | under |
| L2 1.33 (CA) | 59.96 [59.68] | 3.96 | | under | under |
| **RL 2.85** | **88.80 [88.28]** | **5.86** | 5.70-6.05 | **EXCLUDED (+16.3)** | under (-45) |
| L3 4.45 | 119.03 [118.24] | 7.86 | 7.61-8.14 | EXCLUDED | under (-15) |

Additional charges not in the LB:
- *Source index.* Nearest-earlier reach needs an index of all earlier positions: n inserts cost >= 140.5 ms even at
  L1, alone over both allowances. A held-only index (phrase starts and steps) reaches strictly less. The LB is optimistic
  for it.
- *Walks.* The frame-R-optimal parses' own 2-sided walks (W_2 = 0.103 n / 0.089 n) make them 149.6 / 201.5 ms at the
  realised price: over both allowances. With the walks at the STOP screen price they are 104.2 / 132.4: under
  break-even.
- *IPC-state route* (no walks, 1 access per crossing): + hot state 21.4 gives 69.6 at L2 (CA twice) and 99.0 at RL.
  With the residency-consistent DRAM state (R1, 580.7) it is >= 619 at every price.
- *Not charged (favourable):* crossing detection, Len determination, index queries beyond 1 access, per-phrase
  mispredicts (3.65 ns; about 8.6 ms at RL copy counts).

**Non-rank routes** are unchanged by this premise: kempa-lz STOP, Policriti-Prezza STOP, the SA-sample text order
(91.5 > 72.0), Phi-certificate STOP (DE:134).

**P9/P10 realisation.** Every select, walk step and search here is an interval-walk-type event in one dependent chain
per block (Claim D). Pricing it at one MLP hop is CA. The admissible column uses >= 2.85 (P9.3). No band records are
used. Per-phrase handling, the analogue of P10's per-band cost, is left uncharged and would only widen the exclusions.

## Verdict
**IMPOSSIBILITY (scoped).** Scope: 10 GB/s, pf. Covers every parse in the one-sided gap-arithmetic class (any
boundaries, sides, sources, steps). Uses exact laws B1-B2, 16 Wikidata blocks (8 held-out) and the 0.5.35 i9 sheet.

1. **Forced selects below 11.07 ms: no parse rule does it.** Select-minimising rules (dodge, dp0) cut forced selects
   17%, to 0.7125 r = 14.35 ms. The W1 floor (14.43 ms x1 exact) forbids R1's needed 0.55 r. In any case forced is
   the wrong objective: actual selects are >= r - 1 per block (B2). In the consistent frame (C1) the ceiling is
   0.98 ms, or negative.
2. **Acquisition within the allowance: none at 10 GB/s.** The frame-R all-parse LB is 5.83-5.86 ns/run at the
   realised 2.85 (per block 5.70-6.05) against 4.76. It fits only at contradicted L1/L2 MLP prices, which also need an
   n-insert index (>= 140.5 ms) or the shorter held-only reach.
   - Frame L: consistent LB 29.5-29.9 at L1 and 42.2-42.6 at L2 against 28.92.
3. **Break-even (8.83 ns/run; frame-L bar): CONDITIONAL only.** Every fitting combination uses at least one STOP
   screen-nav price, a residency-contradicted hot state, or L2 MLP inside one chain. There is no mechanism.

**For the principal:**
- B2 is a parse-, order- and source-independent floor of r - 1 selects per block for gap arithmetic (ledger item 14).
- C1 is an omission in R1's ceiling: the CRC/settle floor.
- R1's forced-select argument and its bar margin are parse-dependent. The verdicts stand on B2 and realisation
  pricing.

## Replay (from `rounds/R5/parse-vs-ranks/`; scripts append, so delete out/*.jsonl first)
```
python3 small_law.py 12 2; python3 small_law.py 8 3; python3 small_law.py 6 4          # > out/small_law.txt
python3 pvr.py 47 75 132 214 >> out/pvr.jsonl; python3 pvr.py 359 376 389 425 >> out/pvr.jsonl
python3 pvr.py 22 159 188 198 >> out/pvr_ext.jsonl; python3 pvr.py 235 279 297 369 >> out/pvr_ext.jsonl
python3 price.py > out/priced.md; python3 price.py out/pvr.jsonl out/pvr_ext.jsonl > out/priced16.md
python3 dp_prices.py 47 75 132 214 >> out/dp_prices.jsonl; python3 dp_prices.py 359 376 389 425 >> out/dp_prices.jsonl; python3 dp_prices_sum.py
python3 dp_frameR.py 47 75 132 214 >> out/dp_frameR.jsonl; python3 dp_frameR.py 359 376 389 425 >> out/dp_frameR.jsonl
for g in "47 75 132 214" "359 376 389 425" "22 159 188 198" "235 279 297 369"; do python3 dp_full.py $g >> out/dp_full.jsonl; done; python3 dp_full_sum.py
python3 walk_R.py 47 75 132 214 >> out/walk_R.jsonl; python3 walk_R.py 359 376 389 425 >> out/walk_R.jsonl; python3 walk_R_sum.py
$HOME/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean lean/FirstVisit.lean
```
Each call takes under 30 s and handles at most 4 blocks. Analysis oracles are used for counting only.
