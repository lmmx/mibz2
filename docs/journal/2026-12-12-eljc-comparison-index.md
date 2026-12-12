# Electronic Journal of Combinatorics — filed comparison index

[Exposition handoff for Claude](2026-12-12-eljc-exposition-handoff.md) — detailed individual rationales for the 13 priorities, the 50 strong supporting papers, and the complete compact index of 243 conditional leads. Read after the existing ten-paper exposition batch; not a request to write up every retained candidate.

12 December 2026. Owner-requested broad literature screen for mibz2, in descending issue order, starting at the [publisher archive](https://www.combinatorics.org/ojs/index.php/eljc/issue/archive). This is a comparison, not a research admission, a proof audit, an implementation, or a benchmark.

## Coverage

The broad screen has reached the end of archive page 1: 34 regular issues, 1,983 papers screened at least by title, 514 retained candidates. Every retained row gives a paper link, score, reading depth, relevance, and a discriminator for possible transfer. The 1,469 nonretained titles are grouped by issue count; they are not given individual rejection notes. Counts follow publisher listings as observed (including the noted numbering anomaly in volume 32 issue 4). 

| Year | Issues | Titles screened | Retained | Detailed filing |
|---|---|---:|---:|---|
| 2026 | 33(4)–33(1) | 269 | 61 | [Read](./2026-12-12-eljc-comparison.md) |
| 2025 | 32(4)–32(1) | 237 | 51 | [Read](./2026-12-12-eljc-comparison.md) |
| 2024 | 31(4)–31(1) | 245 | 61 | [Read](./2026-12-12-eljc-comparison-2024.md) |
| 2023 | 30(4)–30(1) | 195 | 52 | [Read](./2026-12-12-eljc-comparison-2023.md) |
| 2022 | 29(4)–29(1) | 234 | 69 | [Read](./2026-12-12-eljc-comparison-2022.md) |
| 2021 | 28(4)–28(1) | 226 | 57 | [Read](./2026-12-12-eljc-comparison-2021.md) |
| 2020 | 27(4)–27(1) | 244 | 67 | [Read](./2026-12-12-eljc-comparison-2020.md) |
| 2019 | 26(4)–26(1) | 216 | 55 | [Read](./2026-12-12-eljc-comparison-2019.md) |
| 2018 (partial) | 25(4)–25(3) | 117 | 41 | [Read](./2026-12-12-eljc-comparison-2018.md) |
| **Total** | **34 issues** | **1,983** | **514** | |

Scores from the filed rows (not estimates of probability of success): 13 priority (5), 50 strong (4), 243 conditional (3), 208 reserve (2). Of these, 67 have an abstract-level check (A) and 447 are title-level hypotheses (T). No full-text audit is claimed. Every transfer must independently pass its mathematical hypotheses and a fully paid construction/evaluation comparison.

**Complementary whole-archive coverage:** a separate, independently filed [whole-archive screen](2026-12-12-eljc-whole-archive-screen.md) reports checking all archive entries (1994–2026, including Dynamic Surveys) under a narrower words/permutations/automata topic filter. It includes older references such as Simpson and Puglisi on simple BWTs (2008), Steinberg on transformation monoids (2010), and transducer output sums (2015). Its recorded comparison cursor is the earlier snapshot at volume 29; this index supersedes that cursor only for the broad pass. The two scopes and scores are not interchangeable. Do not treat the older issues as broadly screened or add their candidates to the 514 total without deduplication. The companion explicitly notes its stale 33(4) listing; the broad pass uses the full 53-paper issue.

## Thirteen priority leads, grouped by actual research question

### A. Can Horn acquisition be represented more cheaply?

- [33(4) P4.22 — Translating Between the Representations of an Acyclic Convex Geometry of Bounded Degree](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v33i4p22).
- [29(3) P3.40 — What Convex Geometries Tell About Shattering-Extremal Systems](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v29i3p40).
- [28(4) P4.26 — Resolutions of Convex Geometries](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v28i4p26).
- [32(2) P2.19 — New Structures and their Applications to Variants of Zero Forcing and Propagation Time](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v32i2p19).

The first three should be treated as one structural line: test acyclicity, degree, anti-exchange, forbidden projections and compositional closure hypotheses on actual premise families; the fourth is a separate candidate model of propagation chronology. #2900 supplies a concrete baseline: explicit Horn bodies of 0.738n and construction approximately six times the wake rule, with 17–223 rounds in the reported experiment. Retain only transformations that preserve conjunctive premises and exact release semantics. [26(3) P3.18 — Decomposing 1-Sperner Hypergraphs](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v26i3p18) is a strong complementary test of minimal premise families. [25(3) P3.10 — Maximal Bootstrap Percolation Time on the Hypercube via Generalised Snake-in-the-Box](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v25i3p10) warns that even simple local rules can have long depth; the decoder would need its own correspondence.

### B. Can unknown entry observations be partitioned into cheaper interfaces?

- [33(3) P3.26 — The Insertion Encoding of Cayley Permutations](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v33i3p26).
- [31(3) P3.3 — Permutations Avoiding Bipartite Partially Ordered Patterns Have a Regular Insertion Encoding](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v31i3p3).
- [33(1) P1.40 — A Connection Between Unbordered Partial Words and Sparse Rulers](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v33i1p40).
- [30(3) P3.29 — Irreducible Subcube Partitions](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v30i3p29).
- [29(3) P3.41 — Synchronizing Times for k-sets in Automata](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v29i3p41).
- [27(3) P3.51 — Quantifying Noninvertibility in Discrete Dynamical Systems](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v27i3p51).

Measure the actual bit/rank observations and their equivalence under the observable action, not only the final state. Insertion encodings need a restricted class with bounded interfaces; sparse rulers are not Huffman alignment theorems; subcube lower bounds require subcube fibers; synchronisation can erase state differences without erasing different past emissions. The weighted toehold excess dichotomy is already proved and independently reproduced: [1551 exchange](2026-12-08-exchange/1551-chatgpt.md). Do not reopen it. The useful unresolved question is acquiring independent, fully paid consequences at unknown entrances.

### C. Can the outstanding placement choices be represented and counted without enumerating them?

- [33(1) P1.34 — Color-Constrained Arborescences in Edge-Colored Digraphs](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v33i1p34).

Compare determinant-coefficient methods directly with the last-exit tree construction and the [17:07 blind slices intervention](2026-12-08-exchange/interventions/2026-12-12-1707-inverse-blind.md). Test a fixed number of actual additive edge-colour observations before considering the order-dependent CRC. Complementary strong leads include [28(4) P4.3 — Edge-Disjoint Branchings in Temporal Digraphs](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v28i4p3), [31(3) P3.1 — A Hall-Type Condition for Path Covers in Bipartite Graphs](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v31i3p1) and [25(4) P4.55 — Minimal Obstructions for Partial Representations of Interval Graphs](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v25i4p55). Each needs a faithful problem representation, not merely an analogy to placements.

### D. Can a structured word's action be acquired locally rather than replayed?

- [32(3) P3.8 — Characterizations of Perfectly Clustering Words](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v32i3p8).
- [31(1) P1.9 — On Extended Boundary Sequences of Morphic and Sturmian Words](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v31i1p9).

Test actual constructive acquisition of the palindrome factors/boundary summaries on exact BWT fixtures, then separately test localisation on ordinary blocks. The narrower whole-archive screen supplies the 2008 Simpson–Puglisi simple-BWT reference. The prior dendric census is a scoped STOP, not to be reopened merely because there is a new dendricity theorem. [33(2) P2.2 — Phased Multi de Bruijn Sequences](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v33i2p2) and [26(1) P1.35 — Classifying Rotationally-Closed Languages Having Greedy Universal Cycles](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v26i1p35) are useful exact control generators.

## Practical interpretation

A high score prioritises a test, not adoption. The 44.18 ms supplied evaluator is evidence about evaluation, not a paid origin; all candidates must account for identifying the observations, constructing representations, evaluation, physical materialisation and complete verification. In particular, do not equate reduced work in a symbol-availability experiment with an end-to-end speedup or compare table-lookup counts as elapsed time. A faithful decoder-instance census and a small exact falsifier are preferable to another abstract construction detached from the actual encoded stream. The four lines above are grouped to avoid starting duplicate research investigations.

## Continuation cursor

The broad screen ends at volume 25 issue 3 (2018). The next regular issue is volume 25 issue 2; later pages and Dynamic Surveys still need the broad relevance rubric. The whole-archive companion provides useful older narrow-filter leads but is not a substitute. No automatic work launch or change to the decoder, claims, or queue is made by filing this index.
