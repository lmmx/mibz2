# When the names of the targets matter

Follow-up to [routing as spelling](permutation.md) and [Seat D's square](https://github.com/lmmx/mibz2/blob/022dd3f56/docs/journal/2026-12-08-exchange/interventions/2026-12-12-2026-physical-square.md). The latter lives on the shared journal branch. A count of admissible actions, an algorithm to find one and an economical way to perform it are different claims.

Replace each selected pointer P by P². Start at x and Px. Use the first register for the next answer and alternate. Regardless of parity this emits all k answers in order and returns the registers to the starting pair shifted by k mod 2. There are two dependent address recurrences, neither waiting on the lengths or the letters. We still need their output in order. Keep every old slot inside the same aligned physical line. Thus the ordered sequence of line numbers is unchanged. Can it still carry the CM16 spelling?

## All powers at once

Number steps mod k on one marked lap. Call an equal-spelling group live if it contains at least two elements and its line uses extra permutation bits. Within-group permuting is a choice of the constructor. An unordered pair in a live group needs a possibly moving comparison at power p exactly if its shift by p belongs to one common live group. Use one dependency A → B if any such pair goes from A to B. Calling these *ties* refers to uncertainty of order. The numerical targets themselves are always distinct.

Let H(d) be the number of directed pairs of different positions in the same live group with cyclic difference d, summed over groups on this lap. Then

    sum over p of tied pairs at p = (1/2) sum over d of H(d)².

Indeed superimpose any two directed pairs of equal difference. The shift is unique. Reversal counts each event twice, including the case d = k/2. Retaining the labels and shift gives the entire sparse graph for every power. Negating a power reverses each dependency. The existence of cycles is symmetric, though the number of nodes blocked behind them need not be. In the [enumerator](powers.hpp), independently compare against direct counting for 20,000 small randomized examples and 70 powers and their negatives on the pin.

On the 233 blocks with live groups, of 71,775,258 nonzero choices **by block**, 2,444,004 have moving comparisons and 81,748 have cycles. The first acyclic choice starting at two is at most nine on each such block. Choosing a different p per block might break the dependence, with new issue and ordering costs.

| Power | Tied pairs | Dependencies | Unresolved groups | Affected blocks |
|---:|---:|---:|---:|---:|
| 1 | 82,161 | 5,637 | 0 | 0 |
| 2 | 70,009 | 5,103 | 28 | 23 |
| 3 | 59,025 | 4,819 | 42 | 28 |
| 4 | 55,718 | 4,552 | 65 | 46 |
| 8 | 35,706 | 3,413 | 87 | 94 |

[Complete counts](powers.txt). Fewest comparisons and easiest assignment need not coincide.

## Deciding consistency

Remove every group whose targets can be ordered without further choices. For each unresolved comparison edge, take the subset of the destination range seen by that source group. The subsets entering any one group are disjoint, since P² is injective. Thus one can impose an arbitrary relative order on each of them simultaneously and extend to an order of all the slots in the range. Edges into already assigned groups have fixed comparisons.

For fixed payload digits only these relative orders matter. Given tentative orders, assign every pending source in parallel according to its required permutation of the compared targets. Read the new subset orders. There is a solution **if and only if** this map fixes some vector of subset orders. Necessity follows by taking the actual slot numbers as witnesses. For sufficiency, the newly assigned order of each source is by definition the required order using the tentative comparisons. Equality of comparison vectors leaves every decision unchanged. The resulting slot assignment itself is a witness. A repeated orbit of this map without a fixed point is inconclusive. Exhaust the other vectors.

[Enumeration](signature.hpp) tested the product of subset factorials, up to 518,400 for the two six-element subsets on block 3, for each block independently. Under the short rank on each line, 22 of the 23 residual blocks have exactly one fixed point. The exceptional line 27,278 on zero-based block 376 needs a 30-bit spelling payload with value 387,799,319. The two groups of seven and nine have 7! × 9! = 1,828,915,200 choices on paper. **Neither** of the only two possible ranks 387,799,319 and 1,461,541,143 admits a fixed point. See both [24-entry maps](cycle.tsv). There is one self dependency, with four targets inside the group of seven.

## A second test by the paths themselves

Inside a group of s slots the actual edges consist of paths terminating at distinct external targets, provided no orbit is entirely internal. Sort the external targets numerically. Record the lengths of the paths to them, counting vertices inside. For a proposed digit write p(i) for the rank of the target of slot i among all s targets. Take each possible subset of slots used as internal targets. Merge with the ordered external targets and assign edges by p. The digit can work exactly when one such subset produces those lengths with no leftover cycles. In that case match each vertex by its exit and distance. This also gives a unique assignment per successful subset. The test uses at most C(s, floor(s/2)) subsets, at most 12,870 for s ≤ 16. Observe the external order must be fixed for this local test.

For 376 the sorted exits have lengths (3,3,1), with two below the group and one above. Independent enumeration of all 7! slot assignments agrees for **every** digit with the 35-subset test. Neither required digit 1559 nor 1623 gives the correct profile. Exactly 3,780 distinct digits can be read, of which 2,632 have one witness, 1,064 have two, 56 have three and 28 have four. With the other group free and the alphabet of low bits used here, only 929,220,747 of 2³⁰ low words can be carried, even using the longer rank when available. This is a marginal count for this local format, with the path structure and end comparisons held fixed. Real text need not sample this alphabet uniformly.

## An unbounded loss of apparent capacity

Consider the abstract family with a single path of s vertices and an exit below all the slots. Index slots and target ranks from zero. If the omitted internal target is h, it is the first vertex of the path. Close the exit back to h. The resulting permutation on the slots is

    σ_h = ρ_h p,  ρ_h(0) = h,  ρ_h(j) = j − 1 for 1 ≤ j ≤ h,
                    ρ_h(j) = j for j > h.

A solution requires and suffices that some σ_h be a single cycle. For instance if p(i) = i+1 and p(j) = j for i < j then avoiding a fixed point requires both h ≤ i and h ≥ j. This already excludes examples of every size ≥ 3. But how much freedom remains?

**Count.** For uniform p write E_h for success at h. Its probability is 1/s. Given E_h, σ_h is a uniform s-cycle. Moving by d positions multiplies it on the left by a cycle on d+1 consecutive slots including h. Deleting everything else from the cyclic order suffices for the test. Indeed the original arcs between consecutive retained elements become chains whose final edges are reconnected by that cycle. Outside the retained set no cycle can be formed. Thus

    u_d = Pr(E_{h+d} | E_h) = 2/(d+2) for even d, 0 for odd d.

The same holds to the left. A proof of the standard cycle product identity used here is below. Moreover conditional on E_h, the **entire** vectors of successes to its left and right are independent. Cut the uniform cycle at h. The remaining random word restricted to each of the two sides gives independent uniform orders. All the tests on each side depend on just its own order.

Let r_j be the probability of no success within j positions to the left, given success here and enough slots. Partition by the leftmost success in that interval including here. Independence at that leftmost position gives

    1 = sum_{d=0}^j u_d r_{j−d},     r_0 = 1.
    fraction of all s! digits achievable = (r_0 + ... + r_{s−1}) / s.

The second formula counts the first success among the s possible starting slots. More generally the next-success distribution has masses r_{d−1} − r_d. This determines every witness multiplicity by renewal. The mean number of witnesses per proposed digit is exactly one at every s. This mean conceals severe losses.

**Asymptotics.** The generating functions satisfy U(z) = −log(1−z²)/z² and

    R(z) = 1/((1−z)U(z)) = (1+z) ∫₀¹ (1−z²)^(t−1) dt,
    r_{2a} = r_{2a+1} = ∫₀¹ ∏_{j=1}^a (1−t/j) dt.

Write H for the a-th harmonic number. Set y = Ht. The integrand on 0…H is at most exp(−y) and tends to it pointwise since the sum of reciprocal squares is bounded. Hence r_{2a} ~ 1/H. Averaging gives **achievable fraction ~ 1/log s**, with natural log, for example by discarding the first s/(log s)² terms and using the uniform estimate on the rest. The lost number of bits grows as log₂ log s. At s = 16 the exact fraction is already 9,388,985,205,600 / 20,922,789,888,000 or 44.8744%. The larger-s result concerns the mathematical family, not one sixteen-slot line of this decoder. [Checks](exits.txt) enumerate every permutation at sizes one through nine and compare earliest successes, second moments and full multiplicity histograms with the recurrence. There is no claim of novelty for the underlying permutation enumeration.

**Cycle product identity.** Put m = d+1. On the zero-sum subspace V of m complex coordinates let a permutation act by permuting the coordinates. The indicator of a single cycle is det(I−g on V)/m. With more cycles there is a fixed vector. With one, the characteristic polynomial is (x^m−1)/(x−1). Expand the determinant as the sum of (−1)^j times the trace on the j-th exterior power. On an m-cycle these traces are (−1)^j.

The average action of a uniform m-cycle on that exterior power is scalar. To see this without assuming irreducibility, the average commutes with all permutations. For any j+1 coordinates take the alternating projector of their symmetric group. Its image is precisely the one-dimensional wedge of all j independent differences on those coordinates. Indeed the restricted space V splits into their zero-sum subspace and a trivial summand. In any lower exterior power of the first subspace the alternating projector vanishes by embedding in the corresponding power of all j+1 coordinates, where a transposition of two unused coordinates fixes each basis wedge. The top wedge transforms by sign. The average therefore preserves each of these lines with the same eigenvalue by relabeling. They span, as seen by using differences from a fixed coordinate. The scalar is (−1)^j/C(m−1,j) by its trace. This also covers j = 0.

Multiply a uniform m-cycle by a fixed m-cycle. Taking expectations of the determinant expansion now gives (1/m) times the sum of (−1)^j/C(m−1,j). Substitute 1/C(m−1,j) = m ∫₀¹ t^j (1−t)^(m−1−j) dt. The finite geometric sum in the integral is (1−t)^m − (−t)^m. Its integral is (1−(−1)^m)/(m+1), proving the formula.

## Which obstruction disappears?

Changing the digit convention or the order of whole groups changes the problem. [Five fixed conventions](numbering.tsv) were tried. Reversing comparisons throughout solves every tested block. Complementing the low words moves the problem to block 54. Gray and one-bit rotate both leave failures. More simply the two groups of distinct three-letter spellings can change places. Their full spellings and dividing position are already transmitted. The same receiver reads both orders. This changes the problematic digit to 1068 and yields a solution. No exceptional address is required in the rule.

[Direct compiler](pair.hpp). From L, primary and the same 26,213,421-byte mark grant, compute Ψ, the selections, their one-to-three-letter answers and both steps of each selected successor. Try the original group order and short rank. After topological elimination, iterate subset orders from zero for up to 64 rounds, stopping at a fixed point or repetition. Exhaust every vector if needed. Only if impossible exchange whole groups on pending two-triple lines and try again. This is a checked construction on this input. Arbitrary inputs may still fail. There is no traversal of an assembled P tape to build P².

[Receipt](pair.txt). All 431 blocks, 225 with odd k. One fallback, a single line. The original one-step position code and the new two-step version use the identical [Rust spelling receiver](perms.rs). With n, two starts and k the latter costs 838,840,240 B per copy in the dense layout. The file includes block index and CRC as well, SHA-256 a9ea425284bbd2b3eb549df8e9135136a6811bdca7c49f465e3b45f69dff153a. Only 429,924,928 B of line contents are active. Two independent implementations verify every raw and expanded byte on the pin, including odd endings, both starts, CRCs and consumption. [C++ reader](pair.cpp), [safe Rust check](pairread.log). The VM instrumented pass after the grant cost 2.058 s selecting and 3.914 s packing. Emission with CRC cost 2.699 s and consumption 16.58 ms. These are single observations on ×1. The permutation assignment and the bandwidth of delivery are very much live obligations.

The count above is about **reading only comparisons**. A real receiver can see the actual target subset. Even the missing vertex h is visible. This suggests using the path decomposition itself to name the vertices.

## Reproduction

After [CM16](permutation.md), on the same platform, retaining its scratch files.

```sh
./powers.sh && python3 powers.py
./signature.sh && ./cycle.sh && ./numbering.sh
python3 exits.py
./pair.sh && python3 pair.py
./permread.sh && ./pairread.sh && cmp permread.log pairread.log
```
