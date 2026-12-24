# R10 resume-acquisition-bound (seed W8-1): P5 as a theorem, or a run-local resume rule

Status: FINAL (2026-12-24), round R10, inventor, build-free. Scripts, raw outputs and the Lean file are in
`rounds/R10/resume-acquisition-bound/`.

**Verdict: STOP** for W8-1 as posed. Neither half delivers:
- **Bound half.** A lower bound is proved: P5 holds as a theorem in model RS-mem. The resume needs at least 1.643
  probes on average, and at least 1 probe on 77.1% of resumes. Priced at the cheapest residency-consistent probe
  this is 2.19 ns per resume, against an allowance of 7.3-12.2 ns. So the proved bound does **not** close row-sparse
  F2.
- **The seed's target statement fails.** The target was ">= f(l) probes, f growing with l". Swap-and-repair fooling
  cannot reach it. Its count is flat in l (1.64 at l = 2-3, 1.99 at l >= 128), and it is confined to the last
  adjacent-lcp window of the copy (Proposition W). The kill condition is met.
- **Constructive half.** No run-local resume rule exists among those tested:
  - co-travel rules succeed on 0, 0 and 0.28% of copies;
  - every rule of radius <= 4096 runs around the held rows is fooled on 63% of copies (scoped IMPOSSIBILITY);
  - the best constructive forms (anchor plus tail walk, at least 15.1 probes; the walk, 25.8) are 1.6-4.7x over the
    allowance.

Row-sparse F2 therefore stays **formally open**, with a sharpened window. A resume mechanism must lie between the
proved 1.64 probes and the affordable 3.4-8.3 probes per resume (L2 / kt16). None is known.

## Question

Row-sparse F2 decoders compute BWT rows only at about z phrase starts and literals. That lets them escape the
first-visit law B2 (R5). They still need z_A = 6.0M non-walk **resume rows** (R7 RANKING, "F2 status" (ii)). After a
copy t <- s of length l, decoding continues at x_{t+l} = isa[t+l].

The open question is whether determining x_{t+l} from the held rows (x_s, x_t, rows at phrase starts) and the runs
provably needs either:
- f(l) dependent run probes; or
- tables of >= P_k pieces (P5, stops-ledger UNTESTED 1, R7 U8).

The alternative is a run-local rule that fixes it from O(1) probes.

## Model

**RS-mem (row-sparse, memoryless resume).** The resume procedure is a deterministic, adaptive probe algorithm with
unlimited free computation between probes.

It receives these **facts** for free, all labelled generous:
- n, p and the byte counts (so C[]);
- the decoded text prefix T[0, t+l), which includes the copied bytes;
- the phrase (s, t, l) itself, with its exact length LPF(t) = l;
- the rows x_u at every phrase start and literal position u <= t;
- x_s, which is granted even when s is not a phrase start.

The R7 per-copy bounds check and parse acquisition are not part of the resume. The procedure has no other derived
memory, which is the defining restriction of a row-sparse decoder.

**Probes.** These are the only access to L. One probe is one cell (W = 0):
- **rank probe** y: returns (start, end, byte, occ_byte(start)) of the maximal L run that holds row y;
- **select probe** (c, k): returns the same record for the run holding the k-th c.

One psi step is one select probe, and one LF step is one rank probe. Probes are counted whether or not they are
dependent. Pricing them at an MLP throughput price is therefore favourable to the mechanism.

**Variants:**
- *index-stable*: the run table is index-addressed, so a fooling column must keep the maximal-run count and every
  other run record;
- *W-window cells* (Pass-1 tables that combine W neighbouring runs): touched sets grow to 2W+3 runs. They are not
  counted separately, because touched runs of different depths sit in unrelated buckets.

**Exactness.** The procedure must be correct on every valid column: a single LF cycle, consistent with the facts.
The stored CRC is not a certificate, because an attacker sets it to match the alternative output.

**Class T (tables).** This is RS-mem plus derived piece tables of psi^k (or LF^k), built from the runs. It is priced
by construction count, not by RS-mem probes.

## Mechanism or bound (exact)

**Lemma S (swap law; Lean, `lf_swap_i`, `lf_swap_i1`, `lf_swap_other`).** Swap two adjacent distinct bytes L[i],
L[i+1]. Then LF' = LF o (i i+1): only the two swapped entries change, and they exchange values. Consequently
psi' = (i i+1) o psi.

