# R1 / group-motion-lcp — Group motion law and LCP-interval sharing with monotone resume

Status: CHECKPOINT 4 (C233 law checks + LZ77-group counts final; LZ77-induced variants STOP; group-aligned parse V5 priced on C233: +12.21 ms pf / +18.10 ms direct at >= 64 B with FREE parse, leader start and break levels; constructor allowance 4.30 / 7.78 ns per taken phrase; pricing of the free items in progress). 2026-12-24. Build-free.
Raw outputs and scripts: `rounds/R1/group-motion-lcp/`.

## Question
Can a decoder emit each shared prefix of an LCP interval once and resume each member strand by rank
arithmetic on whole groups (groups of rows moved together through run space by psi / LF, split only at
L-run boundaries, images kept as sorted lists), with charged work scaling with compressed structure (runs r,
groups, splits) rather than per-row probing of n or m rows?

## Mechanism (exact) — laws (checkpoint 1; proofs sketched, numeric checks pending)

Conventions as BRIEF section 1. Heads = rows h with h = 0 or L[h-1] != L[h] (r of them). Phi cuts =
times sa[h], h a head (the Phi parse, census-text L3).

- **G1 (psi motion of a group).** G = [a,b) inside F-bucket c. psi(G) = the occurrence ranks
  a-C[c] .. b-1-C[c] of c in L (stable sort), order preserving. psi(G) is an interval iff psi(a) and
  psi(b-1) lie in the same maximal L-run. In general psi(G) = one piece per c-run it meets.
- **G2 (LF motion of a run).** An L-run [s,s+w) of c maps by LF onto [C[c]+rank_c(s), +w): never splits.
- **G3 (LCP sharing).** If lcp[y] >= l for a < y < b then all rows of [a,b) spell the same l bytes and
  psi^i is order preserving on [a,b) for i <= l.
- **G4 (pair persistence = remaining Phi phrase).** For adjacent x, x+1 with lcp[x+1] >= 1:
  psi^j(x+1) = psi^j(x)+1 for j = 1..J iff none of psi^1(x+1) .. psi^J(x+1) is an L-run head.
  Proof: psi(y+1) is the next c-occurrence after psi(y) (stability), so it equals psi(y)+1 iff
  L[psi(y+1)-1] = c, i.e. psi(y+1) is not a head; F[psi^{j-1}(x)] = F[psi^{j-1}(x+1)] for j <= lcp by G3.
  Hence the break level brk(x) = (next Phi cut strictly after sa[x+1]) - sa[x+1], and brk(x) <= lcp[x+1]+1.
- **G5 (no merge inside a group).** While the members of G share >= 1 byte at level i, the pieces of
  psi^{i+1}(G) are at least those of psi^i(G): the gap rows between two pieces start with the same byte,
  so their images are c-occurrences lying between the two pieces' images.
- **G6 (piece formula).** For an LCP interval G = [a,b) of depth l and i < l:
  pieces_i(G) = 1 + #{x in [a,b-1) : brk(x) <= i}. Motion work (one run-space move per piece per level):
  **PS(G) = sum_{i<l} pieces_i = l + sum_{x in [a,b-1)} max(0, l - brk(x))**.
  Band-space work (a piece needs a move only at levels where it sits in a thin run, i.e. retained):
  PS_band(G) = sum_x #{retained levels i in [s(x), l)}, s(a) = 0, s(x) = brk(x-1).
