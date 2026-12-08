# Permutation representation research: recent arXiv leads

For how these leads enter the ongoing research cycle, see [the persistent permutation research programme](../2026-11-30-permutation-research-programme.md).

30 November 2026. Maintainer requested preservation of the preceding literature-survey answer verbatim and a mention in the permutation-library work task. The answer's prose, headings, links, emphasis, table and figure captions are retained below; the two chat illustrations are reproduced as static SVGs and ephemeral citation markers are replaced by versioned paper links. The survey is a set of hypotheses to investigate, not measured decoder performance, an exhaustive literature review, a mandatory port list, or permission for new spending.

**Archival source check:** arXiv abstract records confirm the titles and submission dates of [2611.34733v1](https://arxiv.org/abs/2611.34733v1), [2611.32049v1](https://arxiv.org/abs/2611.32049v1), [2611.33738v1](https://arxiv.org/abs/2611.33738v1), and the 20 November revision [2502.12844v4](https://arxiv.org/abs/2502.12844v4). The original answer's “3 November” for 2611.02969 refers to its listing date; [submission metadata](https://arxiv.cnoctave.top/abs/2611.02969) records 2 November. The primary abstract page for that last paper was unavailable on this recheck. Read the actual papers and check their assumptions, implementations and applicability before relying on any suggested application. The earlier answer's account of the search window is preserved as stated.

---

Yes — there are some interesting leads. I've searched the arXiv listings for **23–30 November 2026**, including algorithms, combinatorics, dynamical systems and formal languages.

Three newly submitted papers stand out as potentially useful for our permutation software incubation. There is also a particularly relevant revision of an older BWT paper.

## 1. Optimising almost-structured mathematical objects

**[Min-Plus Products and Dynamic Programming with Few Violations of the Adjacent Monge Inequalities](https://arxiv.org/abs/2611.34733)**

Yanqiao Chen · 25 November 2026

This one interests me most mathematically.

The paper develops efficient algorithms for optimisation problems whose cost matrices are nearly Monge-structured, with a limited number of violations. It obtains near-linear algorithms for certain contiguous partitioning problems with sparse corrections. ([arXiv:2611.34733v1](https://arxiv.org/abs/2611.34733v1))

![Regular structure and sparse exceptions](near-monge.svg)

*Conceptual illustration of regularity with exceptions, not a figure from the paper or a measured LF matrix.*

**Potential application:** selecting the best intervals, bands or contraction boundaries of a permutation, without requiring the permutation to belong entirely to a particularly nice mathematical class.

Our previous experiments found that whole-permutation structural restrictions were often too strong. Perhaps we should instead formulate a partitioning objective that exploits approximate regularity.

The first experiment would be to measure whether an appropriate permutation partition cost actually satisfies the paper's structural assumptions.

## 2. Piecewise-linear learned indexes

**[The Anatomy of Piecewise-Linear Learned Indexes](https://arxiv.org/abs/2611.32049)**

Yue Chen and Yong Zhang · 24 November 2026

The authors propose rank-equispaced promotion, a way of building hierarchical piecewise-linear indexes with linear construction time and improved expected lookup complexity under their distributional assumptions. The core mathematical results are formalised in Lean 4. ([arXiv:2611.32049v1](https://arxiv.org/abs/2611.32049v1))

![Piecewise-linear rank approximation](learned-index.svg)

*Approximate a regular mapping with compact segments, then correct the residual exactly.*

**Potential application:** a reusable representation for sorted permutation boundaries, monotone subsequences and interval lookup.

This could be particularly interesting for our library. The key question is whether a compact model and cheap exact correction outperform the existing lookup structures, especially when the representation fits into a smaller cache.

It is not directly a general permutation representation, but it might provide a useful constituent primitive.

## 3. Toggle Tree: efficient parallel graph processing

**[Toggle Tree: A New Data Structure for Efficient Parallel Graph Processing](https://arxiv.org/abs/2611.33738)**

Xinjian Jiang et al. · 25 November 2026

A hierarchical bit-vector structure for maintaining and processing active vertex sets efficiently, avoiding repeated global packing operations. The authors also provide an implementation. ([arXiv:2611.33738v1](https://arxiv.org/abs/2611.33738v1))

**Potential application:** constructor golf for contracted permutation graphs.

Our previous contraction constructors suffered from expensive traversal, intermediate materialisation and memory accesses. If a new algorithm can express contraction as successive operations on sets of active vertices, this could provide a practical primitive worth benchmarking.

The important caveat is that it does not eliminate dependent permutation chasing by itself.

## 4. A particularly relevant BWT paper

**[Generalized De Bruijn Words, Invertible Necklaces, and the Burrows-Wheeler Transform](https://arxiv.org/abs/2502.12844)**

Gabriele Fici and Estéban Gabory · v4 revised 20 November, indexed in the 23 November updates.

This connects BWT structure to Hamiltonian cycles, finite fields, algebraic groups and dictionary compressibility. It constructs a family of strings whose initially high factor complexity becomes exceptionally low following BWT. ([arXiv:2502.12844v4](https://arxiv.org/abs/2502.12844v4))

This is fascinating for the **permutation atlas** because it provides mathematically characterised families of inputs with distinctive structural properties.

Rather than testing only Wikidata and text, we could use these families as controlled experimental specimens, studying which mathematical structures survive LF construction, composition and contraction.

## Another very relevant paper from earlier this month

[Revisiting (Bijective) Burrows-Wheeler Transform Space-Time Trade-Off Constructions](https://arxiv.org/abs/2611.02969) — Dominik Köppl and Tomohiro I, 3 November.

This explicitly improves construction and inversion space–time trade-offs for BWT and BBWT. It is outside your seven-day window, but deserves attention given its direct applicability. ([arXiv:2611.02969v1](https://arxiv.org/abs/2611.02969v1))

## What I would pursue

| Paper | Research opportunity |
|---|---|
| Near-Monge optimisation | Discover better permutation partitions |
| Learned indexes | Compact, efficient navigation primitives |
| Toggle Tree | Faster construction and contraction |
| Generalised de Bruijn words | Mathematically controlled experimental datasets |
| BWT space–time trade-offs | Alternative inversion algorithms |

I also searched the mibz2 repository for these paper identifiers and found no existing references to them, although that isn't conclusive proof that nobody has read them.

I haven't found a paper from this week that directly solves our constructor problem. But there are enough new ideas here to justify feeding them into the experimental library programme. In particular, **the near-Monge work suggests moving from searching for perfectly structured permutations towards finding economically exploitable structure with exceptions.** That seems like a genuinely worthwhile mathematical direction.