**Lemma F (fooling at depth d).** Take a copy (s, t, l) and a path row b_d = x_{t+d} with 1 <= d <= l, where b_d
heads or ends its maximal L run. Let y be its neighbour across that boundary, and suppose:
- (i) time(y) = sa[y] > t + d;
- (ii) T[time(y), time(y) + l - d) = T[t+d, t+l), i.e. the adjacent-row lcp is >= l - d;
- (iii) time(y) + l - d < n.

Then L2 = L with the adjacent swap at (b_d, y) and the following hold:
- the orbit from p is unchanged through time t+d-1;
- at time t+d it moves to y, and it then follows y's old continuation.

Therefore:
- T2[0, t+l) = T[0, t+l);
- every row at a time <= t+d-1 is unchanged, including x_s, x_t and the held phrase-start rows;
- the resume becomes x2_{t+l} = x_{time(y)+l-d}, which differs from x_{t+l} because time(y) != t+d.

The swap splits the cycle into the main part (old times [0, t+d) ∪ [time(y), n)) and the cut-out part
[t+d, time(y)). One repair swap at a run boundary (a, a+1) merges them back into one cycle and restores validity:
- one row of (a, a+1) lies in the cut-out part;
- the other lies on the main part after the protected times (> time(y) + l - d);
- both lie away from b_d, y and p.

The repair touches no row of the new orbit up to new time t+l, so all facts are kept. If additionally
T[time(y)+l-d] != T[s+l] and no earlier position matches l+1 bytes, the phrase stays exactly (s, t, l).

**Theorem R (block-sensitivity bound in RS-mem).** For every exact RS-mem resume procedure and every valid L, the
number of probes made at the resume of copy (s, t, l) is at least bs_A(t, l). Here bs_A(t, l) is the largest number
of Lemma-F fooling depths whose touched cells are pairwise disjoint. The touched cells are:
- the runs of the two swapped rows, and both outer neighbours (a moved width-1 byte can merge into them);
- the repair's runs.

*Proof.*
- Each fooling depth gives a valid L_j consistent with the facts. Every probe answer differs only on probes landing
  in its touched runs, and the resume differs.
- The cells are rows or (byte, rank) pairs. Each probe answer is a function of the run record, which is unchanged
  off the touched runs (Lemma S plus occurrence counts unchanged off the swapped rows).
- A decision tree that is correct on L and on every L_j reads a cell in every touched set. That is Lean `hit`, from
  `agree_eval`.
- Pairwise disjoint sets then force at least bs_A reads (Lean `disjoint_hits_le`, `bs_le_probes`). QED.

The count is rigorous per instance once a disjoint repair exists. In the sample, 23,973 of 24,000 counted fooling
depths have one; the median is about 7,000 candidates, so repairs can be chosen pairwise disjoint. 56 columns were
built in full and verified, including complete disjoint witnesses of up to 7 columns for one copy.

**Corollary P5 (one non-local probe per copy, as a theorem).** At least one probe is needed on:
- 77.1% of resumes, with maximality kept;
- 59.3% of resumes in the index-stable variant.

The mean bound is 1.643 probes per resume (1.020 index-stable). On 63.3% of resumes the forced probe lies more than
4,096 runs from every run of x_s, x_t and x_{s+l}. Hence:

**Scoped IMPOSSIBILITY (local resume rules).** Consider any exact rule that reads, beyond the facts, only runs within
rho runs of the held rows x_s, x_t and x_{s+l}. Such a rule is wrong on at least one valid column, and this happens
on these shares of real copies:

| rho (runs) | share of copies fooled |
|---:|---:|
| 0 | 77.07% |
| 16 | 76.98% |
| 256 | 76.02% |
| 4096 | 63.27% |

The rule may also use x_{s+l} and any Pass-1 window of those runs. This covers the seed's co-travel rule: "x_{t+l}
and x_{s+l} share a run or are separated by a known boundary".

**Proposition W (why f(l) growth is out of reach for this method).**
- A Lemma-F depth needs an adjacent row y whose right context agrees with b_d's for the l - d bytes still to be
  copied. The reason is that the decoder knows the copied text, and a fooling column must keep it.
- So every fooling depth lies in the last lcp(b_d, y) bytes of the copy. bs_A is at most the number of boundary
  rows among those path rows, and it does not grow with l.
