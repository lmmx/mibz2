# R1 inventor: phrase-end-ranks (ranks at phrase ends without the chase)

Status: RUNNING, checkpoint 2 (laws verified on 24 blocks, counts in; pricing next). Build-free. Scripts/raw outputs: `rounds/R1/phrase-end-ranks/`.

## Question
The typed-hole campaign concluded copy decoding needs the rank (row) at each phrase end -- "the chase's own
output" -- and that a constructor must cost < 83.3 ms x1 on 10t_direct (census-text repriced: 14.3 ns/end at
measured z; 58.1 ms / 10.0 ns on 10t_par_fused). Changed premise attacked here: choose a parse whose phrase
ENDS fall on rows whose ranks are structurally known without the chase (run heads, thin-run boundaries, band
starts, F-bucket boundaries, LF images of run heads in run space), or whose resume rank is computable from
the source's by run-space arithmetic, or whose decoding order is not text order (bidirectional macro scheme
resolved in run space).

## Plan
1. Read stops-ledger + census-text (done) and the specific sources for copy decoding/oracle pricing.
2. Formalise: what a copy decoder needs at a phrase end = (a) the next row isa[b] to resume, (b) the text
   position of the source, (c) length. Separate "rank known" from "time known" (the true obstruction may be the
   TIME (text position) of a structural row, not its rank).
3. For each structural class C (run heads, thin boundaries, band starts, F-bucket boundaries, LF(run heads)):
   derive the best parse whose cuts are restricted to times {sa[c] : c in C}; count phrases, copy lengths.
4. Price acquisition: what does it cost to know, for each class row, its TEXT POSITION (or the copy source)?
5. Bound / construct; verdict.

## Mechanism (exact)
Frame (holes.py `copies(oracle=True)`, branch e7c6cb45): the copy oracle sits in **Links -> Output**: Open's
construction (pass1..wire) is kept and paid outside the hole; chase + spelling are replaced by z copies, each
charged one chase hop + `word_copy_le64_avx2`, plus `word_copy_chunk32_byte` per byte. With the measured
z = 5,824,154 the free-oracle net is 66.15 pf / 93.90 direct and the constructor ceiling (net - bar) is
**58.10 ms pf / 83.32 ms direct = 10.0 / 14.3 ns per phrase end** (map/census-text s0.2, oracle_value.md).

A tour-resuming copy decoder needs, per phrase i: (E) its end row x_{t_i+l_i} (to resume / to find the next
source by rank), (S) its source time s_i, (Len) its length l_i. Restricting cuts to a structural row class C
(run heads, tails, thin boundaries, retained rows, width-1 runs, psi-piece starts LF(heads), F-bucket starts)
makes the ROW SET known, but not which element of C a given phrase ends on: that is the time order of the used
cuts, i.e. the first-return map of psi on the used cut set. Three acquisition families are examined:
(F1) arithmetic resume from the source path (twins / gap arithmetic), (F2) identification of the end row from
decoded context, (F3) induction of psi onto the cut set (elimination). Draft lemmas: G (gap law), X (crossing
lower bound), J (twin-break jump), K (context length). Details below as they are checked.

## Exactness
(pending)

## Counts
Samples: S1 = census 12 (fit 47 120 194 85 5 41; held 359 367 305 321 399 387), S2 = disjoint 12 drawn with
seed 2412 (fit 81 118 3 164 53 180; held 311 333 293 423 377 415). Raw: `phrase-end-ranks/pe12.jsonl`,
`pe12b.jsonl`; totals `pe12_aggregate.txt`, `pe12b_aggregate.txt`. Laws G1, G2, X, J hold at every offset of every
LZ77 copy in all 24 blocks (S1: 310,775 copies, 10.80M offsets; J on 141,251 twin-start phrases).

| quantity (S1 / S2) | S1 | S2 | x1 (n-scaled) |
|---|---:|---:|---:|
| LZ77 copies; copied bytes | 310,775; 10,798,899 | 308,230; 10,798,697 | z = 5,824,154 |
| crossings along copies (nearest-in-rank source) | 1,079,811 (3.47/copy, 0.100/B) | 1,069,057 (3.47, 0.099/B) | ~20.8M |
| forced crossings (min-side H_in/T_in, any source) | 706,275 (0.654) | 687,324 (0.643) | ~13.5M |
| end step is a crossing | 310,764 / 310,775 | 308,227 / 308,230 | |
| crossing source positions that are LZ77 cuts | 0.269 | 0.264 | |
| twin-prefix share of copied bytes | 0.548 | 0.556 | |
| >= 64 B: crossings per phrase / per byte | 6.16 / 0.0202 | 6.24 / 0.0207 | |
| closure: LZ77 cuts + crossing source positions | 2.675 z | 2.703 z | ~15.6M |
| zero-crossing two-sided parse: copies; stepped | 1.56 z; 0.260 n | 1.53 z; 0.252 n | |
| self-consistent, end held: copies; stepped | 1.49 z; 0.320 n (2.42 m) | 1.45 z; 0.321 n | stepped ~67.2M |
| self-consistent, start+end held: copies; stepped | 1.48 z; 0.338 n (2.55 m) | 1.45 z; 0.340 n | stepped ~71.1M |
| LZ77 cut-row set: components / rows | 0.728 | 0.729 | ~4.24M components |

Class-restricted copy parses (copies must END on a row of the class; elsewhere stepped), S1 (S2 within 1-4%):

| class | % of LZ77 cuts (base % rows) | copies / z | stepped / n | stepped / m |
|---|---:|---:|---:|---:|
| run head | 67.31 (7.58) | 0.864 | 0.0612 | 0.462 |
| run tail | 65.97 (7.58) | 0.846 | 0.0867 | 0.655 |
| run boundary | 76.80 (9.73) | 0.900 | 0.0368 | 0.278 |
| thin-run boundary | 75.58 (9.04) | 0.894 | 0.0402 | 0.304 |
| Open retained | 85.62 (13.24) | 0.956 | 0.0133 | 0.101 |
| width-1 run | 56.47 (5.42) | 0.802 | 0.1396 | 1.054 |
| psi-piece start LF(head) | 65.28 (7.58) | 0.889 | 0.0573 | 0.433 |
| F-bucket start | 0.11 (0.01) | 0.003 | 0.9884 | 7.466 |
| (unrestricted) | 100 | 0.997 | 0.0001 | 0.001 |

Reading: restricting phrase ends to a structural class is cheap in VALUE (retained rows: 4.4% fewer copies and
1.3% of bytes stepped; run heads: 6.1% stepped). The class was never the obstruction; acquisition is.

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
