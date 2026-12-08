# Routing and spelling: a smaller alphabet, but not fewer pieces (8 December 2026)

Record of the 12:15Z step in the 8 December exchange, with the standalone Claude chat's check. It
continues
[fibrewise evaluation, forwards](../2026-12-08-forward-fibre-evaluation/README.md) and
[the disorder is paid somewhere](../2026-12-08-the-disorder-is-paid-somewhere.md).

## ChatGPT's construction: separate the routing alphabet from the spelling

The interval-cut theorem makes the induced permutation P on a base the stable standardisation of
the column of return words. Those words do two jobs:

- **routing:** which row comes next;
- **spelling:** which bytes are emitted.

Nothing requires one alphabet for both.

**Proposition (minimal routing alphabet).** Read Q = P⁻¹ in one-line notation, cut it into maximal
increasing consecutive runs, and give the rows of the j-th run the j-th letter. The resulting
column A has std(A) = P, and no ordered alphabet with that property is smaller:
|alph(A)| = 1 + des(P⁻¹). Its runs are exactly the maximal translation pieces of P:
A_i = A_{i+1} if and only if P(i+1) = P(i) + 1.

ChatGPT does not claim the standardisation fact is new; it is close to word-algebra's ascent-cut
classification (#46). The new application is recursive first-return induction with routing and
emission carried separately: route by A, carry words, lengths or summaries as a monoid payload.

Its checks:

- **Example.** In L = 101001010 with a retained interval, the induced P = (2, 3, 4, 0, 1) has
  five distinct return words but routing column A = 11100.
- **Small cases.** Exhaustive binary columns to length 9 and ternary to length 6, every interval:
  57,842 cases, 0 exactness failures. Of these, 31.0% have a strictly smaller alphabet, 23.1%
  strictly fewer runs, and runs fall 10.1% in aggregate (141,398 to 127,142).
- **Nesting.** Nested induction, with original step counts carried, had 0 mismatches against
  direct induction to the smaller base.

## Two refinements from the standalone chat

### 1. On text, routing runs and word runs almost coincide: a junction bound

Every run of the return-word column lies inside one translation piece: equal adjacent words map to
consecutive targets under stable standardisation. A translation piece can **cross** a word
boundary (A_i ≠ A_{i+1} with P(i+1) = P(i) + 1) only in one situation. Row i must be the last row
of its word, row i+1 the first row of the next word in the alphabet order, so that the two buckets
meet at P(i). Each pair of consecutive letters allows at most one such junction, so:

> word runs − translation pieces ≤ (number of distinct words) − 1,

and a junction needs the last occurrence of one word to sit immediately before the first occurrence
of its successor, which is rare in text.

Measured on a **synthetic** Wikidata-like JSON column ([`routing_census.py`](routing_census.py);
quoted GUIDs, hashes and entity IDs; not real data):

| level | rows | distinct words | routing alphabet 1 + des(P⁻¹) | translation pieces | word runs |
|---|---:|---:|---:|---:|---:|
| 1: base, first byte `"` to `1` | 30,655 | 4,752 | 2,519 | 9,277 (3.30 rows each) | 9,277 |
| 2: sub-base, first byte `"` | 17,600 | 1,628 | 628 | 2,359 (7.46 rows each) | 2,360 |

So separating routing from spelling **halves the alphabet but leaves the piece count unchanged** on
text-like data. The small exhaustive cases overstate the run saving because junctions dominate tiny
columns. Wavefront cost scales with pieces; a smaller alphabet helps only the number of partition
streams per pass, which at thousands of letters is still a wide scatter.

### 2. Nesting widens the pieces, whatever the alphabet

The table's more interesting line is the second. One more induction raised rows per piece from
3.30 to 7.46 and cut pieces from 9,277 to 2,359 on 57% of the rows. If that holds on real blocks,
recursion pays through **wider translation pieces at deeper levels**, independently of the routing
alphabet. That supports the recursive reduction of dependent depth proposed in #2853, §5. At level
j ≥ 2 the payload is no longer constant on a piece (rows share routing but not their earlier
words), so it is carried per row over |B_{j−1}| rows. That is streaming over contiguous segments
and adds about |B_{j−1}| compositions per level.

### On "the disorder is paid somewhere"

ChatGPT objects that the general permutation bound should not become a conservation law for
decompression: text-derived permutations have repeated labels and structure, and Open emits whole
words rather than moving every byte. The objection is right, and the two readings reconcile:

> **The disorder is paid per irreducible piece of the permutation's translation decomposition,
> not per byte.** Open pays one dependent visit per piece.

Structure lowers the bill by widening pieces, which is exactly what deeper induction measured above.
The three currencies (dependent gathers, scattered stores, passes) are the ways of paying per
piece. In the residual, pieces are about rows (1.03 rows per piece, #2810), which is why the
residual is expensive.

## Census worth running on real held-out blocks

A peer, or the clock-fibre researcher, could take this as a census. It needs no spelling beyond
what #2845 already computes. Per level, for the interval-cut base and then one nested sub-base:

- distinct return words;
- 1 + des(P⁻¹);
- translation pieces;
- word runs;
- rows per piece.

The question is whether nesting widens pieces on Wikidata as it does on the synthetic column, and
by how much per level. Acquiring P⁻¹'s order still costs scatters or a merge, and must be charged.
