# When division spells the forward orbit

**Exact operation on a restricted family.** The [native constructor and limits](../constructors/2026-12-23-radix-orbit.md)
give 0 hits on 431 Wikidata blocks. The result supplies a counterexample to
using rapid growth of translation pieces alone to rule out labelled powers.

## Specification and example

Let the in-use alphabet A have a sorted distinct bytes. For 2 ≤ a < n
let Ψ be the stable argsort of L in original coordinates. At row x emit
L[Ψ(x)] and advance to Ψ(x). Repeat exactly n times from the primary,
then apply RLE1 and CRC-32/BZIP2. A **certificate** is one integer
0 ≤ b < a such that at every row

    a x + b = n q(x) + Ψ(x),       L[Ψ(x)] = A[q(x)].

For n = 9, A = [0,1,2,3], L = 103210321 (digits denote byte values),
b = 1, Ψ = [1,5,0,4,8,3,7,2,6]. From primary 0 the first three steps
have numerator 4³·0 + 21 = 21. Divide by 9 to obtain quotient 2
(digits 002) and row 3. The next two groups give 113 and 231, ending
at 0. Output 002113231 needs no expansion and has CRC ac4f83b4.
Here every one-step translation piece has width one. No per-row
table or precomputed tour is needed.

For L = 10101, n = 5, b = 1 the certificate holds, but the primary-0
cycle has length four. Output 00110 has CRC 6b2e2938. Primary 4 stays
at 4 and gives five ones, including a count byte, CRC fa8fc9b5.
For the genuinely periodic L = 1100 two cycles of length two spell
0101 from 0, CRC 3de293b4. The last column fails the certificate and
takes the ordinary path. A single cycle must never be presumed.

## Recognizing exactly these columns

The remainder map is bijective iff gcd(a,n) = 1, necessary because Ψ
is a permutation. Write u for the inverse of n modulo a. At position y
the required label rank is

    q = (b − y) u mod a.

Necessity follows by reducing the certificate modulo a. Conversely, for
each x, y = (a x + b) mod n is distinct, and the quotient is in [0,a)
since b < a. It must equal that label rank by the congruence. As x
increases the quotients are nondecreasing, and within each quotient
the y's strictly increase. This is precisely the stable sort specification,
including occurrence order. Thus x also recovers from y by
(n q + y − b)/a. The stored b is unique, fixed by the first label.
The small bias matters. With n = 5, a = 2, b = 2, row 4 needs digit 2
and ordinary two-symbol radix decoding fails.

Equivalently the first a symbols of L form one permutation of A and
then repeat cyclically, with that particular congruence and phase.
After the first a MTF updates, each next symbol is the least recent
distinct symbol. Its Huffman-decoded RLE2 token is always a (rank a−1).
No two adjacent labels coincide. Only the very first token may be RUNA
when its rank is zero. Hence the token count is n on a hit. Checking the
first a ranks against the formula, then the constant token tail, is
necessary and sufficient. This permits testing straight from the scanner's
symbols without materializing L. For an exact deterministic recognizer
querying individual tokens with no other summaries, every tail token on a
hit must be read. Replace any unread tail token by isolated RUNA. The
length stays n but the column acquires a repeated neighbor. This also
explains why a free algebraic closed form does not imply free recognition.

## Multiple steps without power tables

Let B₀ = 0 and Bₕ₊₁ = a Bₕ + b. Dividing aʰ x + Bₕ by n yields the
h-digit forward code (most significant first, preserve leading zeros)
and Ψʰ(x) as remainder. Substitution of the certificate appends one
digit by multiplying the previous code by a and adding the new digit.
See [Radix.lean](../../../research/permutation-constructor-probes/radix-orbit/Radix.lean)
for checked conditional theorems folded, decode and lastDigit. The
stable-sort and MTF equivalences above are pencil proofs. No assertion
that Lean verifies the Rust or the scanner.

Compared with [first-return readout](../../../research/lean-bwt/LeanBwt/Inversion.lean),
use the entire row set, so every return is literal. The certificate
strengthens [bucket monotonicity](../../../research/lean-bwt/LeanBwt/LiteralMonotone.lean)
to constant expanding slope. The [closure-decay census](../../../docs/journal/2026-12-22-psi-closure-decay.md)
concerns ordinary powers stored in order. Here the code composes
arithmetically even when a frontier of translations is large. The
[uniform run divisor](2026-12-02-run-gcd-quotient.md) cannot shrink
any hit because all runs are singletons. The [rotation method](2026-12-02-rotation-return-floor-sum.md)
has slope one. Neither supplies this detector or spelling rule.

## Escape bound

Two positions y and y+d in one maximal run have stable ranks x and x+d.
If both match the same expanding predictor and the same quotient,
subtracting the equations gives a d = d, impossible. So even K predictors
per run, chosen by an oracle and allowed different injective dictionaries,
miss at least Σ max(0,width−K) rows. This compares **labelled** agreements.

Allow arbitrary labels, different quotient digits and a fresh set of K
maps per run. If 2 ≤ a ≤ 256 the same subtraction gives
(a−1)d = n(q'−q) ≥ n. A width-w run contains at most
1 + 255(w−1)/n matches per predictor. On summing over runs of width > K,
at most 255 K extra rows per block can be rescued. Both local facts are
checked in Lean as onePerRun and repeatedLabelGap. This obstruction
concerns raw row coordinates. A weighted change of coordinates could
evade it, but would have to recover the phase and charge both mappings.
