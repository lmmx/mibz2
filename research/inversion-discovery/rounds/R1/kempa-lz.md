# R1 kempa-lz: sublinear BWT -> LZ77 / SA-sample machinery, priced on Wikidata parameters

Status: **COMPLETE (2026-12-24 ~16:45Z). Verdict: STOP** (scoped price bound, below). Build-free: Python 3 +
numpy on the shared captures, one core-Lean lemma file. Owner of this file: kempa-lz inventor.
Pins: master 9792490c (BRIEF); captures `data/wikidata/` (manifest.tsv), loader `tools/blocks.py`; census-text
helpers `map/census-text/ct.py` (read-only import: `lpf`, `greedy`, `lex_parse`, `sparse_table`); prices
`map/prices/price_body.py` + cost map 0.5.35 (`research/cost-map/plan.py`); budgets `map/prices/holes.json`
(holes.py e7c6cb45) and map/census-text.md s0.2. Paper: arXiv:1712.04886v8 (20 May 2019), text extracted with
pdftotext into the session scratchpad (not committed); section/theorem numbers below are v8's.

## Question
Kempa (SODA 2019) converts the RLBWT to LZ77 in O(n/log_sigma n + r polylog n); Kempa-Kociumaka add BWT-run
bounds, string synchronising sets and compressed SA construction. Extract the subroutine(s) that would give a
copy decoder what it needs (SA samples at run boundaries / phrase ends, with ranks), count their exact
operations on our parameters (per block n ~ 9e5, r ~ 6.5e4), price them, compare with #4007's 0.35 probes per
row, and deliver a scoped price bound or a simplified variant that clears the budget.
Ceilings used: F1 (keep Open's construction, replace chase + spell with a copy decode): constructor of parse
and phrase-end ranks < **83.32 ms direct / 58.10 ms pf** (map/census-text.md s0.2, measured z = 5,824,154;
supersedes BRIEF's 85.7). F2 (replace the whole Runs -> Output hole): body < **180.85 pf / 260.99 direct**,
10 GB/s caps 119.16 / 90.72 (map/prices.md s2).

## Mechanism (exact)
Kempa Thm 7.4 (RLBWT -> LZ77 in O(n/log n + r log^9 n + z log^9 n)) is a pipeline of four subroutines:
- **S1 = Thm 5.1 SA/ISA support** (parameter tau1; paper log^2 n). (a) tau-run starts R_tau = {i : LCS[i] < tau}
  where LCS[i] = common LEFT context of rows i-1, i (s3.3, Lemma 3.4: 0 at a run head, else LCS[LF i] + 1);
  built by Q_j = Psi(Q_{j-1}) \ Q_0 from the r run starts, |R_tau| <= r tau, then sorted. (b) LF^tau at every
  tau-run start (tau LF queries each: the tau^2 r log(r tau) term). (c) n/tau iterations of LF^tau from the
  sentinel give text-position samples, sorted into L_SA (by row) and L_ISA (by text position).
  Queries: ISA[j] = ceil(j/tau)tau - j LF steps from a sample; SA[i] = Delta < tau LF steps + Delta+1
  membership tests.
- **S2 = s7.3 PSV/NSV support** (block size beta; paper log^6 n): minimum SA per row block via the "only r beta
  distinct blocks up to shift" lemma (SA queries in the windows that cross run boundaries) and each block's
  LF-distance through the s6.2 RMQ over ISA samples at irreducible positions; a query = in-block SA scan + RMQ
  + target-block scan.
- **S3 = tau3-run names** (paper log^4 n): labelled tau3-runs, LSD-sorted, for LCE tau3 symbols at a time.
- **S4 = lazy LZ77**: per phrase ISA[j], PSV/NSV(ISA[j]), two LCEs (Lemma 7.2), j += max(1, l).

What a copy decoder needs is S1's samples and its queries: ISA at phrase starts (= ranks at the previous
phrase end), SA at run boundaries (s6.2 "list Q", the r-index toehold samples). **Every text coordinate in the
paper originates in one walk, S1c: n/tau LF^tau steps from the single toehold** (the sentinel; for bzip2 the
primary row p, walked FORWARD by Psi^tau as in #4007, LTA THEORY: no sentinel, no sort, no closure test).
The decoder-relevant core is therefore the **labelled fixed-power walk** W_tau: discover the K_tau cuts of
Psi^tau, record a displacement (and a tau-byte word) per piece, walk ceil(n/tau) dependent queries from p,
emit the words, settle RLE1 + CRC. S2-S4 compute an LZ77 parse, which a decoder does not need once W_tau has
emitted the text: for decoding they are pure overhead (A below prices them anyway).

Simplified variants examined (each a changed premise relative to #4007, which already tested S1 in time order):
- V1 (F1) phrase-start ranks only: unlabelled Psi^tau pieces + walk + residual single steps to each LZ77
  phrase start; sources and lengths left uncharged (generous: the ceiling had to pay them).
- V2 (F2) streaming discovery: process Q_j in row-sorted waves (merge against the per-byte run lists, one
  sigma-way distribution per wave) so a cut costs one radix-pass item (2.90 ns) instead of an L3 gather.
- V3 (F2) entropy-coded walk structure with free decoding, to test whether any tau fits the i9's 256 KiB L2.
- V4 synchronising-set anchors (KK STOC 2019): sync positions as a context-consistent retained set.
- V5 lanes: start Psi^tau lanes at anonymous rows to turn the dependent walk into MLP throughput.

## Exactness
- **LCS recursion** (pointer doubling along LF from L alone, kempa_counts.lcs_left) checked against direct
  left-context comparison on the oracle text: 0 mismatches in 51,000 random rows (3,000 x 17 blocks).
- **K_tau = Kempa |R_tau| = #4007 |D_t|** (independent code, mirror orientation): 233-block K_16/n 0.19567 vs
  LTA README 0.19538 fit / 0.19598 held; K_32/n 0.27764 vs 0.27643 / 0.27885; translation-only 32-step 0.27042
  vs 0.2689 / 0.2719. Kempa's own construction does sum_{j<=tau-2}|Q_j| = 0.97 K_16 Psi queries (17 blocks).
- **Row form of Kempa Lemma 2.2** (used in V4): for every non-head row x, lcp[LF x] = lcp[x] + 1; checked on
  blocks 1 and 218: 848,747 + 833,599 non-head rows, 0 violations.
- **Residuals**: with samples at multiples of tau, phrase-start ISA and SA queries walk (tau-1)/2 steps on
  average; measured within 0.3% for LZ77 starts, lex starts, lex sources and run heads, tau = 2..64.
- **Lanes lemma** (Lanes.lean, core Lean 4.37.1, 0 errors/warnings): a Psi^tau lane started at time s visits
  s + j tau, which is a sample time iff s % tau = 0 (`lane_hits_needed_iff`); a lane with s % tau != 0
  contributes 0 samples however long it runs (`lane_useless`, `neededCount_eq`). Since only p has a known time,
  W_tau has either one dependent chain of ceil(n/tau) - 1 steps or lanes whose useful work is the fraction of
  starts with residue 0 (1/tau for residue-blind starts, i.e. >= n total steps for n/tau useful ones). Model
  assumption (stated, not proved): rows carry no time information except through walks from p.
- **Primary / periodic / RLE1 / CRC / malformed**: the forward walk from p emits the marked pre-RLE1 sequence
  for any column, including periodic T = u^k (the Psi cycle of length n/k is traversed k times; LTA THEORY's
  bbbbaaaa example); Kempa's backward walk from $ would need the LF^n(p) = p closure test, so only the forward
  orientation is admissible. All 233 captured blocks are primitive (census-text s0.8). RLE1 + CRC are a
  sequential settle after W_tau (priced: 14.50 ms pf). A copy decoder (V1) must carry RLE1 state across cuts:
  0.081% of LZ77 cuts fall inside a pattern (census-text s0.9). p >= n is rejected before the walk; CRC
  mismatch and RLE1 overrun surface in the settle exactly as today.
- **Counterexamples to the paper's premises at these sizes**: (1) sublinearity needs K_tau << n, i.e.
  n/r >> tau: here K_tau/n >= 0.088 for every tau >= 2 and K_16 = 1.54 m (more pieces than Open has visits);
  the r tau bound is loose (K_16 = 0.169 r tau) but irrelevant. (2) s7.3 assumes blocks reach run boundaries
  fast: mean LF-distance 94.2 steps at beta = 8 because long repeats carry no run heads (h mean 235.6).
  (3) Kempa's own parameters are not instantiable: beta = log^6 n = 6e7 > n, tau1 = log^2 n = 391 makes
  R_tau ~ n.

## Counts
Scripts/raw: rounds/R1/kempa-lz/ (kempa_counts.py -> counts18.json, summary17.txt; kempa_K233.py ->
K233-fit.tsv, K233-held.tsv; summarize17.py -> summary17.txt; price_kempa.py -> price_kempa.out/.json;
Lanes.lean -> lean-check.out, empty = 0 errors, 0 warnings).

C1. Kempa tau-runs K_tau = |R_tau| = labelled pieces of LF^tau, ALL 233 blocks (n 209,697,662, r 15,141,602):
| tau | 1 | 2 | 3 | 4 | 6 | 8 | 12 | 16 | 24 | 32 | 48 | 64 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| K/n | .0722 | .0881 | .0991 | .1088 | .1266 | .1422 | .1703 | .1957 | .2390 | .2776 | .3421 | .3958 |
| KT/n (translation only) | .0722 | .0881 | .0991 | .1087 | .1262 | .1413 | .1675 | .1909 | .2325 | .2704 | .3341 | .3866 |
| K/(r tau) (Kempa bound tightness) | 1.000 | .610 | .457 | .377 | .292 | .246 | .197 | .169 | .138 | .120 | .099 | .086 |
| (K + n/tau)/n | 1.072 | .588 | .432 | .359 | .293 | .267 | **.2536** | .2582 | .2807 | .3089 | .3630 | .4115 |
| K/m (Open visits) | .570 | .695 | .782 | .859 | .999 | 1.123 | 1.344 | 1.544 | 1.887 | 2.191 | 2.700 | 3.124 |
K_12 = 0.170 n = 43.1x Open's bands (827,858 = 0.00395 n): a fixed power has ~40x the pieces of Open's induced
(first-return) map and, at its optimum, 2.0x Open's step count (0.2536 n vs m = 0.127 n).

C2. Residual walks (17 blocks: census-text FIT+HELD 47 120 194 85 5 41 359 367 305 321 399 387, plus 1 69 148 218
311; n/r 13.76, n/z 35.92): mean (tau-1)/2 within 0.3% (summary17.txt) for every query class above.

C3. Kempa s7.3 (17 blocks): h(x) mean 235.6 LF steps; block LF-distance mean 126.9 / 94.2 / 71.8 / 56.7 / 42.3
at beta = 4/8/16/32/64 (zero share 11.7-27.8%); rows within beta-1 of a run head (SA values needed for the
boundary-window minima) 0.141 / 0.182 / 0.226 / 0.276 / 0.339 n.

C4. Synchronising sets (KK definition, random tau-mer IDs, periodic tau-mers excluded; 17 blocks): |S|/n = 0.397
/ 0.219 / 0.118 / 0.061 at tau = 4/8/16/32 (= 2/(tau+1) within 1%); |S|/m = 0.918 at tau 16. Membership depends
on the 2tau-byte RIGHT context, whose row classes number d_2tau/n = 0.086 / 0.123 / 0.182 / 0.274 (233-block
d_k/n: d8 .0849, d16 .1218, d24 .1536, d32 .1817, d48 .2326, d64 .2759, d96 .3533).

C5. #4007 comparison: its one-pass 16-step count is 0.35136 probes + 0.54704 rank ops per row; the probe floor of
the same structure is (K_16 + n/16)/n = 0.2582, and the best tau gives 0.2536. #4007 sits within 1.39x of the
floor in probes (its extra 0.093 n are seed initialisations); its STOP is structural, not an implementation loss.

## Charged budget
Prices (ns_10t, cost map 0.5.35 via plan.py, map/prices.md s4): rand_hop_mlp_open_l2 1.33 (i9p:4961),
rand_hop_mlp_open_l3 4.45 (i9p:4968), rand_hop_l2_128k 3.91 (i9p:4912), rand_hop_l3_1m 21.27 (10 threads,
i9f:6; 1T 10.32), radix_pass_4b 2.90 (i9p:5111), pass1_thin_run 0.86 (i9p:5167), word_copy_le16 0.52
(i9p:4975), word_copy_chunk32_byte 0.017 (i9p:4989); psum_avx2 0.296/run is a 1T catalogue price (s5), used
only as an optimistic base. Floors: stores 3.56, CRC 10.09, fused settle 0.24 x 60.427 = 14.50 (pf).
Working sets: the i9 L2 is 256 KiB (s6). A walkable Psi^tau needs the cut set plus a destination per piece:
plain layout (n-bit bitmap + 20 bits/piece) 303 KiB at tau = 2, 529 KiB at 16; entropy-optimal
(K log2(e n/K) + KT log2(KT/e) bits) 191 / 215 / 236 KiB at tau = 2/3/4 and >= 274 KiB for tau >= 6.

**A. Kempa Thm 7.4 as written, smallest practical parameters (tau1 = 16, beta = 8, tau3 = 16)**: 23.64 n
probes = 67x #4007 (S1 4.93 n, S2 6.78 n, S3 6.26 n, S4 5.67 n = 204 probes per phrase); at the L2-MLP price
(itself inadmissible) 6,592 ms x1 vs 180.85. STOP by arithmetic.

**B. F1 = V1, phrase-start ranks (Open's construction kept; ceiling 83.32 direct / 58.10 pf).** Probes =
KT_tau + n/tau + z (tau-1)/2; minimum **0.3623 n at tau = 6 = 13.04 probes per phrase end**. Break-even price
**1.097 ns/probe (direct), 0.765 (pf)**, below every random-access price whose working set holds the structure
(L2-MLP 1.33 needs <= 256 KiB, violated; L3-MLP 4.45). At 1.33 for every probe: 101.0 ms (1.21x the direct
ceiling, 1.74x pf); admissible (stream 2.90 discovery, L3-dependent 21.27 walk, L3-MLP 4.45 residuals):
**>= 589.3 ms (tau 16) = 7.07x**. Sources and lengths are not even charged. STOP for every tau.

**C. F2 = labelled walk W_tau (V2 + V3 + V5), Runs -> Output, pf bar 180.85, 10 GB/s cap 119.16** (ms x1):
| scenario | what is assumed | best tau | body |
|---|---|---:|---:|
| OPT (refuted) | every probe incl. the dependent walk at L2-MLP 1.33; base 0.296; records, labels free | 12 | 88.9 |
| L2-gated (V3) | entropy-coded structure, free decoding; L2-dependent 3.91 walk if <= 256 KiB, else L3-dependent | 4 | **253.5** |
| MLP (CONDITIONAL, V2+V5) | stream 2.90 discovery; walk at L3-MLP 4.45 by >= 3-way cross-block interleave | 16 | **236.6** |
| DEP (admissible) | stream 2.90 discovery; single-toehold walk at L3-dependent 21.27 (10T) | 32 | 403.3 |
| DEP-1T latency | as DEP with the 1T latency 10.32 | 16 | 313.5 |
Shared verdict (price_body.verdict) for the most favourable non-refuted body (MLP, tau 16: base 13.0 +
discovery 119.0 + walk 58.3 + labels 21.3 + words 6.8 + stores 3.56 + settle 14.50): **pf 236.56 vs 180.85
(margin -55.71), wall 126.17 ms x4 = 6.65 GB/s; direct 279.78 vs 260.99 (margin -18.79), 5.58 GB/s.**
tau = 5 (no 233-block K_5): K_5 >= K_4 and n/5 L2-dependent hops give >= 212.5 ms. The single passing
scenario, OPT, needs MLP throughput on the one dependent chain, which the lanes lemma refutes (lanes from
anonymous rows cost >= n total steps: >= 279 ms at 1.33), and L2 residency, which fails for every tau >= 6.
Break-even uniform probe price for F2: 3.06 ns (bar), 1.90 ns (10 GB/s cap).
Conditional allowances (labelled): MLP walk (requires >= 3 blocks in flight per core; at >= 0.5-3 MB per block
this spills the 20 MB L3); entropy-coded structures with free decoding (V3); streaming discovery at one
radix-pass item per cut, ignoring the per-wave run-list scans (V2). Each is in the mechanism's favour.

**D. Scoped bound: which part of the polylog is unavoidable at n/r = 13.85.** In Thm 5.1's
O((n/tau)(log(r tau) + log(n/tau)) + tau^2 r log(r tau)): the log(r tau) per query (bitmap rank directory), the
sample sorts (time order) and the tau factor of tau^2 r (chain sliding windows, #4007; streaming waves, V2) are
avoidable. **Unavoidable: K_tau cut discoveries (>= 0.088 n for every tau >= 2) and ceil(n/tau) walk steps that
form one dependent chain from p**, plus (tau-1)/2 residual steps per phrase start if a copy parse is used. All
of s7.3-s7.4 (PSV/NSV, names, LCEs) is avoidable for decoding and adds 18.7 n probes as written. Floors:
**min_tau (K_tau + n/tau) = 0.2536 n** (decode) and **0.3623 n** (phrase-start ranks), against Open's m = 0.127 n
visits over 0.004 n bands. Priced at admissible 10T prices the decode floor is >= 236.6 ms (conditional) /
>= 253.5 ms (L2-gated) / >= 313.5-403.3 ms (dependent walk) vs 180.85, and the phrase-end-rank floor
>= 589.3 ms vs 83.32 (break-even 1.10 ns/probe).
V4 (sync sets): |S| matches Open's density at tau = 16 (0.92 m), and a first-return map on S could use
anonymous anchors (the lanes lemma concerns fixed powers only). But membership is a RIGHT-context property:
its row classes need the boundaries lcp < 2tau (d_32 = 0.182 n at tau 16). In row space lcp is free only at
run heads after explicit comparison (irreducible: sum 2.055 n symbols = 16x Open's m, census-text s0.6); every
other row satisfies lcp[x] = lcp[h] - k with h = LF^k(x) the first run head along LF (Kempa Lemma 2.2), and k
averages 235.6 steps (C3). So the classes cost >= 0.18 n boundary discoveries plus the irreducible
comparisons before any return map exists: more than W_tau's K_tau at the same tau. STOP at acquisition.

## Verdict
**STOP (scoped price bound).** Scope: every decoder whose text coordinates come from walks of a fixed power
Psi^tau (or LF^tau) from the single toehold p, i.e. Kempa s5.1-s7 and #4007, with or without an LZ77/lex
copy stage, with K_tau, residuals and working sets as measured on Wikidata x1 (n/r = 13.85). F1 fails at any
admissible probe price (break-even 1.097 ns direct); F2 fails at every 10T price consistent with the measured
structure sizes (best conditional 236.6 ms pf vs 180.85) and cannot reach the 10 GB/s cap (119.16) unless every
probe costs <= 1.90 ns. Reopen only with a changed premise: (i) several rows of known time per block with a
known residue mod tau (multiple toeholds); or (ii) an induced (variable-length) power whose pieces stay near
Open's 0.004 n while its steps fall below 0.127 n; or (iii) a corpus with n/r >= ~50, where K_16/n would be ~0.05 if K/(r tau) stays near the measured 0.169.
**Single most informative next step:** none in this family; hand the unavoidable core (K_tau + n/tau with the
single-chain lemma) to the visit-lower-bound lane as a candidate lower-bound statement for "fixed-power
sampling" decoders, and price any later sampling idea as an induced map, not a fixed power.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/kempa-lz
python3 -B kempa_counts.py counts18.json 47 120 194 85 5 41 359 367 305 321 399 387 1 69 148 218 311   # ~35 s
python3 -B kempa_K233.py K233-fit.tsv fit && python3 -B kempa_K233.py K233-held.tsv held               # ~27 s each
python3 -B price_kempa.py > price_kempa.out                                                            # pricing
python3 -B summarize17.py > summary17.txt                                                              # verified byte-identical
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 Lanes.lean                           # 0 errors
```