- **G7 (rigid groups are invisible to Open's band coordinates).** A piece at level >= 1 is a block of
  consecutive rows with one L byte, so it lies in one maximal L-run: either all its rows are retained or
  none. Rigid members therefore have identical Open return times; the group is a twin set.

Consequence to test: group rigidity is the minimum over internal pairs of the remaining Phi-phrase length,
so an LCP group is never more rigid than its best twin pair (#283) or Phi phrase (#119); after the first
break, sorted-list motion costs one move per member per level. Measurement decides whether sharing
(k members per group, groups shared by several copy targets) makes PS(G) small per served byte.

## Exactness
(checkpoint 2) `gm.py` law checks on S12 (fit 47,120,194,85,5,41; held-out 359,367,305,321,399,387):
G4 brk formula vs explicit psi^j adjacency on 48,000 random pairs: 0 mismatches; bound brk <= lcp+1: 0
violations; G6 piece formula vs explicit pieces of psi^i(G) on 2,400 random LCP groups (k <= 400, l <= 300):
0 mismatches; G3 order preservation asserted on every level of those groups; G1 (interval iff same run) on
24,000 random one-bucket F-intervals: 0 mismatches.

## Counts
(checkpoint 2, S12, `gm.py` + `agg.py`, raw `group-motion-lcp/s12.jsonl`, `s12.agg.txt`, `s12.perblock.txt`)
Groups = LCP interval at depth l of each greedy LZ77 copy phrase (t, l) (the group the copy target shares
its l bytes with; its source is always a member). Served = LZ77 targets mapped to the group.
| copy phrases >= | 16 B | 64 B | 256 B |
|---|---:|---:|---:|
| phrases / bytes share of n | 53,866 / 0.917 | 29,894 / 0.842 | 10,984 / 0.636 |
| Open visits inside served phrases / m | 0.481 | 0.389 | 0.255 |
| distinct groups; sharing factor (served per group) | 42,767; 1.260 | 23,982; 1.247 | 9,343; 1.176 |
| groups serving exactly one phrase | 85.1% | 85.5% | 87.3% |
| mean group size k (members) | 25.9 | 13.4 | 8.5 |
| rigid share of group depth (one piece) | 0.530 | 0.544 | 0.558 |
| psi-level PS per served byte (rigid + post-break) | 2.391 (0.828 + 1.563) | 2.240 (0.831 + 1.409) | 2.153 (0.844 + 1.308) |
| psi-level PS, served-only pruning, per served byte | 0.898 | 0.896 | 0.904 |
| band-level PS_band / visits saved (full-group monotone resume) | 1.927 | 1.669 | 1.341 |
| band-level PS_band_served / visits saved (served-only pruning) | 0.925 | 0.918 | 0.903 |
| net sharing saving (visits - PS_band_served - jumps) / m | -0.0015 | +0.0110 | +0.0170 |
| source-rigid visits / visits saved (= twin territory) | 0.678 | 0.730 | 0.807 |
Per block (>= 64 B): PS_band/vis 1.34-3.75 (every block > 1); PS_band_served/vis 0.871-0.966; net sharing
-2.2% .. +4.5% of m; psi-level PS per served byte 1.99-2.69 (every block > 1).

## Charged budget
(checkpoint 3, provisional) C233 corpus (`c233.agg.txt`, `ceiling.out`, `ceiling_opt.out`): with LZ77-induced
groups the pre-pass (V2) nets +0.32 ms pf / +1.71 ms direct at >= 64 B before detection, and the optimised V2
(multi-served groups only, leader writes output directly) +3.19 / +4.66 ms: below the bars 8.05 / 10.58 in every
threshold. psi-level motion (V1) needs <= 0.405 ns per lookup (served-only, 0.904 lookups/B) vs 0.450 fastest
measured: STOP. Group-aligned greedy parse V5 (`greedy2.py`, `greedy2_price.py`, C233 `g2.price.txt`): at >= 64 B 47,601
groups, 966,101 taken phrases, 918,500 non-leaders (0.674 n bytes, 0.2417 m visits, rigid 0.2051 m).
Exact value (chase 4,843,541 x h + spell 5,741,223 x 1.1225 + long 793,715 x 9.428) 20.87 ms pf; minus
jumps/detection/copies 5.90 and bytes 2.77 = +12.21 ms pf (margin +4.16 over 8.05), +18.10 ms direct (margin
+7.52 over 10.58); fit +11.53 / held +12.86 pf. At >= 16 B negative (-8.32 pf). CONDITIONAL on FREE: parse,
group intervals, leader start state, break levels sp; pricing of those items follows.

## Verdict
(pending)

## Replay
(pending)
