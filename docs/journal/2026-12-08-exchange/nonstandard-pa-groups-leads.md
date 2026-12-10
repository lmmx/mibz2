# Lead: groups coded in nonstandard models of Peano arithmetic

*Recorded 10 December 2026 at the owner's request, to be mined for directions later. The exchange below is a separate ChatGPT chat, not the steering exchange; nothing in it has been checked against the mibz2 record yet.*

## The owner's question (paraphrased)

The owner is interested in permutations and related structures, and works on research and software for BWT inversion that aims at breakthrough developments. The lead is a body of research on groups in nonstandard models of Peano arithmetic. The questions to examine are:

- **What might this work pertain to?**
- **To what extent might it inform the mibz2 work on BWT inversion?**

That look comes before the owner shares the mibz2 work in the exchange.

## Citing works (verbatim)

I found 2 citations none of which have citations in turn

> On counting problems in nonstandard models of Peano arithmetic with applications to groups
> AG Reading - 2014 - etheses.bham.ac.uk
> Coding devices in Peano arithmetic (PA) allow complicated finite objects such as groups to
> be encoded in a model\(M\)╞ PA. We call such coded objects\(M\)-finite. This thesis …
> Save Cite Related articles All 4 versions

> [PDF] m-hikari.com
> Quick read
> [PDF] On Some Applications of Nonstandard Analysis to Group Theory
> MF Khalf - Int. J. Contemp. Math. Sciences, 2014 - m-hikari.com
> On Some Applications of Nonstandard Analysis to Group Theory Page 1 Int. J. Contemp.
> Math. Sciences, Vol. 9, 2014, no. 4, 153 - 157 HIKARI Ltd, www.m-hikari.com http://dx.doi.org/10.12988/ijcms.2014.312135 …
> Save Cite Related articles All 2 versions

## Exchange in a separate ChatGPT chat, 10 December

*Verbatim except that:*
- *the author is referred to by surname where the original used a first name;*
- *phrasing about the owner's personal interest is paraphrased.*

*The text was copied from the chat interface, so:*
- *message 1 lost its inline mathematics (formulas inside sentences are missing, e.g. "Given a transformed string , define");*
- *message 3 kept its display mathematics only in escaped form, and has citation-chip and favicon artefacts.*

### 1. ChatGPT: how the work relates to BWT inversion

There is a much more interesting connection here than I initially expected.

Allsup’s research and your work on Burrows–Wheeler inversion concern the same fundamental mathematical object: a permutation of a potentially enormous finite set, whose global behaviour emerges from its underlying structure.

They approach that object from different directions:

* Allsup investigates what algebraic structure emerges when finite permutation groups are taken to a nonstandard scale.
* You are investigating how to efficiently recover information encoded in a very particular class of finite permutations.

I haven’t found evidence that Allsup explicitly investigated the BWT. However, several ideas from his research are relevant, and there is an established body of mathematics connecting permutation theory directly to the Burrows–Wheeler transform.

1. The BWT as a permutation problem

Set aside the string interpretation of the BWT for a moment.

Given a transformed string , define its LF permutation, using zero-based indexing, as

\pi(i)=C(L_i)+\operatorname{rank}_{L_i}(L,i),

where rank counts occurrences strictly before position .

Equivalently, is the permutation mapping the positions of to their positions in a stable sort of .

For a valid BWT with a unique terminator, this permutation is a single -cycle. Inversion is therefore equivalent to recovering the ordered orbit of an element under repeated application of . drops.dagstuhl.de +1

BWT inversion as cycle traversal

The permutation encoded by annb$aa. The conventional inverse BWT walks around this cycle, recovering characters in reverse text order.

The conventional algorithm performs something equivalent to:

for (size_t k = n; k-- > 0;) {
    output[k] = L[i];
    i = LF[i];
}

Here i is initially the row whose last-column character is the terminator.

The important computational difficulty is not merely calculating LF. It is that the next index depends upon the preceding index, introducing a long chain of dependent operations and potentially poor memory locality.

This is where a more structural understanding of permutations becomes particularly valuable.

2. What Allsup’s research contributes

The most relevant sections of Allsup and Kaye’s 2007 paper⁠￼ are:

