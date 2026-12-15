# §155 · The expressive power of a word of physical operations

Suppose we carry unresolved possibilities forward through a word of operations. If the paid operation is something one can do to an entire word in a fixed number of instructions, exactly what mathematical objects can it handle? There is a precise answer for finite actions. I am using established ideas about finite semigroups, local divisors and circuit complexity. I include the construction to specify the actual operations. Nothing in this record asserts literature priority.

### Model

Fix a morphism $\phi:A^*\to M$ to a **fixed finite monoid**, or just the action of fixed generators as functions on a finite set. Multiplication denotes chronological composition. For w successive generators, one bit per position in each of a constant number of input masks, give every prefix product in the same representation. This gives the action on all states. Fixed encoding changes and finite truth tables on the masks cost constant bitwise work. No table lookup with more than polynomial-in-w possible addresses. Use any fixed number of word constants depending on w. Consider programs with a **bounded number of word operations**, independent of w though possibly depending badly on M. Allow a constant number of data-dependent choices. Ordinary output in this problem includes the states of the whole transformation. For a weaker observation one should minimize first.

* B uses bitwise Boolean operations, shifts and addition or subtraction, no counting primitive.
* C further has binary polynomial multiplication (carryless, truncated to a word).
* D has bit deposit (PDEP). It will suffice to add it just to B. In upper bounds the extra periodic masks needed can be provided as constants. For the last lower implication one can also give D ordinary multiplication, division, popcount, extraction and other polynomial-size constant-depth threshold primitives.

Let S be the set of images of the words of some fixed length d chosen so that $S S=S$. Such a d always exists by taking an idempotent power of the letter set in the finite power semigroup. Call a subgroup any group inside S, including those with a local identity different from the unit of M. If the input alphabet already includes arbitrary elements of M with a blank identity, use $S=M,d=1$.

basis | sufficient for a bounded program | necessary
:---|:---|:---
B | every subgroup of S is trivial | yes
C | every subgroup of S has order a power of 2 | yes
D | every subgroup of S is solvable | yes unless nonuniform $\mathrm{TC}^0=\mathrm{NC}^1$

This is a transduction statement about **word operation count**, distinct from a theorem asserting polynomial-size Boolean circuits or a bound on total probes to an exponential table. A polynomial-size table can be admitted in the lower implications only if its access also belongs to the named circuit class, as ordinary addressed lookup with polynomially many hardwired alternatives does. The stable length qualification is essential. Repetition of one fixed generator can have a cyclic subgroup of arbitrary order while the answer at every position is a supplied constant independent of the data.

### Lower directions

For C, a word operation has polynomial-size constant-depth circuitry with parity gates. The coefficient bits of a carryless product are parities of ANDs. B is even in ordinary nonuniform $\mathrm{AC}^0$ (adding two words is allowed). D is in nonuniform $\mathrm{TC}^0$. Deposit is just testing ranks by thresholds and selecting the appropriate input bit. A bounded program stays within the corresponding class.

If S has a subgroup of order divisible by p, a prime, it has a cyclic subgroup of order p by Cauchy's theorem. Map an arbitrary bit to one of two strings of length d representing identity or a generator of this cyclic subgroup. The final product tests MOD p. This contradicts the classical $\mathrm{AC}^0$ lower bound, and for odd p the Razborov–Smolensky lower bound against $\mathrm{AC}^0[2]$. This proves the first two necessities.

In a finite nonsolvable subgroup the derived series stabilizes at a nontrivial perfect group G. For each element of G fix a bounded product of commutators of elements of G representing it. The width argument behind Barrington's theorem can be seen directly. Implement a Boolean subformula as identity on false and a specified g on true. Leaves use the fixed-length words, negation multiplies an inverse by g, conjunction realizes each commutator of the chosen product using the two children for its two arguments. A false child makes every commutator identity. Any inverse of a conditional program can be made by reversing instructions and encoding inverse alternatives, all of length d. A constant expansion in size per level of a binary formula of logarithmic depth costs polynomial size. Thus the final product of such a sequence decides any nonuniform $\mathrm{NC}^1$ language by literal projections. The D implication follows. Even an output testing two particular possible group outcomes suffices when those outcomes are distinguishable.

### Two broadword operations

1. Last marked value. Given a mask F of fresh positions with a Boolean value mask X restricted to F, carry the most recent value through later positions up to the next mark. Zero before the first mark. With $H=\neg F$ use
$$
   X\ \mathbin{\rm or}\ \big(H\ \mathbin{\rm and}\ ((H+(X\ll1))\mathbin{\rm xor}H)\big).
