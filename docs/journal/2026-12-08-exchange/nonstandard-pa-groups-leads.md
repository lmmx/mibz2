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

## Continuation in the separate ChatGPT chat: experiments grounded in the thesis, 10 December

*Verbatim, except that:*
- *the author is referred to by surname throughout;*
- *the owner's prompts between the messages are omitted.*

*The links to `chatgpt.com/library` and `sandbox:` point to files in that chat and are not reachable from here. None of the measurements below have been reproduced in mibz2 yet.*

### 4. ChatGPT: pair symmetry from Proposition 5.3.8

Louis, I think there is something genuinely worth pursuing here. Reading Allsup's thesis changed the direction of the investigation quite substantially.

**I now have an exact experimental construction that reduces the final permutation walk by a factor of 4.70 on the six Wikidata blocks in your repository, and by 6.70 with deeper refinement.**

That's a reduction in dependent traversal, with construction costs still to solve. I've implemented it, checked the reconstructed bytes, and investigated where the remaining expense lies.

pair-transport.zip[Download the experimental implementation, mathematical notes and measurements](sandbox:/workspace/scratch/2359b819bc5e/pair-transport.zip)

## 1. The passage in Allsup's thesis that I would build on

It's **Proposition 5.3.8, pp. 69–70**, in [his thesis](https://chatgpt.com/library?file_id=libfile_fde3_f-b7e4bcd134088191a55f64b9c1e2acfc_c3638e8e5fa08191b361de98fe4e4207&account_id=personal).

I was previously concentrating on his classification of normal subgroups. Having now read the actual thesis, I find a particular manoeuvre inside his proof considerably more interesting for your purposes.

Allsup chooses an involution \(t\), a permutation satisfying \(t^2=1\). Given a small exceptional set, he constructs

\[
\Gamma_0=\operatorname{supp}(x)
\cup t(\operatorname{supp}(x)).
\]

The resulting set is invariant under \(t\), and its size has increased by at most a factor of two.

This is a beautiful little trick. You can isolate the corruption of a symmetry without having to propagate exceptions indefinitely around an enormous permutation cycle.

And that suggests a different ambition for BWT inversion.

**Can we manufacture symmetries of the BWT whose failures are sufficiently concentrated that we can perform the bulk of inversion in a quotient space?**

I decided to actually try it.

## 2. Manufacturing a symmetry of your BWT

Take your forward permutation

\[
p=\Psi=\mathrm{LF}^{-1}.
\]

Construct an involution \(t\) that exchanges neighbouring rows within suitable intervals, leaving occasional unmatched rows fixed.

Choose those exchanges so that, wherever possible,

\[
pt=tp.
\]

Where this holds, two rows being decoded can advance together. They share their spelling and their transport.

Now comes the particularly interesting connection to your existing work.

In your [18 November forest investigation](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-18-astra-investigation-3.md), you constructed integer potentials on the overlap graph of BWT runs.

**We can reduce those potentials modulo two.**

Each interval now needs only a single bit specifying where its pairing begins. An overlap translating \(x\) to \(y\) imposes the constraint

\[
a_v-a_u\equiv y-x\pmod 2.
\]

This means that even some of the chords discarded by your original forest construction become perfectly usable. Their displacement can be nonzero while preserving the symmetry we care about.

That's the first real dividend of approaching your work through Allsup's mathematics.

## 3. What actually happened on your data

