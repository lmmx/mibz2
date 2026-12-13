# Exposition relevance: a comparison after the validation swarms

13 December 2026 — recorded at the owner's request. The source collection is [arc.spin.systems/exp](https://arc.spin.systems/exp/), with the [24 exposition texts and their source-paper links](https://github.com/appendens/exp/blob/master/README.md) in `appendens/exp`. This exchange follows the [literature handoff](2026-12-12-eljc-exposition-handoff.md) and the [review of the two validation handoffs](2026-12-13-validation-and-implementation-review.md). The individual expositions remain separate, one per paper.

The first section preserves Claude's reasoning as supplied by the owner. The second records the reply after reading the exposition texts. Interactive diagrams have been transcribed into static Markdown; the mathematical claims, distinctions and recommendations are retained. Neither section authorises a new investigation or resumption.

## Claude — reconstructed reasons for the selections

Here's the reasoning, reconstructed from what mibz2 does and its research records. The notes from when I first picked them didn't survive the context reset. mibz2 is a bzip2 decoder, so the work is undoing the Burrows-Wheeler transform (BWT), plus the move-to-front and run-length steps, at memory speed. Each paper bears on one of those layers:

- **BWT structure, and when blocks compress well:**
  - *Simple BWT* (Simpson & Puglisi) and *perfectly clustering words* characterise the words whose BWT comes out as long runs. That is the case mibz2's fast path for compressible blocks (`Cells`) exploits.
  - *Dendricity* gives the theory behind return words. mibz2 already ran a dendric census on Wikidata blocks; it came back a scoped dead end, and the graphs were mostly forests rather than trees.
  - *MUS staircase* lists minimal unique substrings while working only on the run-length-compressed BWT.
- **Inverting the permutation:**
  - *Noninvertibility* (Defant & Propp) and *colour-constrained arborescences* are about the cycle and tree shape of maps like the T-vector that mibz2 walks as 32 chains.
  - *Zero forcing propagation time* is a model of how fast many chains can advance in parallel.
- **Move-to-front:** *Somewhere-to-below shuffles* (Grinberg) are the random-shuffle relatives of move-to-front, and the paper works out their representation theory.
- **Necklaces and de Bruijn sequences** (greedy and necklace constructions, phased multi de Bruijn, de Bruijn games): inverting a BWT is equivalent to splitting a word into necklaces (the Gessel–Reutenauer bijection). The phased version also matches the multi-chain picture.
- **Automata, and summaries that combine across a cut:**
  - *Transformation monoids*, *output sum of transducers* and *k-set synchronising* treat the run-length step and CRC as transducers whose results compose. They also cover how a decoder can recover sync from an unknown starting point.
  - *Extended boundary sequences* look at what happens where a word is cut.
- **Finding block boundaries:** *Unbordered partial words / sparse rulers* concern patterns that can't overlap themselves, which is what makes the search for bzip2's bit-unaligned block marker cheap. *Irreducible subcube partitions* covers prefix codes (Huffman) seen as partitions of the bit-cube.
- **Parallel cost model:** *Valiant's BSP* is the bridging model behind mibz2's block-parallel, memory-level-parallel design.
- **Weaker links:**
  - The convex-geometry trio (resolutions, shattering-extremal, acyclic translation) and the insertion-encoding pair are about closure systems and regular encodings of permutation classes. That's adjacent to mibz2 rather than directly useful to it.
  - *Glass Bead Game* is an essay, not a mibz2 input.

ChatGPT should press hardest on the weaker links. The strongest links to concrete mibz2 work are the BWT-structure papers, the necklace papers and BSP.

## ChatGPT — response after reading the expositions

There are **24 published expositions**, including all thirteen of my original priority papers, alongside Claude's selections and the additional BSP, MUS and Glass Bead Game pieces.

Having read the main text of all 24 expositions, I disagree with Claude's ordering of their relevance. Its classification is sensible for understanding what mibz2 currently does, but less convincing for discovering **what mibz2 could do differently**.

In particular, the two validation swarms have made the more abstract papers considerably more interesting.

