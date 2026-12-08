# A certified uniform quotient of a BWT column

**Disposition:** exact reference operation and proof, with bounded differential
verification. No measured consumer speedup, online timing record, current
valuation, hardware result or decoder adoption. This extends an existing
periodic-column identity into a reusable arbitrary-column coordinate contract;
it does not claim discovery of periodic BWT scaling.

**Source pin:** `e6a3fa8ecc1f4eae008ea86dd7a2a754d03d9cef`:
`src/open/lanes.rs` (the periodic fixture comment), `src/bwt.rs`
(`repeat_cycle`), and `src/open.rs` (`repeat`). These already repeat a short
marked cycle. The [Atlas](../README.md) distinguishes this full-coordinate
quotient from labelled first-return contraction and its historical F1b/F4a
prebuilt witnesses.

**Frozen contract:** [registration](../../../research/permutation-product-probes/run-gcd-quotient/registration.md),
commit `adf73842` (SHA-256 `98097f0276e1e83672bef734074b71382d7f4351ea2dee83d3df1f3fcc1e6a63`).
[Reference constructor and consumer](../../../research/permutation-product-probes/run-gcd-quotient/quotient.py),
[finite verifier](../../../research/permutation-product-probes/run-gcd-quotient/verify.py),
[raw checks and source hashes](../../../research/permutation-product-probes/run-gcd-quotient/checks.json),
[execution resources](../../../research/permutation-product-probes/run-gcd-quotient/resources.json).

## Contract and proof

Let L be any nonempty byte column of length n, not necessarily a valid cyclic
BWT. Let its canonical run lengths be t1,...,tr. Choose positive q dividing
every ti, set m=n/q, and form the reduced column K by dividing each run length
by q. Then `L[q*i+a] = K[i]` for `0 <= i < m`, `0 <= a < q`.
Coordinates always remain original rows: `x = q*i+a` is a bijection between
`[0,n)` and `[0,m) × [0,q)`. No row-selection or inverse-lookup directory is
needed.

Define stable LF with exclusive rank:
`LF_L(x) = C_L(L[x]) + rank_L(L[x], x)`, and define FL as its inverse.
For c=K[i], expansion gives
`C_L(c)=q*C_K(c)` and `rank_L(c,q*i+a)=q*rank_K(c,i)+a`.
Consequently

```text
LF_L(q*i+a) = q*LF_K(i)+a
FL_L(q*i+a) = q*FL_K(i)+a
F_L(q*i+a)  = L[FL_L(q*i+a)] = K[FL_K(i)] = F_K(i).
```

The inverse equation follows from the first equation and bijectivity. Every
reduced cycle of length d lifts to exactly q disjoint cycles of length d, one
per residue a; all q copies have the same source-label sequence. Thus starting
at arbitrary original mark x and starting at floor(x/q) in K yield identical
forward bytes for **any requested length**, including exactly n bytes. Repeat
and truncate the marked cycle; do not assume d divides n for arbitrary columns.
This proves labelled coordinates, cycles, and marked-output semantics without
constructing the original permutation or a decoded transcript.

**Maximality within this model.** Uniform expansion into aligned groups of size
q is possible exactly when every label-run boundary is a multiple of q. Since
the column starts at zero, that is equivalent to q dividing every run length.
Therefore `gcd(t1,...,tr)` is the maximum such divisor. This is a maximum
*uniform label-preserving aligned quotient*, not a claim about every possible
conjugacy, repeated word, or marked-cycle period.

## Costs and what actually improves

Given canonical runs, selection validates r pairs and computes r gcd updates;
with bounded u32 lengths this is O(r), or O(r log n) for a Euclidean-operation
bound without treating word arithmetic as constant. Reduced materialisation
and both stable tables take O(m+256) time and O(m+r+256) peak space in the
reference. Input extraction is not free if runs do not already exist upstream.
It is excluded from this operation, and must be charged by a decoder adapter.

A packed design with both u32 LF/FL tables, byte K and two u32 fields n,q would
use `9m+8` payload bytes versus `9n` for the corresponding dense data. A
forward-only design would use `5m+8` versus `5n`. These are analytical payload
counts, **not Python allocated-byte measurements**: the supplied implementation
has Python tuples, integer objects, construction lists, and temporary arrays.
It deliberately retains both tables to expose the full-coordinate operation.
Each query pays a division/remainder and multiply/add. Returning n output
bytes still requires n output storage/writes plus a cycle buffer of d bytes
and copying temporaries in this reference. Nothing makes output traffic free.

The existing cycle-aware walker already visits d rows of the marked cycle;
the quotient also visits d. There is **no q-fold marked-walk reduction** against
that control. The opportunity is n-to-m full-row construction/storage, and
avoiding duplicated off-cycle work in consumers that otherwise visit other
residue copies. Whether either saves paid decoder time depends on routing,
upstream work, layout, output work and q>1 prevalence. All remain unmeasured.

## Falsifiers and verification

A byte histogram alone is insufficient: `L=[0,1,0,1]` has counts [2,2], but its
run gcd is one. Its LF is `[0,2,1,3]`; LF(1)=2 changes residue modulo two, so no
q=2 residue-preserving lift exists. Conversely `L=[0,1,0]` has run gcd one,
but mark zero has a one-byte cycle and emits three zero bytes. Failure of the
uniform certificate says nothing about whether that marked output is periodic.

The independent stable-sort oracle agrees with the counting-sort quotient on
19,092 columns: all binary columns through n=12, ternary through n=8, expanded
binary fixtures, and 300 seeded random expansions. It checks 829,168 original
coordinate rows, 21,013 cycle multiplicities, 203,096 marked outputs and 77,654
maximality cases. All pass; 32 malformed constructor/query inputs are rejected.
The raw result pins source bytes and seed. A single verification run uses 2.92
CPU seconds and 12,540 KiB RSS; this is not a decoder performance comparison.

**Next eligible use:** the existing constructor/composition programmes can use
this certificate when they already possess run lengths. First determine q>1
prevalence and price the genuinely avoided full-row work on a pinned workload.
A gcd of one stops this mechanism's reduction immediately. No new registry,
production claim, workstation demand, or repeated synthetic benchmark follows.