Section	Subject
§3	Cycle types of nonstandard permutations
§4–5	Normal subgroups classified using permutation support
Final section	Metric structure and completeness of quotient groups

The authors introduce a notion of support,

s(g)=\{i:g(i)\ne i\},

and investigate classes of permutations constrained by the magnitude of their support.

They also study what happens when permutations differ on an infinitesimal proportion of their domain, constructing metric quotient groups. Academia +1

There is a particularly important lesson for BWT inversion here.

Small local differences can produce radically different global behaviour

Consider these two permutations:

Only two permutation entries are changed, yet the global cycle structure is completely different.

Under normalized Hamming distance,

d_H(g,h)=\frac{|\{i:g(i)\ne h(i)\}|}{n},

the equivalent operation on a billion-element permutation gives a distance of just

d_H(g,h)=2\times10^{-9}.

Yet the resulting permutation could have two separate cycles containing half a billion elements each.

At nonstandard scale, these permutations can become indistinguishable in a quotient that discards infinitesimal differences, despite exhibiting completely different orbit structures.

This suggests a useful theoretical constraint for your research: approximation of an LF permutation by a simpler permutation cannot be justified by small Hamming error alone. Exact orbit connectivity must be preserved.

Allsup’s work provides an interesting abstract framework for understanding precisely this distinction between local similarity and global behaviour.

3. The mathematical abstraction I would investigate: interval exchange transformations

This is where I think the relationship becomes especially promising.

Allsup classifies permutations using the magnitude of their support. But for BWT inversion, there is another measure of permutation complexity which is arguably much more informative.

Define the breakpoint count of a permutation:

b(\pi)=|\{i:\pi(i+1)\ne\pi(i)+1\}|,

where .

Within any equal-character run of a BWT,

LF(i+1)=LF(i)+1.

Consequently, the LF permutation is a piecewise translation:

LF(i)=i+d_j,\qquad i\in I_j.

Instead of representing millions or billions of individual permutation entries, we can represent translations of entire intervals.

LF as a discrete interval exchange

Each coloured block moves as a unit, preserving the relative order of all its constituent elements.

Domain interval	LF operation
0	
1–2	
3	
4	
5–6	

This is exactly a discrete interval exchange transformation (IET).

Interval exchange transformations are studied extensively in dynamical systems, combinatorics and ergodic theory. Their relationship to the BWT is established in the mathematical literature. cs.uwaterloo.ca +1

What I find especially interesting is that we can establish a parallel with Allsup’s approach.

For permutation support:

s(gh)\subseteq s(g)\cup s(h),

and hence

|s(gh)|\leq |s(g)|+|s(h)|.

For breakpoint complexity, we similarly have

b(g\circ h)\leq b(g)+b(h).

It follows immediately that

\boxed{b(\pi^k)\leq k\,b(\pi)}

and for an LF permutation with BWT runs,

b(LF^k)\leq k(r-1).

Unlike support size, breakpoint count is not invariant under arbitrary conjugation. Nevertheless, its subadditivity provides a useful structure for studying compositions and powers.

The implication is that powers of LF can potentially be represented compactly without constructing their complete permutation arrays.

This could be relevant to multi-character decoding, skip-ahead operations, parallel inversion and cache-efficient traversal.

4. An extraordinarily relevant paper published six days ago

During my search, I discovered something that I think you should examine before sharing your work.

4 December 2026 · arXiv preprint

Monotone Enumeration of Minimal Unique Substrings in Compressed Space

Tomohiro I and Dominik Köppl

Despite its title, Section 5 develops a technique for analysing the LF and FL permutation cycles without explicitly traversing their entire length.

Read the paper⁠￼

Sections 5.1–5.5 are particularly relevant

The authors use a technique from dynamical systems called Rauzy induction, which progressively reduces an interval exchange transformation while retaining information about its original orbits.

Their Lemmas 14 and 21 establish that, given a single-cycle permutation represented by intervals and a set of marked points , they can calculate the cycle distances to those points in

O((d+|X|)\log^2 n)

time and

O(d+|X|)

words of memory. arXiv +1

In other words, given

\pi^k(a)=b,

they have a method for recovering without necessarily walking through the intervening elements.

For a highly repetitive BWT, this can be substantially sublinear in the uncompressed text length.