- Measured: 31.8% of fooling depths have d = l, 61.2% have l - d <= 1, and 87.2% have l - d <= 3. bs_A is
  1.635 / 1.730 / 1.429 / 1.744 / 1.717 / 1.922 / 1.985 for l = 2-3, 4-7, 8-15, 16-31, 32-63, 64-127 and >= 128.
- Any fooling family with small difference sets has the same limit. To move the path at a depth far from the end
  while keeping the text, the new row must re-enter the right bucket at every later level. For a few-run change that
  means an adjacent row across a bucket edge, which is rare.

The seed's target statement ">= f(l) dependent run probes" is therefore **not provable by swap-and-repair fooling**:
the kill condition holds.

**What the true RS-mem complexity looks like (exhaustive small columns, `small.py`).** On every primitive word, the
exact adaptive decision-tree depth D, the certificate complexity C and the exact block sensitivity bs were computed,
with bs <= C <= D asserted. The sample is 1,500 instances each, with t + l <= n/2.

| alphabet, n | resumes with l >= 2 | D | C | bs | walk | D / bs | D / walk |
|---|---:|---:|---:|---:|---:|---:|---:|
| binary, n = 16 | 881 | 1.353 | 1.020 | 0.973 | 2.309 | 1.39 | 0.586 |
| ternary, n = 10 | 402 | 1.107 | 0.908 | 0.863 | 1.933 | 1.28 | 0.573 |

The true complexity exceeds bs by 28-39% (the resume is a search, and partial functions separate D from bs). It is
about 0.58 of the walk. Max D is 3 at these sizes.

Extrapolating to blocks gives:
- 2.3 probes, by D/bs;
- 15 probes, by D/walk.

These straddle the break-even, so small columns cannot decide the residual. D = 0 on 19.6-27.4% of tiny instances (9-21% for l >= 2):
the facts alone sometimes fix the resume. This is consistent with bs_A = 0 on 22.9% of real resumes.