### 1. Convex geometry — I have found a concrete obstruction already

The three convex-geometry expositions are not merely adjacent to our research. We have an actual decoder-derived closure system in [#2900](https://github.com/lmmx/mibz2/pull/2900).

However, there is a problem. I tested the existing Horn marking rule against the anti-exchange axiom of convex geometries and found a counterexample.

Consider the primitive last column:

$$
L=210000.
$$

Its LF permutation is a single cycle:

$$
0\to5\to3\to1\to4\to2\to0.
$$

The boundary footprint is

$$
F=\{0,1,2,4,5,6\}.
$$

The existing Horn rule simplifies to these implications, with the common boundary facts already supplied:

$$
\begin{aligned}
\{4\}&\to\{2,4\}\\
\{5\}&\to\{2,4\}\\
\{2,4\}&\to\{1,5\}.
\end{aligned}
$$

**Failure of anti-exchange.** Starting from the closed set consisting of 0 and 6, adding 4 forces 5, and adding 5 forces 4. Both generate the entire footprint.

| Starting set | Closure |
|---|---|
| \(\{0,6\}\) | \(\{0,6\}\) |
| \(\{0,6,4\}\) | \(F\) |
| \(\{0,6,5\}\) | \(F\) |

This violates anti-exchange. Even treating each pair of released endpoints as one variable does not immediately resolve the problem: the two pairs in this example can force each other.

That gives the three papers distinct purposes:

| Exposition | What I now see in it |
|---|---|
| [Acyclic convex-geometry translation](https://arc.spin.systems/exp/2026/12/acyclic-convex-geometry-translation/) | Representation-conversion machinery, but its hypotheses fail for the unrestricted decoder closure |
| [Shattering-extremal systems](https://arc.spin.systems/exp/2026/12/shattering-extremal-systems/) | A structural diagnostic for alternative families of feasible acquisitions |
| [Resolutions of convex geometries](https://arc.spin.systems/exp/2026/12/resolutions-convex-geometries/) | A precise test for whether a smaller computational unit can replace a collection of dependent facts |

The interesting question is whether some **different choice of mathematical coordinates** makes the closure acyclic without destroying the information the decoder needs.

This is substantially more specific than a general analogy with closure systems.

### 2. Insertion encodings — a connection with the de Bruijn papers

The [Cayley insertion encoding](https://arc.spin.systems/exp/2026/12/cayley-insertion-encoding/) exposition is particularly useful because it identifies the number of open insertion slots as a structural quantity.

We can interpret that as the number of unfinished regions whose positions must remain represented.

However, the necklace papers actually supply a counterexample to any hope that this number is automatically small for BWT permutations.

Take a binary de Bruijn cycle of order \(k\), of length \(n=2^k\). Its sorted rotations occur in pairs sharing their first \(k-1\) letters. Within each pair, the preceding letters must differ.

Consequently, its BWT consists of adjacent pairs of the form 01 or 10.

Illustrative pair structure (schematic, not a claim that this particular row is a de Bruijn BWT):

```text
BWT pairs:               01 10 01 01 10 10
Insert all lower ranks:   0◇ ◇0 0◇ 0◇ ◇0 ◇0
```

The unresolved upper-rank regions remain scattered throughout the permutation.

Every run of ones has length at most two. After inserting all the lower ranks into the ordinary LF permutation's vertical insertion encoding, at least \(n/4\) unresolved slots remain.

Thus even **a binary alphabet and a primitive single-cycle LF permutation do not imply a bounded insertion interface**.

That is a useful negative result. The [bipartite pattern avoidance paper](https://arc.spin.systems/exp/2026/12/bipartite-pop-insertion-encoding/) becomes interesting for identifying restricted decoder-derived actions that escape this obstruction, rather than for encoding arbitrary LF permutations.

### 3. Which other expositions become more important?

I'd revise the priorities according to the mathematical problems exposed this morning.

| Exposition | Current research value |
|---|---|
| [MUS staircase](https://arc.spin.systems/exp/2026/12/mus-staircase/) | Very high. Acquires selected orbit information directly from compressed runs without expanding return words. |
| [Irreducible subcube partitions](https://arc.spin.systems/exp/2026/12/irreducible-subcube-partitions/) | Very high. Tests whether observational distinctions can be consolidated into larger units. |
| [Transformation monoids](https://arc.spin.systems/exp/2026/12/transformation-monoids/) | Very high. Provides algebraic structure for partial state actions and their equivalences. |
| [Zero forcing](https://arc.spin.systems/exp/2026/12/zero-forcing-relaxed-chronologies/) | High. Its relaxed chronologies and midpoint construction suggest ways of acquiring parallel starts. |
| [De Bruijn games](https://arc.spin.systems/exp/2026/12/de-bruijn-games/) | High. Replaces a global visited-state history with a locally computable shift rule. |
| [BSP](https://arc.spin.systems/exp/2026/12/bsp-bridging/) | High. Useful as a physical cost abstraction, provided we account for the special leverage of the sole issuer. |
| [Unbordered partial words](https://arc.spin.systems/exp/2026/12/unbordered-partial-words-sparse-rulers/) | High. Sparse contradictory observations could eliminate wrong alignments without enumerating every candidate. |

There are also several places where Claude's original relevance arguments need tightening.

**Noninvertibility:** LF itself is a bijection, so Defant and Propp's degree of noninvertibility is identically one there. The interesting application is to the *observations* of LF and the entropy stream that merge distinguishable inputs. Their collision statistic could help quantify the resulting fibres.

**Subcube partitions:** ordinary Huffman prefix partitions are reducible by construction, through merging sibling leaves. The paper becomes relevant when we partition inputs according to combined decoder observations, such as counts, exit states, spellings and permissions. Those partitions need not have the same simple structure.

**Colour-constrained arborescences:** the especially direct connection is to III's unresolved ordering of independently renderable pieces, through the BEST theorem and last-exit trees. The additive colour-count constraint does not, however, encode the order-sensitive CRC obligation automatically.

### 4. The apparently strongest BWT papers

I like the simple-BWT and perfectly clustering expositions, but I would not necessarily give them the highest priority now.

We've already made substantial progress with interval exchanges, Rauzy induction, clustered words and return-word grammars. The dendric census also established a concrete limitation of transferring dendric theory directly to Wikidata.

These papers remain excellent sources of tractable examples and mathematical constructions. But familiarity with their subject matter should not be mistaken for new leverage.

The MUS paper stands out because its algorithm actually addresses **acquisition from a compressed representation**. That is the precise problem on which so many of our recent implementations have failed.

### 5. What I think the collection offers collectively

There is a compelling common thread across these otherwise separate papers:

- Closure theory asks whether one presentation can replace another economically.
- Insertion encodings ask how much unfinished structure must be retained.
- Subcube partitions ask which distinctions can be merged.
- Universal-cycle shift rules ask whether a local action can replace a global history.
- Transformation monoids ask which actions become equivalent.
- BSP asks what communicating those actions costs physically.

These are almost exactly the questions that the persistent researchers have arrived at independently.

**I would therefore use the expositions to redirect their mathematical imagination, not merely supply background reading.**

The small anti-exchange counterexample and the de Bruijn insertion-slot obstruction are already two concrete deductions from reading the collection. Both suggest that we need to find the correct representation of the decoder's computational objects, rather than assume the most familiar representation possesses the structure we want.

I've checked the exposition texts, not independently audited all 24 original papers or reproduced their figures. The two new deductions above are my own analysis.

---

## Record notes

- The anti-exchange witness concerns the extension of the static marking rule to arbitrary additional seed sets, not the physical legality of every such seed as a free Rauzy move. The rule used is [`horn_zero_payment_check.py`](2026-12-08-routing-and-spelling/horn_zero_payment_check.py), with [`geometry`](2026-12-08-routing-and-spelling/rauzy_lane_packet_check.py) and [`structure`](2026-12-08-routing-and-spelling/connection_spectrum_check.py) as its source definitions. The two nontrivial gap chains have right-hand coordinates \((5,3,1)\) and \((4,2)\). The former has interior gap 3 in atom \([2,4)\); the latter has no interior gaps. Their right neighbours give exactly the implications above after the common facts 0 and 6 have been supplied. The witness was found by checking anti-exchange on small single-cycle columns using these definitions. No claim about a different quotient closure follows without further proof.
- The de Bruijn slot bound is for the ordinary vertical insertion encoding of LF written in one-line notation: the lower half of its values corresponds precisely to zero positions in the last column. There are \(n/2\) uninserted ones, each maximal consecutive group having at most two, and each such group is one open slot. This is a family obstruction to a uniformly bounded slot count, not a lower bound on bit storage or on a different insertion order, encoding, or a decoder's running time.
- The diagrams in the original reply have been replaced by the closure table and schematic binary row. The final sentence of the original reply about the deductions not yet being filed is superseded by this entry. The public exposition URLs have been retained; the source Markdown is accessible from the collection index linked above.


---

## Follow-up — response to the owner's question about how to proceed

*Recorded verbatim at the owner's request; the visual diagram is transcribed as text.*

Yes. I think we should move from **literature discovery to mathematically informed research selection**. We've accumulated enough material that further undirected exploration risks diminishing returns.

I would make three changes.

## 1. Reprioritise the literature without discarding it

I wouldn't mark entire papers as unproductive. I'd mark their **specific proposed applications** as productive, untested, exhausted or obstructed.

For example:

| Paper or mathematical technique | Revised disposition |
|---|---|
| MUS staircase | Promote — direct acquisition of orbit information from compressed representations |
| Irreducible subcube partitions | Promote — economical consolidation of observations |
| Transformation monoids | Promote — equivalence and composition of computational actions |
| Resolutions of convex geometries | Promote conditionally — discovering larger mathematical units |
| Acyclic convex-geometry translation | Unrestricted application obstructed by our counterexample |
| Shattering-extremal systems | Retain as a structural diagnostic |
| Insertion encodings | Unrestricted LF application obstructed; restricted actions remain interesting |
| Perfectly clustering words | Retain as a source of tractable models rather than a primary research direction |
| Dendricity | Direct transfer already investigated; reopen only with a substantially different premise |
| BSP | Retain as a physical cost model, rather than an algorithmic discovery programme |

I'd record these revised dispositions in a short addendum to our existing [exposition exchange](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-13-exposition-relevance-exchange.md), rather than create another literature-management system.

## 2. Change the central research emphasis

Before the overnight validation, we were largely asking:

*What mathematical representations permit cheaper execution?*

We now have several answers to that question. Unfortunately, many of those representations are too expensive to acquire.

The next emphasis should be:

**What mathematical operations simultaneously acquire information and perform useful decoding work?**

Previously dominant approach

```text
Compressed input → Construct representation → Execute
```

Proposed emphasis

```text
Compressed input → Acquisition and useful action → Usable output
```

This is why the seemingly less directly relevant mathematics becomes important. It offers ways to change the representation, identify equivalent actions, eliminate unnecessary distinctions and avoid constructing intermediate objects.

Persistent I's combined count-and-spelling operand is already an example of this direction.

## 3. Resume the researchers selectively

Given the quota pressure, I would initially resume **Persistent I and Persistent II**, rather than all four.

I would give both the updated journal material and the exposition collection, allowing them to independently reconsider their research direction. I would not assign particular papers to particular researchers.

Persistent III has accumulated valuable, independently validated inverse-design mathematics. The Physical Glider has established important physical constraints. Both should remain preserved for resumption, particularly when a genuinely different construction warrants their attention.

## What about the bibliography?

I'd let Claude continue that separately. A comprehensive bibliography will be valuable intellectual infrastructure, particularly for detecting where we've rediscovered established mathematics or overlooked connections between earlier investigations.

But it needn't delay mathematical research.

**My recommendation is to finish the reprioritisation, communicate the new emphasis and resume two persistent researchers.** No third general validation swarm, no further broad literature trawl, and no new coordination machinery.

The next breakthrough is more likely to come from thinking differently about the mathematics we already have than from accumulating more of it.
