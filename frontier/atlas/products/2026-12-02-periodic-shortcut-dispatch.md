# Exact shortcut dispatch beyond an unrolled horizon

**Operation:** `periodic-min-plus-shortcut-dispatch`. **Disposition:** exact
reference operation and constructive finite-boundary counterexample. No measured
decoder speed, compressed permutation product, current price or adoption claim.
This applies standard min-plus matrix powering to the
[shortcut dispatch oracle](2026-12-02-shortcut-dispatch-oracle.md); it does not
claim novelty for min-plus algebra or shortest-path dynamic programming.

## Contract and the missing connection

Input is a nonempty finite permutation p on original rows [0,n), one departure
byte per row, a marked row s, and certified shortcuts. A shortcut at x has
positive length d, destination p^d(x), and the exact ordered d departure bytes.
Unit fallback is always available. Each dispatch costs one, and the final
dispatch may emit only its required prefix. A query with integer H>=0 returns
the minimum number of dispatches, one optimal first full shortcut length (zero
at H=0), and the exact original endpoint p^H(s). Arbitrary multiple cycles,
fixed points, repeated visits and d>H or d>cycle length are supported.

The earlier reference unrolls H orbit rows and costs. The new operation pays
to discover and index the marked cycle of length c once, then uses a bounded
matrix state whose size D is the largest available shortcut length on that
cycle. It can answer enormous finite horizons without storing their orbit or
output transcript. The full input permutation, labels, certificates and cycle
directory remain charged. In particular c can equal n; this is not a cheap
run-space constructor or a way to avoid initial cycle discovery.

The implementation validates all supplied shortcut words and endpoints against
p, including off-cycle records. The default matrix-dimension resource cap is 32;
larger records raise MemoryError before matrix allocation, not an inexact answer.
This is an allocation policy, not a theorem that useful shortcuts are short.
Malformed permutation/shortcut/query inputs raise ValueError. No BWT-image
validator or new production corruption rule follows.

## Finite-boundary recurrence and matrix order

Write x_t=p^t(s), and let S_t contain the positive lengths available at x_t,
including one. The choices are c-periodic. For a fixed horizon H define

    C_H(t) = 0                                  for t >= H,
    C_H(t) = 1 + min_{d in S_t} C_H(t+d)          for t < H.

The zero suffix is precisely final-dispatch clipping: an overshooting last
record still costs one visit. Backward induction gives the exact optimum,
since every legal first dispatch has one of those advances and every optimal
continuation is legal. No asymptotic or infinite-horizon assumption enters.

Let v_t=(C_H(t),...,C_H(t+D-1)). A D by D min-plus matrix A_t has first-row
entry one in columns d-1 for d in S_t, infinity elsewhere, and zero in each
subdiagonal position (i,i-1). Then v_t=A_t v_(t+1). If H=qc+r,

    v_0 = (A_0 ... A_(c-1))^q (A_0 ... A_(r-1)) 0.

The rightmost partial cycle acts first; reversing either product is generally
incorrect. Its boundary vector has D exact zeros, including unused overshoot
coordinates. The implementation applies the short suffix using sparse shift
steps, and powers the one-period product by repeated squaring. Infinity is
represented separately from integers, so no finite sentinel overflows at a
large H. A phase shift rotates the cycle's matrices, preserving original rows.

To choose a first dispatch, try the available lengths d and check

    1 + Opt(p^min(d,H)(s), H-min(d,H)) = Opt(s,H).

At least one succeeds by the recurrence. The endpoint is the cycle directory
entry at H modulo c, even when the selected record overshoots. The supplied
consumer repeats this query, emits the stored certified word's required prefix,
and uses the clipped advance. Thus it emits the actual H departure bytes with
an optimal number of dispatches. Its repeated optimisation and H byte writes
are fully paid; this reference consumer is not claimed to be fast.

## A valid BWT counterexample to horizon-free policies

Take last column `baa`, whose sorted first column is `aab` and stable forward
map is p=(1,2,0). This is the cyclic BWT of `aab`; no arbitrary-permutation
relaxation is needed. At original row zero provide length two (`aa`), at row
one provide length three (`aba`), and otherwise use unit fallback.