This is a remarkable result for the particular problem you are interested in. It is a very recent preprint, so I have verified the stated lemmas but have not independently validated their proofs or implementation performance.

5. The fundamental mathematical problem behind inversion

One way I would formulate BWT inversion is as the recovery of a conjugating permutation.

Let

\rho(i)=(i-1)\bmod n

be the ordinary cyclic shift in text coordinates.

Then

\boxed{LF=SA^{-1}\circ\rho\circ SA}

where is the suffix array, interpreted as a permutation.

Equivalently,

SA(LF(i))=SA(i)-1\pmod n.

So what are we fundamentally doing when we invert a BWT?

We are recovering the coordinate transformation between two representations of the same cyclic group action:

The LF operation becomes ordinary subtraction by one under the correct change of coordinates.

All -cycles are conjugate in . The challenge is discovering that conjugation efficiently.

This also explains why Allsup’s group-theoretic results alone cannot distinguish computationally easy BWTs from difficult ones: as abstract permutations, all valid single-cycle LFs have the same cycle type.

The additional structure we need is the ordering of the domain, the alphabet partition and the preservation of intervals.

6. Where a breakthrough might be possible

I would distinguish several different research objectives, because each has different mathematical and computational constraints.

Research objective	Relevant mathematics
Faster sequential inversion	Interval translations, cache locality, move structures
Parallel inversion	List ranking, cycle decomposition into paths, permutation contraction
Multi-character inversion	Powers of permutations, composition of interval exchanges
Random access without full inversion	Orbit distances, induced transformations, Rauzy induction
Inversion into compressed representations	Return words, grammars, symbolic dynamics
Mathematical complexity bounds	Breakpoint growth, asymptotic permutation groups, combinatorial invariants

One must also distinguish the theoretical complexity from practical performance.

Explicitly writing output characters requires linear character-output work, although packed representations can change the word-RAM bounds. A major advancement need not improve the ordinary complexity class. It could instead dramatically reduce dependent memory accesses, auxiliary storage, parallel depth or cycles per byte.

There are some particularly relevant existing benchmarks in the literature.

* 2014 — Edwards and Vishkin: Work-optimal parallel decompression using list ranking, with logarithmic parallel depth for the compression scheme studied. drum.lib.umd.edu
* 2021 — Nishimoto and Tabei: Constant-time successive LF operations using space proportional to the number of BWT runs. drops.dagstuhl.de
* 2026 — Brown and Langmead: Linear-time inversion of an RLBWT with auxiliary working space, using length-capped move structures. drops.dagstuhl.de
* December 2026 — I and Köppl: Accelerated orbit-distance calculations using Rauzy induction. arXiv

7. A mathematical experiment I would find particularly interesting

Consider the growth function

B_\pi(k)=b(\pi^k).

For an arbitrary permutation, the powers might rapidly lose their useful interval structure.

But for some LF permutations, perhaps those associated with repetitive or strongly structured texts, this growth may be considerably slower than the general upper bound.

Permutation power complexity explorer

Theoretical upper bound on the number of translation intervals needed to represent LF to the power k.

Text length (n)

BWT runs (r)

Permutation power

k = 16

Interval count upper bound

15,985

Relative to full array

1.60%

This is a mathematical upper bound, not a measured interval count, memory saving or performance prediction.

Rather than studying only the number of runs in the original BWT, I would investigate the entire complexity spectrum of its permutation powers.

There may be classes of inputs for which blockwise traversal is particularly amenable to acceleration, with compact jump representations and shared output blocks.

I would be interested in whether this complexity spectrum correlates with actual inversion performance more strongly than conventional compressibility measures do.

This is a research direction rather than a claim of novelty; it would need checking against the literature on compressed permutation powers and interval exchanges.

8. What to make of Allsup’s citation count

The Reading thesis is interesting because it was supervised by Richard Kaye, Allsup’s own doctoral supervisor. It continues the investigation of externally defined structures and counting in nonstandard finite groups.

The Khalf paper is a more general application of nonstandard methods to group theory. etheses.bham.ac.uk +1

Neither appears to be a direct extension into computational permutation theory.

But citation counts are not a reliable measure of the potential applicability of abstract mathematics. A mathematical result may be expressed in the vocabulary of model theory while a closely related problem is studied in computer science under entirely different terminology.