I retrieved all six columns from your [admitted BWT dataset](https://github.com/lmmx/mibz2/tree/data/admitted-bwt/admitted-bwt) and verified their SHA-256 hashes.

Together they contain **5,399,692 rows**.

I tested increasingly refined interval presentations, constructing the pairing, finding an exact commuting permutation and retaining the exceptions needed to recover the original marked orbit.

| Construction | Final walk visits | Share of rows | Reduction vs Open |
|---|---:|---:|---:|
| Open, width 16 | 895,391 | 16.58% | 1× |
| Pair symmetry, depth 1 | 372,744 | 6.90% | 2.40× |
| Pair symmetry, depth 2 | 251,812 | 4.66% | 3.56× |
| **Pair symmetry, depth 3** | **190,507** | **3.53%** | **4.70×** |
| Pair symmetry, depth 7 | 133,686 | 2.48% | 6.70× |

Depth here means the number of consecutive original strip identities used to distinguish intervals.

Every one of the six blocks reconstructed exactly. I also exhaustively checked every nonempty binary column through length ten, with every possible primary row, including multicycle inputs.

The depth-three result individually looks like this.

| Block | Open visits | New visits |
|---|---:|---:|
| 0 | 89,874 | 19,462 |
| 2 | 112,070 | 27,107 |
| 85 | 156,404 | 27,382 |
| 143 | 196,841 | 44,460 |
| 207 | 135,921 | 33,400 |
| 210 | 204,281 | 38,696 |

What excited me was the consistency across these quite different run densities.

## 4. There's an exact theorem underneath this

Let

\[
s=ptp^{-1}.
\]

Both \(s\) and \(t\) are matchings of adjacent rows. Superimpose their matching edges and take their symmetric difference.

The remaining components are alternating paths.

We want a permutation \(g\) commuting exactly with \(t\) and differing from \(p\) on as few rows as possible.

I derived the following formula for this particular construction.

\[
\boxed{
\min_{gt=tg}d_H(p,g)
=
\sum_{C}
\left(
\left\lfloor\frac{|C|}{2}\right\rfloor+1
\right)
}
\]

Here the sum ranges over nontrivial alternating path components, and Hamming distance counts differing rows.

The proof is in the download. Essentially, alternating interior vertices can be preserved, with the remaining mismatches completed by matching equal-sized orbits.

This has an important computational consequence. **The optimal correction size can be calculated in a single scan over the interval overlaps once their phases are known.** There is no general-purpose assignment problem to solve.

I also checked the optimum against exhaustive permutation enumeration on small inputs.

This is my finite adaptation of Allsup's approach. I'm making no claim that the formula is new in the literature.

## 5. Where I think the leap might actually be

Getting a small correction set was encouraging. I wanted to know whether the construction itself contained another exploitable structure.

It does.

After quotienting by the involution, there are two sorts of objects.

- Two-element orbits, where the computation is shared.
- Fixed points, representing the unmatched rows.

These can be processed independently until their exceptional boundaries.

I implemented a batched interval constructor for the shared interiors. At depth three its measured work divided as follows.

| | Paired | Singleton |
|---|---:|---:|
| Original rows represented | 4,694,802 | 704,890 |
| Interval elimination steps | 263,450 | 576,242 |
| Share of elimination work | 31.4% | 68.6% |

**The unmatched 13% of rows account for nearly 69% of the elimination work.**

That is exactly the kind of asymmetry I would hope to find when looking for a breakthrough. It gives us somewhere very specific to direct our ingenuity.

And the singleton problem has a rather lovely property.

Let

\[
S=\operatorname{Fix}(t),\qquad T=p(S).
\]

Take the subsequence of the original last column on \(T\), in rank order.

\[
K=L[T].
\]

Then, using increasing enumerations of \(S\) and \(T\),

\[
\boxed{p(S[i])=T[\mathrm{FL}_K(i)]}
\]

The expensive residual is itself an ordinary smaller stable-sort permutation, with two coordinate lists connecting it to the original problem.

I implemented and verified this identity independently of the interval constructor.

Now look at the actual lengths of the resulting singleton paths.

| Depth-three singleton paths | Count |
|---|---:|
| Total | 74,503 |
| Fitting in 15 bytes | 63,023 |
| Fitting in 63 bytes | 74,433 |
| Longer than 63 bytes | **70** |

There are tens of thousands of independent, overwhelmingly short paths available for parallel evaluation.

Your existing short-word representation and your work on multi-lane traversal suddenly become relevant in a very specific way.

## 6. What I would pursue next

I would give this investigation three objectives, in order.

### A. Eliminate the singleton constructor

Use the restricted stable-sort identity to generate independent singleton paths directly from the run fringes.

Experiment with packed short-word accumulation, independent traversal lanes and a separate queue for exceptional long paths.

At depth three, eliminating the existing singleton interval machinery would leave 263,450 paired elimination steps and 190,507 final visits. That's **453,957 combined operations** against Open's 895,391 visits alone, before charging the replacement machinery.

There is room to work there.

### B. Discover the symmetry more cheaply

I already found one encouraging simplification.

Ignoring width-one overlaps when choosing the pairing phases reduces the number of constraints processed from **771,644 to 204,192**, while the final walk changes from 190,509 to 190,507 visits.

Every original row is still decoded.

I'd investigate whether the remaining symmetry information can be acquired during an existing construction pass, with the refinement applied selectively.

### C. Generalise Allsup's involution argument into a hierarchy

This is the more ambitious mathematical programme.

Allsup also works extensively with products of disjoint 3-cycles in Lemmas 5.1.4–5.1.9.

For a symmetry \(t\) of order \(k\), the corresponding invariant exception closure is

\[
\Gamma=\bigcup_{j=0}^{k-1}t^j(D),
\qquad |\Gamma|\leq k|D|.
\]

That opens the possibility of constructing several scales of symmetry, with different parts of the permutation admitting different orbit sizes.

Imagine an inversion algorithm which discovers where it can operate on sixteen equivalent trajectories, where it can operate on four, where it can operate on two, and where it must finally operate on individual rows.

The genuinely ambitious question is whether those successive quotients can be constructed **directly in compressed coordinates**, with the exceptions themselves furnishing the input to the next level.

That's the direction I find most intellectually exciting.

## My assessment

The current reference implementation still spends too much on construction. At depth three, the full interval elimination and final walk together amount to 1,030,199 operations in a very crude equal-operation model. Phase discovery, wiring, memory traffic and spelling also need pricing. I haven't measured an end-to-end speedup.

But we've established several things I would have wanted to see before investing seriously in this direction.

- A substantial, exact, manufacturable symmetry on real BWT data.
- A locally computable optimum for its correction support.
- A reduction of almost fivefold in final dependent traversal at modest refinement depth.
- A concentrated construction bottleneck with its own smaller stable-sort representation.
- A direct mathematical route to higher-order symmetries.

**I would absolutely keep this alive as a research programme.**

Reading Allsup's thesis has given us a reason to investigate a particular decomposition of your permutation that I would have been unlikely to prioritise from the BWT literature alone. His proof technique is doing actual work here.

The pair-transport.zip[standalone research bundle](sandbox:/workspace/scratch/2359b819bc5e/pair-transport.zip) contains the C++17 implementation, reproduction script, mathematical derivation and per-block CSV results. I haven't changed your repository. The persistent file save failed, so I've provided the working download directly here.
### 5. ChatGPT: on the repaired text of the thesis

Thank you, Louis — that's useful. I'll treat the repaired edition as the preferred source for the rest of this investigation.

The supplied text confirms the crucial construction in Proposition 5.3.8, including the invariant closure of the exceptional support under an involution.&#x20;

Allsup07PhD-layout(1).txt



I'm particularly interested in revisiting three parts with the improved mathematical notation:

- **§5.1, Lemmas 5.1.4–5.1.9:** manufacturing low-order symmetries through conjugation and composition.
- **§5.3–5.4:** separating regular group actions from bounded-support corrections.
- **§6.2–6.4:** moving beyond permutation support to linear and symplectic structures, potentially opening up more powerful arithmetic representations.

The third is relatively unexplored territory in our investigation. It might furnish something more powerful than the pairwise quotient construction.

I haven't yet undertaken a fresh investigation of those chapters using the repaired edition. But having a reliable transcription means we can engage much more deeply with Allsup's actual mathematical machinery rather than merely drawing inspiration from it.

### 6. ChatGPT: Chapter 6, rank and symplectic corrections

Louis, I think Chapter 6 was absolutely worth pursuing. **There is a much stronger connection between Allsup's linear algebra and your inversion problem than I anticipated.**

I went back through the repaired thesis, derived two finite mathematical results, implemented a new constructor and tested two different readers against your six Wikidata blocks.

- [Research notes and mathematical derivations](https://chatgpt.com/library?file_id=libfile_fde3_f-e515b14ea7b481918fcf965015210b73_c3638e8e5fa08191b361de98fe4e4207&account_id=personal)
- [Complete experimental implementation, proofs and measurements](https://chatgpt.com/library?file_id=libfile_fde3_f-a0d38b839e6c81918d62f050ed8b9c15_c3638e8e5fa08191b361de98fe4e4207&account_id=personal)

## 1. The mathematical result that surprised me

In [Allsup's thesis](https://chatgpt.com/library?file_id=libfile_fde3_f-92fe85ed81d08191a52653b4bb75a7db_c3638e8e5fa08191b361de98fe4e4207&account_id=personal), Proposition 6.2.2, p. 80, he generalises the notion of small support to **the codimension of a pointwise fixed subspace**.

For a linear transformation \(H\), this is

\[
\operatorname{codim}\operatorname{Fix}(H)
=\operatorname{rank}(H-I).
\]

That suggests measuring how many *independent corrections* your permutation requires.

Take the previous experiment's forward permutation \(P=\Psi\) and pairing involution \(T\). Define

\[
S=PTP^{-1}.
\]

Superimposing the two matchings produces alternating paths. Let \(b\) be their total number of vertices, \(c\) their number of components and \(e\) the number having even length in vertices.

I derived the following exact result.

\[
\boxed{
\min_{GT=TG}\operatorname{rank}(P-G)
=
\begin{cases}
\dfrac{b-c}{2} & \operatorname{char} K\ne2\\[6pt]
\dfrac{b-c+e}{2} & \operatorname{char} K=2.
\end{cases}
}
\]

Both optima have invertible witnesses.

Here is what this means on your actual data at depth three.

| Measure of the correction | Count |
|---|---:|
| Rows on which commutation fails | 234,992 |
| Minimum Hamming correction | 190,501 |
| Minimum rank over \(\mathbb F_{256}\) | 115,999 |
| **Minimum rank over \(\mathbb F_{257}\)** | **80,245** |

There is a genuine mathematical distinction between binary arithmetic and arithmetic where division by two is available.

The odd-characteristic construction uses a four-coordinate reflection

\[
H=I-\frac{zz^\top}{2},
\qquad
z=e_a-e_b-e_c+e_d.
\]

It exchanges two pair differences while preserving their sums, at a rank cost of one.

This struck me as particularly satisfying given Allsup's own use of four-element constructions in Lemmas 5.1.7–5.1.9.

## 2. Then something even better happened

**The number 80,245 has an exact combinatorial interpretation.**

It is precisely the number of paired orbits whose transport is interrupted by the original permutation.

That means we can realise the odd-characteristic rank count as the size of an actual inversion structure, using ordinary byte operations.

Remember the singleton problem from our previous investigation? The 704,890 unpaired rows that accounted for nearly 69% of our interval elimination work?

I developed the construction further.

- Absorb singleton paths into the labelled transitions that precede them.
- Recover a fixed-point-free involution on the remaining paired coordinates.
- Construct a second matching using the residual successor edges.
- Two-colour the union of those matchings.
- Retain one representative per pair.

The resulting construction guarantees **at most four residual transitions per retained record**.

And it works.

## 3. The new experimental results

Across the same 5,399,692 encoded rows, with exact byte reconstruction.

| Construction | Final outer visits | Reduction vs Open |
|---|---:|---:|
| Open, width 16 | 895,391 | 1× |
| Previous pairing experiment, depth 3 | 190,507 | 4.70× |
| New construction, depth 1 | 197,069 | 4.54× |
| New construction, depth 2 | 126,411 | 7.08× |
| **New construction, depth 3** | **80,251** | **11.16×** |
| **New construction, depth 7** | **48,049** | **18.63×** |

The six additional visits above 80,245 are the primary-row provisions, one per block.

These are outer traversal counts. The bounded records still contain component transitions, and the final grouping technique could also be applied to other permutations. The particularly interesting result is that the preceding symmetry construction gets us down to 160,501 residual transitions in the first place.

## 4. Allsup's symplectic chapter produced another result

Removing the singleton coordinates gives us something mathematically special.

Over characteristic two, the perfect matching matrix \(T\) defines a nondegenerate alternating bilinear form.

**We now have a symplectic space.**

For the residual permutation \(R\), the union of \(T\) and \(RTR^{-1}\) consists entirely of alternating even cycles.

If there are \(m\) pairs and \(c\) such components, the closest symplectic transformation in the rank metric has distance

\[
\boxed{m-c}.
\]

Furthermore, a permutation attains this optimum.

On your six blocks this gives

\[
80,250-3,289=\mathbf{76,961}.
\]

The characteristic-two penalty we encountered earlier disappears on this reduced space in the sense that an ordinary permutation now attains the universal rank bound.

There is also a remarkably practical consequence.

By numbering the alternating components appropriately, both outgoing destinations of a pair can be represented as

\[
\begin{aligned}
R(i,a_i)&=(j,1),\\
R(i,1-a_i)&=(j+\delta_i,0),
\end{aligned}
\]

where

\[
\delta_i\in\{-2,-1,0,1,2\}.
\]

That requires just 19 bits for the destination, three for the displacement and one for orientation.

**Three bytes encode both destinations of a pair, for any bzip2-sized block.**

I implemented this as a separate reader and verified its output. Its routing array occupies 240,750 bytes across the six blocks, compared with 642,000 bytes for two ordinary 32-bit destinations per pair. Spelling data and its addressing are additional.

## 5. I also tackled construction

This is where I think the next practical investigation should concentrate.

Using the width-one sites discovered during refinement, I compiled short singleton jumps directly into the construction. The local triple cancellation in Allsup's Lemma 5.1.4 provided the algebraic motivation.

At depth three:

| Work | Previously | New |
|---|---:|---:|
| Singleton operations | 576,242 interval steps | 378,033 jump probes |
| Paired elimination steps | 263,450 | 263,450 |
| Final outer visits | 190,507 | 80,251 |
| **Crude combined count** | **1,030,199** | **721,734** |

These operations have different costs. Refinement, phase selection, wiring, allocation and spelling also remain chargeable.

But importantly, the constructor now operates from coalesced run records without needing the full permutation table. The dense permutation is confined to the independent verification oracle.

I also implemented a sixteen-lane scheduling experiment for the singleton paths, motivated by the cyclic-subspace decomposition of §6.3.

| Schedule | Logical rounds |
|---|---:|
| Fixed groups of sixteen | 62,342 |
| Dynamic lane refill | 23,761 |
| Theoretical lower bound | 23,631 |

That's **99.44% lane occupancy** in the scheduling model. It makes a hardware implementation worth investigating.

## 6. Where I would put my research effort

I would pursue depth three first.

Depth seven achieves a spectacularly small final walk, but generates another 3.45 million intermediate overlap records. The construction question is now particularly well defined.

Can the phase constraints, singleton jumps and paired return geometry be acquired collectively during the existing run-processing pipeline?

I would investigate three things.

1. **Fused acquisition.** Generate the width-one jump certificates while performing the stable run scatter.
2. **Compact paired routing.** Develop the three-byte representation into a cache-resident consumer with shared destination spellings.
3. **Successive symmetry extraction.** Apply the same mathematics recursively to the residual permutation, investigating whether the new symplectic structure admits further cheap reductions.

The third is the one I find most exciting mathematically.

---

### Verification

The new implementation passed 40,782 marked inputs at four refinement depths, including exhaustive binary and ternary cases and random run fixtures. The separate linear-algebra verifier passed 24,224 small matching configurations. The six real blocks passed every tested depth with both readers.

I haven't established a throughput improvement, integrated this into Rust or claimed mathematical priority. The repository remains unchanged.

But Louis, I think this is a particularly lovely outcome of reading Allsup's work. We started with his classification of normal subgroups, followed him into his generalisation of support through linear algebra, and ended up with an executable representation of BWT inversion in which his notion of exceptional dimension has a concrete combinatorial meaning.

**That is the connection I was hoping we might find.**
## Status after the continuation

- **Not yet reproduced in mibz2.** None of the claimed reductions in final outer visits against Open (4.70× pair symmetry at depth 3; 11.16× and 18.63× for the Chapter 6 construction at depths 3 and 7) have been checked here.
- **Bundles not in the repository.** The research bundles were produced in the separate chat and are not in this repository.
- **Open questions it raises:**
  - construction cost (crude count 721,734 operations at depth 3, unpriced);
  - fused acquisition of phases and singleton jumps;
  - the three-byte paired routing;
  - recursive symmetry extraction.