- From row zero with H=2, length two is uniquely optimal: one dispatch.
- From the same row with H=4, fallback is uniquely optimal: fallback then the
  row-one length-three loop uses two dispatches; taking length two first needs
  three. A row-only stationary first-choice policy cannot answer both exactly.

The optimal asymptotic rate from row zero is 1/3: no dispatch emits more than
three bytes, and one fallback reaches the length-three loop. Nevertheless, for
H=3k+2 and k>=1 the exact optimum is k+2, while ceil(H/3)=k+1.
For a putative k+1-dispatch path, first fallback leaves maximum total advance
1+3k=3k+1. First length two lands on row two, whose next dispatch is a unit;
the maximum is then 2+1+3(k-1)=3k. Neither reaches H. Fallback followed by
k+1 clipped length-three dispatches attains k+2. Thus even a known asymptotic
rate and rounding do not supply finite-boundary corrections. The implementation
checks k=10^15 without unrolling its 3*10^15+2 rows.

## Charged costs and limits

Permutation validation by sorting costs O(n log n); certificate checking costs
O(sum d), and cycle discovery costs O(c). Input storage includes the full p and
labels, every shortcut word and record, a word lookup dictionary, and the
c-row original-coordinate directory with its per-phase choices. Construction
temporaries include choices for all n rows. Literal certificate payload can be
large; it is not hidden in the small query state.

For one queried phase, constructing its period product uses c dense matrix
products, conservatively O(c D^3) arithmetic operations. Building its powers
through bit L costs O(L D^3). They retain O((L+1)D^2) cells. A subsequent cost
query at a prepared phase uses O(cD + D^2 log(H+1)) arithmetic operations and
O(D) vector scratch. Products themselves use O(D^2) transient cells.
The query requesting an optimal first length makes up to |S_t|+1 cost calls;
those may prepare additional phases. If J distinct phases are prepared through
the largest queried horizon, total preparation is
O(J(c+log(Hmax+1))D^3) and cached cells are
O(J D^2 log(Hmax+2)), with J<=c. This is deliberately not a linear-in-c
all-phase preprocessing claim. Repeated consumer queries may reach every phase.

All bounds count exact integer operations. Python's unbounded arithmetic also
pays bit widths (costs/powers grow with log H), object overhead and references.
The checker reports process RSS, not packed matrix bytes. There is no bound
independent of D, no promise of useful compression, and no benchmark comparing
these matrix costs with simple unrolling on ordinary block lengths.

## Reproducible evidence and use

Source receipt pin: `c4c0a30821d3bdc7de837daa8252fb1bdaa737f8`.
The [frozen investigation](../../../research/permutation-product-probes/periodic-shortcut-dispatch/INVESTIGATION.md)
was committed at `4f0efff5`; the tested reference/checker at
`2cada5f02d99351e806654c52c9e9302717fcc18`.
Run `python3 research/permutation-product-probes/periodic-shortcut-dispatch/check.py`.
The adjacent `data/finite.json` pins all three source files by SHA-256; it is
retained rather than overwritten by this command.

- 6,564 exhaustive inputs: all permutations through n=4, each row absent or
  with one length-2/3/4 shortcut; all starts and H=0..2n+3.
- 300 seeded arbitrary permutations through n=20, multiple shortcuts per row,
  lengths through eight, horizons through 80; six valid cyclic-BWT fixtures.
- 323,672 optimum/first-choice/original-endpoint queries and 28,760 full
  byte-output consumer checks agree with independent forward explicit-orbit DP.
- 18 malformed/resource/query cases reject as specified. No failures.
- Uniform available lengths 1,3,4,7 at H=10^18 match ceil(H/d) and the exact
  endpoint. Their queries retain 60,114,118,60 matrices respectively, with
  dimensions 1,3,4,7; no H-sized array or output is allocated.
- Checker resource observation: 11.6045 CPU seconds and 12,544 KiB maximum RSS,
  within the frozen cumulative 180-second / 256-MiB bound. No speed comparison.

This is a reusable oracle for periodic candidate sets at long horizons and a
counterexample to dropping finite boundary state. Existing constructor or
composition investigations can compare bounded dispatch policies against it
when D and cycle discovery costs are acceptable. A useful next experiment
would price that preparation against explicit DP on an already available cycle;
no current workload evidence justifies a decoder adoption or new queue entry.