**Class T (tables of psi^k pieces; verifies census #25).** P_k is the number of runs of the preceding-k-mer column,
equivalently the maximal translation pieces of LF^k and of psi^k. It is counted exactly by the left-adjacency
recursion lam(i) = [L(i-1) = L(i)] (1 + lam(LF i)). On the 8 blocks:

| k | P_k / n | per-block range | P_k / r |
|---:|---:|---|---:|
| 1 | 0.0714 | 0.0583-0.1204 | 1.000 |
| 2 | 0.0876 | 0.0712-0.1504 | 1.227 |
| 4 | 0.1092 | 0.0883-0.1899 | 1.530 |
| 8 | 0.1438 | 0.1165-0.2498 | 2.014 |
| 16 | 0.1979 | 0.1607-0.3366 | 2.771 |
| 32 | 0.2789 | 0.2308-0.4507 | 3.906 |
| 64 | 0.3964 | 0.336-0.5831 | 5.551 |

Census #25 gave 0.064 -> 0.25. These blocks run slightly higher, and P_1 = r is asserted.

A table that answers psi^l(x) in one lookup needs P_l pieces. Doubling tables for l <= 32 hold sum P_k = 0.889 n
pieces, 186M at x1. Each block's table is 1.4-2.0 MiB at 8 B per piece for k = 16-32, so it lives in L3.

**Constructive side (all on the 8 blocks).**

| rule | result | verdict |
|---|---|---|
| R-same-run: x_{t+l} in x_{s+l}'s run | holds on 0 / 196,679 | dead |
| R-gap: x_{t+l} - x_{s+l} = x_t - x_s | holds on 0 | dead |
| R-one-select: x_{t+l} = select_c(rank_c(x_{s+l}) + x_t - x_s), with c = T[s+l-1] | holds on 0.28% for l >= 2 (trivially 100% at l = 1, where it is one psi step) | dead |

The right-end rows x_{s+l} and x_{t+l} are more than 4,096 rows apart on 93.4% of copies, which reproduces P5's
93.5%.

| construction | probes per resume | note |
|---|---:|---|
| **anchor + tail walk** | >= 15.1 | Anchor: the last phrase start u* in [s, s+l), a held row (present on 81.3% of copies). The target row at depth u* - s shares the rest of the copy with x_{u*} (adjacent on only 15.8%). This counts >= 1 offset probe plus 14.12 distinct runs on the tail. |
| **walk** | 25.80 | Distinct runs on the target path, select probes with a run cache; an upper bound on D. |
| source-vs-target crossings | 3.49 per copy | B2-class information; it needs the source strand, which a row-sparse decoder does not hold. |

## Exactness

**Proofs.** `ResumeBound.lean` checks under core Lean 4.37.1 (`~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean`),
with axioms propext, Classical.choice and Quot.sound only, no `sorry`. Output: `ResumeBound.lean.out`, which has 5
linter warnings and 0 errors. It contains:
- the swap law (Lemma S);
- the decision-tree simulation lemma;
- the disjoint-block pigeonhole and `bs_le_probes`.

Lemma F's orbit argument is the cycle bookkeeping above. It is asserted, not formalised, on every built column.

**Built columns.** `fool.py` -> `fool4.jsonl` / `fool4.out`:
- 4 blocks: fit 63 and 145, held-out 268 and 321;
- 24 copies, l from 2 to 727;
- 56 fooling columns and 13 index-stable instances.

Every column asserts:
- one LF cycle through p, with the same byte counts, n and p;
- T3[0, t+l) = T1[0, t+l);
- every row at a time <= t+d-1 unchanged;
- the same phrase (no (l+1)-byte match before t; T3[t+l] != T3[s+l]);
- resume3 != resume1, and resume3 = the old row at time(y)+l-d;
- T3 passes mibz2's RLE1 parse (src/rle.rs:28-46; `rle1_ok` imported from R6 mw_fool.py).

Resume shifts range from -12,408 to +8,760 rows. Complete disjoint bs witnesses have sizes 1-7, for example 7 columns
for one copy of l = 112 on block 268. On the count.py sample, 23,974 of 24,000 counted depths keep the full phrase
(the other 0.11% are not counted as verified). A repair exists for 23,973 of 24,000.

**Primary row.** p = x_0 has time 0 < t + d, so neither swap ever touches it (asserted). The fooling partners keep p.

**Periodic and multi-cycle input.** The bound is a statement about exact decoders on valid inputs. The fooling
partners are primitive single-cycle columns. A periodic block (T = u^k) goes through the R1 Q1 gcd contract, and the
bound then applies to u's cycle. Multi-cycle crafted columns are never fooling partners: the repair restores one
cycle, and this is asserted.

**R7 cycle-certificate contract.** A resume mechanism that met the window would be non-orbit-local. It must
therefore still pay a class-H certificate (>= 6.81 ms, R7 RANKING N4), which is charged below.

**Small-column laws.** bs <= C <= D is asserted on all 3,000 exhaustive instances.

**Model gaps.** These are labelled; none favours the bound:
- RS-mem forbids derived memory beyond the facts. A decoder that keeps the source strand's rows is in the B2 class
  (R5). One that keeps piece tables is in class T.
- The adaptive D on real blocks is not computed: only bs and the walk bracket it.

## Counts

Blocks: fit 63, 85, 101, 145; held-out 246, 268, 305, 321. They were chosen to be fresh relative to R5 pvr, R6
mtf-window and R7 rss/checks. Sample totals:
- n 7,199,869;
- r 514,117;
- z 197,396 (n/z 36.47, z/r 0.384);
- 196,679 copy resumes.

Parse: greedy linear LZ77 with the nearest-in-rank source (map/census-text `ct.lpf` / `ct.greedy`, as R5).

`agg.out`, means per resume:

| l | copies | bs_A (max kept) | bs_A index-stable | bs_A = 0 | walk runs | anchor tail runs | adjacent start |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 7,535 | 0.507 | 0.241 | 0.493 | 1.00 | 1.00 | 0.094 |
| 2-3 | 105,051 | 1.635 | 1.107 | 0.215 | 2.68 | 1.83 | 0.420 |
| 4-7 | 40,361 | 1.730 | 1.072 | 0.251 | 4.57 | 2.58 | 0.654 |
| 8-15 | 7,962 | 1.429 | 0.532 | 0.299 | 10.66 | 6.39 | 0.465 |
| 16-31 | 7,132 | 1.744 | 0.868 | 0.224 | 21.45 | 12.83 | 0.575 |
| 32-63 | 8,788 | 1.717 | 0.916 | 0.199 | 40.46 | 26.30 | 0.593 |
| 64-127 | 8,191 | 1.922 | 1.044 | 0.164 | 74.72 | 37.34 | 0.663 |
| >= 128 | 11,659 | 1.985 | 1.059 | 0.138 | 291.22 | 153.88 | 0.755 |
| all | 196,679 | **1.643** | **1.020** | 0.229 | **25.80** | **14.12** | 0.500 |

Histograms:

| measure | 0 | 1 | 2 | 3 | 4 | 5 | 6+ |
|---|---:|---:|---:|---:|---:|---:|---:|
| bs_A (max kept) | 22.9% | 22.0% | 29.3% | 20.5% | 4.4% | 0.7% | 0.2% |
| bs_A index-stable | 40.7% | 27.3% | 22.1% | 8.9% | 0.9% | 0.05% | 0.01% |

| l - d of fooling depths | 0 | 1 | 2-3 | 4-7 | 8-15 | 16-63 | 64+ |
|---|---:|---:|---:|---:|---:|---:|---:|
| share | 31.8% | 29.5% | 26.0% | 3.3% | 2.7% | 3.8% | 3.0% |

Fit and held-out agree. Per-block bs_A means (max kept / index-stable):

| block | split | bs_A (max kept) | bs_A index-stable |
|---|---|---:|---:|
| 63 | fit | 1.703 | 1.125 |
| 85 | fit | 1.727 | 1.115 |
| 101 | fit | 1.736 | 1.132 |
| 145 | fit | 1.560 | 0.972 |
| 246 | held-out | 1.538 | 0.941 |
| 268 | held-out | 1.712 | 0.979 |
| 305 | held-out | 1.539 | 0.985 |
| 321 | held-out | 1.538 | 0.917 |

Walk means are 27.0-29.5 runs per block; block 268 has 17.1, with z twice the others. Each block takes 2-6 s.

## Charged budget (x1 pf; corpus z_A = 6.0M resumes; prices map/prices.md s4, 10T)

**Allowance per resume.** It is (A_10 - D0 - h) / z_A, with:
- A_10 = 119.16 - K;
- K = 42.0-47.3, the P11.2 measured i9 transfer, or 58.6 by the upward-biased Open ratio;
- D0 at 1.90 (floor) or 7.77 (realised);
- h >= 0.33 ns per phrase.

That gives 8.47-12.21 ns. After the class-H certificate that every non-orbit-local constructor pays (>= 6.81 ms),
it is **7.33-11.08 ns**. This allowance must also pay the parse acquisition (sources and lengths) of a row-sparse
decoder. The resume is necessary, not sufficient.

| probe price (source) | proved LB 1.643 probes | LB, index-stable | anchor + tail >= 15.1 | walk 25.8 | break-even probes (after class H) |
|---|---:|---:|---:|---:|---:|
| rand_hop_mlp_open_l1 0.67 (i9p:4954); inconsistent, since the 4 B/run table is about 256 KB | 1.10 ns | 0.68 | 10.1 | 17.3 | 10.9-16.5 |
| **rand_hop_mlp_open_l2 1.33 (i9p:4961)**, the cheapest residency-consistent | **2.19 ns (13.1 ms)** | 1.36 | 20.1 | 34.3 | **5.5-8.3** |
| MLP mix 1.86 (R5 N1 / R7 N1) | 3.06 | 1.90 | 28.1 | 48.0 | 3.9-6.0 |
| P11.1 kt16 gather-free interval step 2.07-2.16 (VM) | 3.40-3.55 (20.4-21.3 ms) | 2.11-2.20 | 31.3-32.7 | 53.4-55.7 | 3.4-5.4 |
| rand_hop_mlp_open_l3 4.45 (i9p:4968), for an 8 B/run table of 502 KiB | 7.31 | 4.54 | 67.3 | 114.8 | 1.65-2.49 |

Consequences:
- **The proved bound does not exceed 10 ns at any residency-consistent price.** At L2 and kt16 it is 18-48% of
  the allowance.
- The bound nearly binds only with an 8 B/run table in L3 at the most pessimistic corner (K 58.6, realised D0,
  class H): 7.31 against 7.33. A 4 B/run L2-resident table avoids that corner.
- The constructive forms are 1.8-4.7x over at L2 1.33.
- **Class T.**
  - Construction must write at least sum_j P_{2^j} = 0.889 n = 186M pieces for l <= 32.
  - At the 8 B stores floor alone (word_copy_chunk32_byte 0.017 ns/B, i9p:4989) that is 25.4 ms.
  - With one composing lookup per piece it is >= 248 ms at L2 1.33, and >= 830 ms at L3 4.45, where the 1.4-2 MiB
    tables live.
  - A single psi^16 table is P_16 = 41.5M pieces, >= 55 ms at 1.33, before any query or remainder walk.
  - Class T is closed by construction count x price, against an allowance of 44-66 ms in total.

## Verdict

**STOP** (seed W8-1, row-sparse resume acquisition; RS-mem with the facts granted; probes at map/prices.md s4 and
P11.1). The scoped results:

| result | status | scope |
|---|---|---|
| P5 as a theorem (Theorem R) | proved in RS-mem (adaptive, W = 0 run cells, rank and select probes) | >= bs_A probes per resume; mean 1.643 (1.020 index-stable); >= 1 on 77.1% / 59.3% |
| the bound as a closure | **fails** | 2.19 ns at L2, 3.40-3.55 ns at kt16, against 7.33-11.08 ns per resume; it does not close row-sparse F2 |
| f(l) growth by swap-and-repair fooling | **IMPOSSIBILITY of the method** (Proposition W; kill met) | depths confined to the last adjacent-lcp window; flat at 1.6-2.0 for l from 2 to >= 128; 87% within the last 3 bytes |
| local resume rules | **IMPOSSIBILITY (scoped)** | radius <= 4096 runs around x_s, x_t, x_{s+l}, any facts, any Pass-1 window there: fooled on 63-77% of copies; co-travel rules 0 / 0 / 0.28% |
| class T (psi^k piece tables) | **STOP** | P_k verified, 0.071 n -> 0.279 n (k = 32) -> 0.396 n (k = 64); construction >= 186M pieces, >= 25.4 ms stores floor, >= 248 ms with composition lookups |
| best constructive forms | **STOP** | anchor + tail >= 15.1 probes; walk 25.8; 1.8-4.7x over at L2 |

**F2 status after R10.**
- The row-sparse residual is still not closed by a theorem, and it is not opened by a mechanism.
- The window is now quantified: a resume mechanism must use between 1.64 probes (proved) and 5.5-8.3 (L2) or
  3.4-5.4 (kt16) probes per resume, all-in, and must still leave room for parse acquisition.
- Exhaustive small columns put the true RS-mem complexity at 1.28-1.39x bs and 0.57-0.59x the walk. Real blocks
  cannot be extrapolated from that.

**Changed premise named.** P5 moves from argued to proved, at constant level. Proposition W shows that the one
proposed route to a growing bound is structurally capped.

**Overlaps.**
- R6 mtf-window and R7 run-signature-sources: their swap-and-repair construction, here aimed at resumes and turned
  into a block-sensitivity count with a Lean counting step.
- R5 parse-vs-ranks B2: the source-strand class, excluded from RS-mem by definition.
- R7 cycle-certificate: the class-H charge.
- R2 lex-phrase-starts and R1 phrase-end-ranks: related forced-select objectives.
- P11.2: K.

**Reopen** only with either:
- a resume mechanism of <= ~5 probes (kt16) or <= ~8 (L2) all-in, which none of the tested forms approaches; or
- a non-local adversary for RS-mem: a fooling family with large difference sets that still keeps the copied text,
  for example an information-flow or pointer-chasing bound. That would be needed to push the proved floor above the
  break-even and close the residual formally.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R10/resume-acquisition-bound
python3 count.py 63 85 101 145 246 268 305 321 > counts8.jsonl     # ~30 s total (2-6 s/block)
python3 agg.py counts8.jsonl > agg.out                              # tables + pricing
for i in 63 145 268 321; do python3 fool.py $i 2 > fool_$(printf %03d $i).jsonl; done   # ~15-60 s/block
cat fool_063.jsonl fool_145.jsonl fool_268.jsonl fool_321.jsonl > fool4.jsonl              # summary: fool4.out
python3 small.py 2 16 1500 7 > small_2_16.json                      # ~15 s
python3 small.py 3 10 1500 5 > small_3_10.json                      # ~10 s; aggregate: small_agg.out (inline script)
~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean ResumeBound.lean > ResumeBound.lean.out
```

The small_agg.out and fool4.out aggregations are the inline `python3 -` blocks of this round. They only sum the json
files.