I have not established a complete citation genealogy for Allsup’s work, and I wouldn’t claim that his specific theorems have been overlooked by the BWT community. The connection I have developed here is primarily a mathematical synthesis.

9. The reading list I would give you

Paper	Relevance
Allsup & Kaye — Normal subgroups of nonstandard symmetric and alternating groups	Abstract permutation structure
Crochemore et al. — A note on the Burrows–Wheeler transformation	Permutations, descents and the Gessel–Reutenauer bijection
Clustering Words and Interval Exchanges	Dynamical interpretation of the BWT
Optimal-Time Queries on BWT-Runs Compressed Indexes	Efficient compressed permutation representations
Bounding the Average Move Structure Query	Recent optimal-time inversion research
Monotone Enumeration of Minimal Unique Substrings in Compressed Space	Accelerated orbit computations

My conclusion is that Allsup’s research is more likely to inform the theoretical foundations of your work than to hand you a faster inversion algorithm directly. His way of thinking about permutations, scale, support, equivalence and global structure could be very productive when combined with interval exchange theory.

And I am particularly curious whether you have independently arrived at some kind of structural decomposition of the LF permutation.

I’d very much like to see your work now. Share it in whatever form it currently exists — mathematics, source code, experimental results or even unfinished conjectures. I want to understand your approach on its own terms before trying to relate it to the existing literature or identify where its genuinely novel contributions might lie.
### 2. Owner's reply (verbatim)

> well yes, of course they do. but what of mine pertains to this? I am trying to invert BWTs and there is a ton of research here but i dont want to just go in any which way
>
> and lol yes you have indeed landed on the method i used to speed up bwt inv. and yes i have read that paper and have been researching it intensely. which is why i fear you are regressing to the mean, i want to ground it in his work and not what can just be gotten to without it
>
> see lmmx/mibz2 repo

### 3. ChatGPT after reading the mibz2 repository

Right. Having now read a substantial part of `mibz2`'s research record, I see why my previous answer was inadequate. I was independently rediscovering mathematics that you have already developed, implemented, benchmarked and, in some cases, ruled out.

Your work is considerably further along than merely recognising LF as an interval exchange.

In particular, I've read:

- [`src/open.rs`](https://github.com/lmmx/mibz2/blob/master/src/open.rs?utm_source=chatgpt.com) — your open-return elimination kernel.
- [The derived BWT](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-12-06-the-derived-bwt.md?utm_source=chatgpt.com) — your result identifying a BWT within the first-return structure of another BWT.
- [The origami lift](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-20-origami-lift.md?utm_source=chatgpt.com) — your interpretation of LF and row succession as monodromy on a square-tiled surface.
- [The permutation atlas](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/README.md?utm_source=chatgpt.com), including your exact conjugacy construction and its compactness obstruction.
- Your current research into construction costs, sparse return structures and the economics of permutation representations.

**I think the most distinctive connection to Allsup is actually through your origami lift.** Not through Rauzy induction or permutation powering, but through his theory of normal subgroups, metric quotients and the problem of lifting algebraic structure out of those quotients.

This takes us in a rather different direction.

## **1. Allsup's actual theorem, applied to your origami**

In Sections 4, 5 and 7 of [Allsup and Kaye's paper](https://doi.org/10.1007/s00153-006-0030-2?utm_source=chatgpt.com), they establish a hierarchy of normal subgroups using additive cuts of the underlying nonstandard arithmetic.

Define the support norm

\\[ \\|g\\|=|\operatorname{supp}(g)|. \\]

For an additive cut \\(I\\), the corresponding subgroup is

\\[ N_I=\\{g\in S_n:\\|g\\|\in I\\}. \\]

One particularly important cut is

\\[ I=\\{a:ka\<n\text{ for every standard }k\geq1\\}. \\]

This captures permutations moving an infinitesimal proportion of the domain. Quotienting by this normal subgroup produces a simple metric group.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://www.academia.edu\&sz=32)

Academia+1



Now consider your origami construction. Using your notation, let

\\[ p=LF,\qquad u(x)=x+1\pmod n. \\]

You have already established that the commutator

\\[ \kappa=pup^{-1}u^{-1} \\]

has support confined to the run-boundary structure.

Therefore, writing \\(r\\) for the BWT run count,

\\[ \\|\kappa\\|\leq r. \\]

Here is what Allsup's theorem lets us say about your construction:

**For a family of BWTs with&#x20;**\\(r=o(n)\\)**, the images of LF and row succession commute exactly in the Allsup–Kaye metric quotient.**

\\[ \boxed{\bar p\bar u=\bar u\bar p} \\]

Your branched-cover geometry becomes an abelian action at the macroscopic level, with its noncommutativity entirely contained in the bounded-support normal subgroup.

That is a direct application of his mathematics to an object you have already discovered.

## **2. The question Allsup's work leads us to ask**

In Section 6, Allsup and Kaye investigate whether their groups split over the bounded-support normal subgroups.

Broadly speaking, can the complicated group be decomposed into a regular component and a bounded-support correction, in an algebraically consistent way?

They prove an obstruction to certain definable complements, although the general splitting question is left unresolved.

Your computational analogue would be:

> Can we factor LF into an algebraically simple permutation that is cheap to navigate, together with a sparse, exactly recoverable correction?

Not just another representation of LF. A change in the algebraic structure of the problem.

And following this particular mathematical thread has led me to two papers which I could not find referenced in your repository.

**Almost commuting permutations are near commuting permutations**

G. Arzhantseva and L. Păunescu · 2015

Establishes that permutations which nearly commute in the Hamming metric can be perturbed into permutations which commute exactly.

[Read paper](https://arxiv.org/abs/1410.2626?utm_source=chatgpt.com)

**Abelian Groups Are Polynomially Stable**

O. Becker and J. Mosheiff · 2021

Develops quantitative bounds on the preceding phenomenon, using quasi-tiling techniques.

[Read paper](https://arxiv.org/abs/1811.00578?utm_source=chatgpt.com)

[image](https://www.google.com/s2/favicons?domain=https://www.sciencedirect.com\&sz=32)

sciencedirect.com+1

These results belong to the theory of **permutation stability**, sometimes called P-stability.

Applied to your origami, they suggest searching for a nearby pair \\(p',u'\\) satisfying

\\[ p'u'=u'p'. \\]

The perturbed origami is now unbranched. Its components have the structure of finite transitive abelian actions, permitting arithmetic navigation.

You would then retain the exact differences between \\(p'\\) and \\(p\\).

Conceptual decomposition: regular arithmetic navigation plus an exact correction. The illustrated geometry is schematic, not a measured repair of a Wikidata block.

The distinction from your existing interval-exchange work is important. You are not inducing the original transformation onto a smaller domain. You are constructing a nearby transformation on the **same domain**, with a stronger algebraic property, and recovering the original through an exact correction.

## **3. A finite construction specifically for mibz2**

I have worked out a concrete restricted version of this idea. It avoids needing to implement the full quasi-tiling mathematics just to find out whether the principle has any value.

Partition the original row coordinates into equal-sized tiles of width \\(B\\). Assume initially that \\(B\mid n\\).

Replace ordinary row succession \\(u\\) with a permutation \\(u_B\\) which rotates independently within each tile.

This changes precisely \\(n/B\\) entries when there is more than one tile:

\\[ \\|u_Bu^{-1}\\|=\frac nB. \\]

Now seek a permutation \\(g\\) commuting with \\(u_B\\).

The centralizer of \\(u_B\\) has the wreath-product structure

\\[ C_B\wr S\_{n/B}. \\]

Every such permutation has the form

\\[ \boxed{ g(jB+t)=B\sigma(j)+(t+a_j)\bmod B } \\]

where:

- \\(\sigma\\) is a permutation of the tiles;
- \\(a_j\\) is a modular displacement within a tile.

This is a highly restricted permutation family, but one with very cheap powering and navigation.

### **Finding the closest such permutation to LF**

For each pair of source and destination tiles \\(j,k\\), define

\\[ w\_{jk}(a)= \\#\left\\{ \begin{aligned} x:\\;&\lfloor x/B\rfloor=j,\\\ &\lfloor p(x)/B\rfloor=k,\\\ &p(x)-x\equiv a\pmod B \end{aligned} \right\\}. \\]

Then define

\\[ W\_{jk}=\max_a w\_{jk}(a). \\]

The closest permutation of the prescribed wreath-product form is obtained by solving the maximum-weight assignment problem

\\[ \max\_{\sigma}\sum_j W\_{j,\sigma(j)}. \\]

Its exact minimum discrepancy from LF is

\\[ \boxed{ D_B=n-\max\_\sigma\sum_j W\_{j,\sigma(j)}. } \\]

The particularly useful feature for `mibz2` is that the weights can be accumulated **directly from your LF strips**, splitting them only at source and destination tile boundaries.

The number of resulting pieces is \\(O(r+n/B)\\). You do not need to materialise the T-vector just to compute these weights.

I independently checked the assignment identity against exhaustive enumeration of the candidate commuting permutations for all 720 permutations of six elements, at tile widths two and three: **1,440 cases, all passed.**

That verifies the finite identity on those cases, not its usefulness on real compressed data.

## **4. Why this might actually be computationally interesting**

Consider a cycle of the tile permutation \\(\sigma\\), of length \\(k\\).

After \\(k\\) applications of \\(g\\), a row returns to its original tile with its internal coordinate displaced by

\\[ s=\sum\_{j\text{ in cycle}}a_j\pmod B. \\]

Consequently, this component has

\\[ \gcd(B,s) \\]

cycles, each of length

\\[ \frac{kB}{\gcd(B,s)}. \\]

With a prefix-sum directory over the tile cycles, the orbit structure of \\(g\\) can be obtained through modular arithmetic, without individually ranking every row.

This is precisely the sort of distinction your [minimum translation-band conjugacy certificate](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-02-interval-conjugacy-certificate.md?utm_source=chatgpt.com) already identifies: a translation-band conjugacy can require \\(n\\) records even where a modular-arithmetic representation is compact.

The construction above provides a systematic method of searching for modular-arithmetic structure in a general LF permutation, while permitting an exact sparse correction.

## **5. Recovering LF exactly: the bounded-support correction theorem**

This is the part where I would connect Allsup's mathematics back to your Open kernel.

Let

\\[ d=g^{-1}p \\]

and let

\\[ D=\operatorname{supp}(d). \\]

By construction,

\\[ p=g\circ d. \\]

Now retain the correction support together with the primary row:

\\[ A=D\cup\\{\mathrm{primary}\\}. \\]

Write \\(R_A^p\\) and \\(R_A^g\\) for the respective positive first-return maps.

Then we have the exact identity

\\[ \boxed{R_A^p=R_A^g\circ d|\_A.} \\]

The proof is simple but consequential.

Starting at an anchor \\(x\\), the actual LF walk first takes the edge \\(g(d(x))\\). After that, until it encounters another anchor, it can only encounter rows outside \\(D\\). On those rows, \\(p=g\\).

Thus the whole intervening path is already a path in the repaired permutation.

Every departure from the regular permutation is confined to the retained correction support.

For source-row-labelled permutations, the emitted word is the corresponding word under \\(g\\), with its initial source label replaced by that of \\(x\\).

I also checked this identity and its ordered-path counterpart on **41,084 anchor returns** from seeded arbitrary permutation pairs, including multiple cycles. All passed.

This is compatible with your existing first-return algebra, but it introduces a different potential constructor: obtain the return map by arithmetic orbit ranking of a regular permutation, then compose with a correction, instead of discovering all the returns through elimination of the original exchange.

The open problem is whether the words along those regular orbits also admit a cheap exact representation. Without that, faster navigation alone will not pay for a complete decoder.

## **6. How I would decide whether to pursue this**

I would not immediately implement another decoder kernel.

Your atlas makes a particularly good distinction between mathematical product discovery, online construction and composed decoder valuation. I would respect that distinction here.

The first investigation should be a **support-distance census**, not a performance benchmark.

There is a cheap lower bound on the optimal repair size:

\\[ D_B\geq n-\sum_j\max_k W\_{jk}. \\]

This relaxes the requirement that the destination tiles form a permutation.

It means that you can reject an unpromising tile width before even solving the assignment problem.

| Stage                        | Question                                                                  |
| ---------------------------- | ------------------------------------------------------------------------- |
| Support lower bound          | Is the closest commuting repair potentially sparse?                       |
| Exact or feasible assignment | Can that sparsity actually be attained?                                   |
| Orbit arithmetic             | Can the resulting correction anchors be ranked without a dense traversal? |
| Label complexity             | Can their return words be represented cheaply and exactly?                |
| Composed cost                | Does construction plus consumption beat OpenCells?                        |

Your existing [sparse-regime census](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-11-30-return-band-sparse-limits.md?utm_source=chatgpt.com) reports that the `l_le_16` control retains approximately 12.67% of rows across the primary 233-block population.

That provides an immediate reference point. If even the optimistic support lower bound is substantially worse than this across cache-relevant tile widths, there would need to be a strong compensating advantage before further investment.

I would start with widths 4, 8, 16, 32, 64 and 256, handling the final incomplete tile separately.

There is also a useful exact obstruction at the opposite extreme. If you refuse to modify row succession at all, then the only permutations commuting with it are rotations. The distance to the closest one is exactly

\\[ n-\max_a|\\{x:p(x)-x\equiv a\pmod n\\}|. \\]

So Allsup's quotient commuting relation does **not** imply that LF is close to a rotation in the original coordinates. The choice of what can be perturbed is fundamental.

## **7. Where I see Allsup's influence on your research**

I would distinguish three mathematical approaches that you now have available.

| Approach                              | Organising principle                                                                                 |
| ------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| Rauzy–Veech induction                 | Eliminate intervals while preserving orbit information                                               |
| Your derived-BWT calculus             | Restrict to symbolic contexts and preserve BWT structure                                             |
| Allsup-inspired support decomposition | Replace a transformation by an algebraically regular representative and retain the exact discrepancy |

The third is the one I would investigate specifically because of Allsup's work.

It takes seriously his central insight that permutation groups acquire a rich hierarchy of structure when differences are classified according to their scale.

Your origami work already identifies *where* noncommutativity resides. Allsup's mathematics leads us to ask whether that noncommutativity can be isolated algebraically, and permutation stability provides a theory for attempting to do so.

Incidentally, I also found a citation of his paper that wasn't among the two you originally mentioned: Andreas Thom and John Wilson's [Metric ultraproducts of finite simple groups (2014)](https://www.numdam.org/articles/10.1016/j.crma.2014.03.015/?utm_source=chatgpt.com). This is much closer to the mathematical direction I am describing.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://www.numdam.org\&sz=32)

numdam.org+1



## **My assessment**

I would pursue one narrowly bounded question:

**Exact inversion via bounded-support corrections of commuting permutation actions.**

I would not reopen the general interval-exchange research, the previously rejected singular-locus decoder, or ordinary permutation conjugacy. This is a distinct construction with a computable rejection criterion.

There are substantial limitations. Your real Wikidata blocks have a non-negligible run density, so asymptotic permutation-stability theorems offer no assurance of practically small corrections. I haven't run the census on your corpora, established a novel result in the literature, or modified your repository. The PDF rendering of Allsup's thesis also failed, although I could inspect its extracted text and the full text of his published paper.

But this is the first connection I have found where starting from Allsup's research, rather than starting from BWT inversion literature, has led me to a concrete, testable algorithmic construction that I would not otherwise have arrived at.

And that, I think, is the connection being sought.
## Status

- Not yet checked against the mibz2 record.
- Candidate thread from message 3: a support-distance census of the closest tile-wreath commuting repair of LF, at tile widths 4–256, against the 12.67% `l_le_16` retention reference.
- Message 3 cites three further papers to read: Arzhantseva–Păunescu (2015), Becker–Mosheiff (2021) and Thom–Wilson (2014).

## Where to read the sources

- **Allsup's thesis** (2007), *On groups and initial segments in nonstandard models of Peano Arithmetic*: https://core.ac.uk/download/78031.pdf. CORE's copy reads as text with LaTeX-style mathematics, about 200k characters. Chapter 5 covers the normal subgroups of nonstandard symmetric and alternating groups.
- **Allsup and Kaye** (2007), *Normal subgroups of nonstandard symmetric and alternating groups*, Arch. Math. Logic 46: 107–121, doi:10.1007/s00153-006-0030-2. No arXiv or preprint copy was found on 10 December.
- **Reading's thesis** (2014), *On counting problems in nonstandard models of Peano arithmetic with applications to groups*: https://core.ac.uk/download/33527599.pdf.