$$
Each one of X propagates through the immediately following run of unmarked positions. A carry entering a marked position stops there. This works even for adjacent marks. Apply it to each value field.
2. Occurrence residue. For mask T, deposit the fixed periodic pattern with a one at indices congruent to $j-1\bmod p$ (first bit index zero) into T. At a one-position this marks exactly the cumulative occurrence count congruent to j. Carry the result through nonoccurrences by operation 1. Before the first occurrence take residue zero. Combining the results for each residue and each possible input value gives **all prefix sums modulo p** of arbitrary input residues. If $p=2$, carryless multiplication of T by the all-ones word does the entire inclusive parity scan directly. For either solution, to reset on a supplied segment-start mask, subtract the global prefix sum immediately before each start, carried forward by operation 1.

### Segmented products in a fixed group

With chronological right multiplication, suppose H is a normal subgroup of G and we can already form segmented prefixes both in H and in the quotient. For each position i let $q_i$ be its prefix in the quotient, $q_{i-1}$ taken to be identity at a segment start. Pick fixed lifts r with identity mapping to identity. For the input $a_i$ compute
$$
  h_i=r(q_{i-1})\,a_i\,r(q_i)^{-1}\in H .
$$
These values are local in the masks. Their prefix products telescope against the lifts to give the desired product by right multiplying with $r(q_i)$. A solvable group has a composition series with prime cyclic factors. Use operation 2 and induction. For a 2-group only parity is needed. The trivial group costs no such operations.

### A local divisor, with the segmentation paid

We now handle **all** finite monoids satisfying the relevant subgroup condition, with arbitrary reset flags at the beginnings of disjoint segments. Once a product is available the remainder can depend on it, but an entire unknown number of ordinary binary-tree reduction layers would violate the word cost. The following induction depends only on the algebra.

Let data letters range over a subset including the unit. If they are all units use the group construction on the unit group. Otherwise choose one nonunit c. First recursively find all within-segment products $L_i$ of the suffix after the last c, replacing c by identity and also resetting at each c. The generator set has become smaller. For an occurrence of c let $B_i$ be the preceding L, or identity if starting a segment.

The local divisor is $D=cM\cap Mc$ with identity c and multiplication
$$
         (xc)\circ(cy)=xcy.
$$
It is well defined and associative by the two-sided presentations. It is a quotient of the submonoid $\{m\in M:cm\in Mc\}$ by $m\mapsto cm$. It is strictly smaller, since otherwise c would be a unit. Its subgroups retain the required restriction. For detail, a group in a finite quotient can be lifted to an image of a subgroup. In the preimage of the group take a minimal nonempty two-sided ideal I and an idempotent e in I. Its image is the group identity. The ideal maps onto the group, and $e I e$ is a group mapping onto it. Indeed every element of $e I e$ generates I as an ideal, so can be multiplied on both sides by members of $e I e$ to give e. In a finite monoid this implies invertibility. All three restrictions pass to subgroups and quotients.

Mark the positions in each segment from the first c onward using operation 1 (write one at a c, zero at a segment start unless it is also c). Hence mark the first c as well. Broadcast its $B_i$ as a value U. On the original positions, with the original resets, compute a segmented prefix in D whose input is c except at **subsequent** occurrences of c, where it is $cB_i c$. This second recursion strictly reduces monoid size. Let its result be $V_i$. Before the first c use $L_i$. From the first c onward the required product in M is
$$
                 U V_i L_i .
$$
The local multiplication has shared exactly the c at each join. All joins and segmentation have been paid with mask operations. The lexicographic induction on monoid size and input alphabet size terminates. No general parallel circuit simulation theorem, uniform bound on the constants, or hidden table of variable width is needed.

Finally group the original input in d-letter pieces and evaluate all products inside each by a fixed number of mask operations. Evaluate the whole pieces using S with identity adjoined, putting identities in the unused positions and storing actual values at the ends of the pieces. For each position combine the product of preceding pieces with its local prefix. A partial last piece causes no issue. This proves all three upper directions for the original unsegmented problem. For arbitrary optional resets one should use the full generated monoid criterion or apply the stable test directly to the augmented alphabet including reset actions.

### Why four matters

Ordinary transformations of four possible values have only solvable subgroups. A subgroup of transformations acts faithfully on the image of its identity, a set of size at most four. $S_4$ is solvable. Thus D suffices even for arbitrary reassignments, losses of possibilities and resets on a word of such actions. On two possibilities C suffices. On five possibilities arbitrary even permutations already support the last lower implication. A window leaving four statuses can admit a qualitatively different physical algebra from one leaving five. It is too early to infer the speed of any real decoder, since the status maps themselves have to be acquired.

### Background

For context, the circuit lower bounds used here are the classical results of Furst, Saxe and Sipser and subsequent work on parity and modular counting, and the Razborov and Smolensky lower bounds against modular circuits of conflicting prime characteristic. The width construction follows Barrington's theorem on bounded-width polynomial-length branching programs. For algebraic background see Barrington, Compton, Straubing and Thérien on regular languages in NC¹ and Diekert and Kufleitner on the local divisor technique. The point of giving the upper construction here is to require a constant number of **machine-word instructions** on masks, alongside the usual interpretation by circuits.
