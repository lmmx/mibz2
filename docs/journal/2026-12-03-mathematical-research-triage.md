# Mathematical research triage: Anthropic and OpenAI

3 December 2026 — conversation response preserved in prose, with the chat visualisations represented as Markdown tables and download controls replaced by the journal's local CSV link. Following the [permutation localisation and navigation expense discussion](2026-12-03-permutation-localisation-navigation-expense.md), the owner asked which other papers in Anthropic's repository and OpenAI's equivalent might be relevant to mibz2, and requested a score for every paper to prepare for comparable investigations.

**Filing only.** This is a literature-screening journal entry, not a work task, atlas admission, proof audit, experimental registration, or production result. The paper-level triage ledger is [mibz2_math_paper_triage.csv](2026-12-03-mathematical-research-triage/mibz2_math_paper_triage.csv), preserved byte for byte from the conversation attachment (739 data rows; SHA-256 `4c84f76bd455dc0997a1c9b57997eb7f53466578b66dabc4fd704732411d7c14`). The source snapshots were [Anthropic formal-math at 6bb031d](https://github.com/anthropics/formal-math/tree/6bb031d7ecd6f25331359cd20e5d4333f389da9b) and [OpenAI math at 3344da5](https://github.com/openai/math/tree/3344da59991ed94f9ba711217b29c1d760badfa6); the latter's [manuscript map](https://github.com/openai/math/blob/3344da59991ed94f9ba711217b29c1d760badfa6/CONTENTS.md) provides the family and ordinal identifiers used in the ledger.

---

I've identified the two collections:

| Repository | Current scope |
|---|---:|
| [Anthropic · formal-math](https://github.com/anthropics/formal-math) | 7 bundled papers, plus 2 externally authored formalised papers |
| [OpenAI · math](https://github.com/openai/math) | 730 manuscripts across 375 result families |

OpenAI's collection is particularly substantial. Its catalogue also includes research on computational complexity, graph algorithms, finite automata, discrete convexity and exact algebraic computation. ([Manuscript map](https://github.com/openai/math/blob/3344da59991ed94f9ba711217b29c1d760badfa6/CONTENTS.md))

I'm going to use a stricter relevance scale than mathematical similarity alone.

| Score | Meaning for mibz2 |
|---:|---|
| 5/5 | Priority investigation: a plausible transferable mechanism addressing an existing research problem |
| 4/5 | Strong candidate for a targeted mathematical investigation |
| 3/5 | Useful indirect technique or potential obstruction |
| 2/5 | Peripheral mathematical relevance |
| 1/5 | Remote connection, unlikely to justify investigation |
| 0/5 | No identifiable current application |

The priority is **operative knowledge**: techniques we could extract, falsify, price and potentially turn into executable capabilities, as we did with the invariant subspace paper. A high score will not imply that a theorem is independently verified or that it belongs in the atlas.

## The papers that immediately stand out

These are the first papers I would investigate in detail, in roughly this order. The scores concern what we might extract from their methods, not the prestige of the solved problem.

| Score | Paper | Potential extraction for mibz2 |
|---:|---|---|
| 5 | [Euclidean geometry in the asymptotic spectrum of tensors](https://github.com/openai/math/tree/main/preprints/Euclidean-geometry-in-the-asymptotic-spectrum-of-tensors-November-24-2026) | Mathematical prices for computational composition, locality and information transport |
| 5 | [Paths, trees and grids separate Valiant’s hierarchy](https://github.com/openai/math/tree/main/preprints/Paths-trees-and-grids-separate-Valiants-hierarchy-November-24-2026) | Structural limits of path, tree and shared-DAG representations |
| 5 | [Generalized Star Height at Most Three](https://github.com/openai/math/tree/main/preprints/Generalized-Star-Height-at-Most-Three-September-25-2026) | Finite-monoid computations, prefix codes and nested word representations |
| 5 | [Truly Subquadratic 3SUM and Truly Subcubic APSP](https://arxiv.org/abs/2610.06783) | Sparse, asymmetric graph decomposition and batched operations |
| 5 | [A polynomial-time 2-approximation for shortest common superstring](https://github.com/openai/math/blob/main/CONTENTS.md) | Economical shared spelling and overlap-aware dictionaries |
| 4 | [Finite tensor savings and exact Fourier circuits](https://github.com/openai/math/tree/main/preprints/Finite-tensor-savings-and-exact-Fourier-circuits-September-25-2026) | Sharing computation between compositions rather than separately evaluating each |
| 4 | [A latest-anchor induction with spectrally compact masks](https://github.com/openai/math/blob/main/CONTENTS.md) | Adaptive anchor-based identification and compact certificates |
| 4 | [A 2^o(n) Time Algorithm for 3-SAT](https://github.com/anthropics/formal-math/tree/main/eth) | Recursive tensor-network contraction with alternative grouping strategies |
| 4 | [Routing densities and representation contraction for Thorp sweeps](https://github.com/openai/math/blob/main/CONTENTS.md) | Partial permutation information, routing and structural contraction |
| 4 | [Strongly polynomial linear programming](https://github.com/openai/math/tree/main/preprints/Strongly-polynomial-linear-programming-November-24-2026) | Structural optimisation techniques whose costs do not grow with coefficient magnitudes |

**The November 24 tensor-geometry papers are particularly interesting.** Their explicit mathematical notion of a price for information shared between spatially separated sites resonates with your recent movement from discovering permutation products to understanding the computational expense of composing them.

## Complete scored catalogue

**Mathematical research triage**

739 papers · individual scores, rationales and sources

[Machine-readable CSV](2026-12-03-mathematical-research-triage/mibz2_math_paper_triage.csv) (the Excel catalogue was also provided in the conversation; only the CSV is filed here at the owner's request).

| Papers scored | High relevance | Top priority |
|---:|---:|---:|
| 739 | 37 | 5 |

| Score | Meaning | Papers |
|---:|---|---:|
| 5/5 | Priority investigation | 5 |
| 4/5 | Targeted reading | 32 |
| 3/5 | Reserve | 62 |
| 2/5 | Peripheral | 93 |
| 1/5 | Remote | 253 |
| 0/5 | No current lead | 294 |

## How I would organise the investigations

Rather than assigning researchers to entire papers indiscriminately, I would organise the literature around six questions already emerging in mibz2.

| Research direction | Principal paper IDs |
|---|---|
| Mathematical pricing of computation | 379.01, 379.02, 238.10 |
| Economical word representation | 128.01, 134.01–03 |
| Sparse construction and shared composition | A-01, A-02, 107.03, 130.02 |
| Permutation geometry and partial information | 238.02, 238.04, 238.06–09 |
| Adaptive selection and resource expenditure | 110.01, 125.01, 137.01, 380.01 |
| Structural impossibility and counterexamples | 129.02, 190.01, 293.01 |

The IDs correspond to the spreadsheet, which includes direct manuscript links for every high-priority candidate.

## Where I would begin personally

I would read **Euclidean geometry in the asymptotic spectrum of tensors** next.

It may help us develop something more consequential than another permutation product: a mathematical account of when a computational composition is intrinsically expensive, and when its expense is merely an artefact of its representation.

That is precisely the distinction we have been struggling to establish between the existence of attractive permutation products and their economical construction.

The catalogue is a complete first-pass relevance assessment, not a full reading of 739 proofs. I screened the titles and family descriptions, examined selected individual abstracts, and gave the strongest candidates manuscript-specific investigation proposals. The scores should be revised as we inspect their actual proof machinery.

No repository changes or atlas submissions have been made.
