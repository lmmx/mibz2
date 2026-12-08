# Handoff: Kanigowski et al., Rauzy–Veech induction and the mibz2 research frontier

*Verbatim ChatGPT response from the literature-research chat, archived at the owner's request as a handoff document. The original response answered the question of which documents had been committed from the chat and how they relate to the preceding mibz2 journal. Prose, equations, numerical values and links are retained; visualisations are represented by static descriptions and tables with their original captions. Inline and display mathematics delimiters are adapted for GitHub Markdown. The document records the original response, not a new verification of its claims.*

---

There are **two research documents from this conversation** stored in mibz2, both committed directly to `master` and indexed in the [8 December exchange journal](https://github.com/lmmx/mibz2/tree/master/docs/journal/2026-12-08-exchange).

Having read the preceding journal entries, I think their relevance is considerably deeper than a general introduction to Rauzy–Veech induction. They provide a mathematical perspective on the problems your existing research programme is encountering, particularly around induction schedules, orbit acquisition, computational depth and exceptional configurations.

## 1. Documents archived from our conversation

**[Kanigowski et al. — Multiple mixing and Rauzy–Veech induction](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/kanigowski-et-al-rauzy-veech-chatgpt.md)**

The extensive, 11-section explanation of the paper, including its geometric foundations, Rauzy–Veech matrices, Rohlin towers, balance, Diophantine conditions, singularities, parabolic divergence and switchable Ratner property.

Also contains the proposed software architecture, computational diagnostics, mathematical invariants and descriptions of the original interactive diagrams.

*Commit 5e8ca2d · Background and technical reference*

**[Rauzy–Veech induction and multiple mixing — précis and report](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/rauzy-veech-precis-and-report.md)**

Your original prompt and précis, followed by the complete four-section report expanding your observations in their original order.

Concentrates on multiscale induction, balance within stages versus growth between stages, weighted visitation matrices and bidirectional control.

*Commit 2cfab68 · Focused conceptual synthesis*

**[Journal index — README.md](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/README.md)**

The existing index was updated to include both documents under *Related literature research*.

*Commits c380aae and 5c19d20*

The two substantive documents preserve our discussion verbatim, apart from adaptations to mathematical formatting, citations and diagrams. The Word report is linked rather than stored as a separate binary file. The earlier standalone alt-text responses were not committed.

## 2. Where this fits into the existing mibz2 research

The relevant context is the [8 December routing and spelling research journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-routing-and-spelling/README.md), particularly the exchanges between 15:51 and 17:24.

The journal records a progression from treating inverse BWT as a traversal problem towards treating it as a problem of **renormalisation, geometry and compressed orbit acquisition**.

Your précis from Kanigowski et al. fits into this progression remarkably well.

| Concept from the paper | Corresponding mibz2 research |
|---|---|
| First-return maps | LF induction and the Open/Cells kernel |
| Multiscale renormalisation | Acquiring samples before inversion |
| Visitation matrices | Accumulating encoded and decoded offsets |
| Roof functions | Weighted decoding and changes of tower heights |
| Balanced induction stages | Scheduling, lane utilisation and computational depth |
| Exceptional induction stretches | Nested rotors and pathological scheduling families |
| Singularity geometry | BWT suspension strata and endpoint connections |
| Switching temporal direction | Two-handed induction and LF/Ψ navigation, as potential analogues |
| Accelerated induction | Block and pair recompression |

Some of these correspondences are exact mathematical relationships; others are promising analogies requiring further investigation.

## 3. Induction as an alternative to traversal

Your first observation was:

> Rauzy–Veech induction as a multiscale analysis of a continuous dynamical system rather than simply as a way of studying IETs

This corresponds directly to the [15:51 exchange](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/1551-claude.md), where the proposal was made to acquire samples through renormalisation.

An important discovery in the [16:12 exchange](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/1612-claude.md) was that mibz2's existing Open/Cells kernel was already implementing this principle.

The conceptual relationship is:

| Conventional inversion | Induced inversion |
|---|---|
| Row 1 → Row 2 → Row 3 → Row 4 → Row 5 → Row 6 | First excursion: [1, 2, 3] |
| | ↓ |
| | Second excursion: [4, 5, 6] |
| | ↓ |
| | **Composite excursion** — Length 6 |
| Follow individual LF steps. | Compose increasingly long orbit segments. |

In Kanigowski et al., the purpose of induction is to study a long continuous flow through progressively smaller cross-sections.

In mibz2, the purpose is to recover information about a long LF orbit through progressively smaller discrete exchanges.

The common operation is exact first return.

The importance of the literature here is not that it gives you the idea of using induction — you are already doing that — but that it provides a developed mathematical framework for understanding what information induction preserves, how different scales relate, and how to control the resulting dynamics.

## 4. The roof function and weighted decoding

This is perhaps the most direct mathematical correspondence between the two research programmes.

The paper distinguishes the position of a trajectory from the elapsed physical time along that trajectory.

Mibz2 distinguishes the position along the encoded LF orbit from the accumulated decoded output offset.

| | Kanigowski et al. | mibz2 |
|---|---|---|
| Base transformation | IET | LF interval exchange |
| Unweighted iteration | Number of returns | Encoded positions |
| Weight | Return-time function $f$ | RLE1 emission weight $e$ |
| Accumulated weight | Elapsed flow time | Decoded output offset |
| Induced weight | Return-time Birkhoff sum | Induced decoded length |

For an interval-constant weight vector $w$, and cumulative visitation matrix $P$, induction acts on the weights by

$$
w_{\mathrm{induced}}=P^\mathsf{T}w.
$$

This is precisely the relationship reached in the [16:52 exchange](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/1652-chatgpt.md):

$$
\underbrace{P^\mathsf{T}\mathbf1}_{\text{encoded tower heights}}
\qquad
\underbrace{P^\mathsf{T}e}_{\text{decoded tower heights}}.
$$

> *Figure description:* Two towers represent the same four-step itinerary. The encoded tower has four unit-height levels, while the decoded tower has levels of heights 1, 1, 4 and 1. An arrow labelled Weight connects the towers. Encoded height: 4; decoded height: 7.

Illustrative example: the same itinerary of four encoded positions produces seven units of decoded output. The underlying exchange has not changed.

This provides a geometric interpretation of what the journal ultimately calls a **change of tower heights**.

The important experimental finding recorded in the journal is that, on all 233 full Wikidata blocks studied, the acquired RLE1 weights required no additional weighted band boundaries.

The resulting scalar grammar approach also acquired all 2,097 tested output cuts exactly.

| | Reported cut-acquisition speedup |
|---|---:|
| Prebuilt grammar | **12.0×** |
| Starting from run records | **5.03×** |

These are existing journal results, not predictions derived from the paper.

The paper helps explain why the method is mathematically natural: the additive observable is carried through induction alongside the geometry of the exchange.

There is one qualification. Visitation matrices preserve visit counts, not the full ordering of visits. When the RLE1 entering state is unknown and decoding is state-dependent, the ordered grammar or finite-state cocycle remains necessary. The journal's holonomy investigation is concerned with exactly this distinction.

## 5. Balance, pathological schedules and computational depth

Your second observation is particularly timely given the latest journal entries.

> Rather than requiring induction be uniformly well-behaved, establish that badly behaved stretches are sufficiently sparse to preserve the desired global dynamical properties.

The mibz2 research has encountered the computational analogue of this problem.

The original largest-first scheduling conjecture hoped for depth

$$
O(\rho\log n),
$$

where $\rho$ is the routing alphabet size.

However, the [17:24 ChatGPT exchange](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/1724-chatgpt.md) constructs a binary family

$$
L_k=10(1^{2k}00)(1^{2k-2}00)
\cdots(1^200)
$$

with

$$
n=(k+1)(k+2),\qquad \rho=2,
$$

that forces largest-first scheduling to take

$$
\Omega(\sqrt n)
$$

rounds.

This is important because a small routing alphabet does not guarantee shallow induction. The configuration can repeatedly regenerate its own scheduling obstruction.

The subsequent [17:24 Claude exchange](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/1724-claude.md) shows that different induction granularities behave very differently on the same family.

### Induction depth on the journal's binary counterexample

Recorded results for L₂₅, with 702 rows and 52 runs

| | Rounds |
|---|---:|
| Disjoint corner rounds | 52 rounds |
| Full recompression | 18 rounds |
| Band-neutral recompression | 13 rounds |

Source: 17:24 journal experiments. These are finite measurements, not asymptotic bounds.

Kanigowski et al. provide a different way of thinking about such problems.

Instead of asking whether every stage behaves well, ask:

**Can we control the cumulative cost of the stages that behave badly?**

This changes the nature of the prospective theorem.

A pointwise bound on each induction round might be unnecessarily strong. An amortised bound over a sequence of rounds could establish the computational result even when particular rounds are highly inefficient.

## 6. The Ratner Diophantine condition and band-neutral recompression

This is where I think the literature is most valuable to the current frontier of mibz2.

The latest journal defines band-neutral recompression by restricting pair removals to atoms with at least one corner endpoint.

If an atom $a$ has $c(a)$ corner endpoints, the band calculus assigns it the contribution

$$
\delta(a)=1-c(a).
$$

| Corner endpoints | Contribution | Effect |
|---:|---:|---|
| 0 | +1 | May introduce an additional band |
| 1 | 0 | Band-neutral |
| 2 | −1 | Removes a band |

The journal establishes the bound

$$
d'\leq d+\sum_{a\subseteq U}\delta(a)
$$

under the stated non-chaining removal condition.

This makes band-neutral recompression particularly attractive because it protects the compressed representation during pair rounds.

However, an unresolved question is how much of the live exchange is actually available for neutral removal.

The journal calls this fraction

$$
\mu_t
=
\frac{\text{corner-adjacent mass}}
{\text{total live mass}}.
$$

The recorded experiments show that this can become very small.

### Minimum corner-adjacent mass fraction

Selected experiments from the 17:24 journal

| Input | Minimum corner-adjacent mass fraction |
|---|---:|
| Fibonacci | 100.0% |
| Random 4-ary | 83.5% |
| Binary counterexample L₂₅ | 56.5% |
| Thue–Morse | 25.3% |
| Periodic + noise | 1.1% |

A uniform positive lower bound on this fraction would give a straightforward shrinkage argument. The experiments suggest that relying on such a bound may be difficult.

The alternative inspired by the paper is to investigate **cumulative shrinkage despite exceptional rounds**.

Suppose $N_t$ denotes the live row count, and a pair round removes at least a quarter of the available corner-adjacent mass, as can be obtained through a suitable bipartition. Then

$$
N_{t+1}
\leq N_t(1-\mu_t/4).
$$

Across multiple such rounds,

$$
N_R
\leq
N_0\prod_{t=0}^{R-1}(1-\mu_t/4)
\leq
N_0\exp\left(-\frac14\sum_{t=0}^{R-1}\mu_t\right).
$$

This yields an interesting reformulation of the problem:

It is not necessary for every $\mu_t$ to be large. What matters is whether the accumulated progress is sufficient.

For instance, a lower bound of the form

$$
\sum_{t=0}^{R-1}\mu_t\geq cR-C
$$

with uniform constants would give logarithmically many pair rounds, assuming the process continues with the stated removal guarantee. Block compression could provide additional progress.

**This is not a theorem supplied by Kanigowski et al.** It is a prospective finite amortisation argument inspired by their treatment of exceptional induction stages, and it connects directly to the open question about an amortised lower bound on $\mu_t$ posed at 17:24.

## 7. Depth is not the same thing as work

Another valuable distinction made by the paper is that balance within a stage and growth between stages are separate matters.

There is a corresponding distinction in mibz2 between:

- Shrinking the number of live rows.
- Controlling the number of live bands.
- Controlling the cumulative number of bands processed across all rounds.

The latest journal identifies the relevant acquisition work bound as

$$
O\left(\sum_t d_t+m\log n\right),
$$

where $d_t$ is the number of live bands at round $t$, and $m$ is the number of marked rows.

Even if the number of rounds is logarithmic, the live band count could grow so much that the method ceases to operate effectively in compressed space.

### Two independent measures of progress

> *Figure description:* A grouped bar chart shows a hypothetical sequence of six induction rounds. Live rows decrease monotonically while live bands initially increase, peak at round 3, then decrease. The illustrative bar heights are reproduced below.

| Round | Live rows | Live bands |
|---:|---:|---:|
| 0 | 100 | 20 |
| 1 | 76 | 24 |
| 2 | 54 | 37 |
| 3 | 35 | 55 |
| 4 | 21 | 39 |
| 5 | 10 | 10 |

Hypothetical induction sequence: geometric shrinkage of the domain can coexist with intermediate growth of its representation.

The paper encourages studying the behaviour between selected scales, not merely measuring the state at those scales.

For mibz2, the strongest useful result would control cumulative band work directly, rather than simply proving that the domain eventually shrinks.

This is why the existing tasks T14–T17 in the journal are well aligned with the literature: they measure depth, band growth, cumulative band count and corner-adjacent mass simultaneously.

## 8. Singularities, connections and the geometry of BWTs

The paper's treatment of surface singularities is also relevant to the [16:21](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/1621-claude.md) and 16:52 discussions about BWT suspension strata.

The journal derives a bound on the number of endpoint cycles,

$$
\kappa\leq q-1,
$$

and the genus formula

$$
g=\frac{r+1-\kappa}{2},
$$

where $r$ is the BWT run count and $q$ is the alphabet size.

The reported Wikidata measurements are striking.

| | |
|---|---:|
| Median suspension genus | **28,013** |
| Median endpoint cycle count | **5** |

These are suspension surfaces of extremely high genus with comparatively few marked singularities.

Meanwhile, the [17:01 exchange](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/1701-claude.md) develops the connection spectrum and fragmentation theorem, relating endpoint connections to the number of atoms, grammar junctions and paid induction moves.

In particular,

$$
r_k=1+\sum_s\min(k,\ell_s)
$$

relates the connection lengths $\ell_s$ to the factor complexity of the band itinerary.

This is an existing bridge between geometry and combinatorics: the singularity-related structure of the exchange provides information about the size and fragmentation of its compressed description.

The paper adds a further perspective. It shows how the geometry of endpoints and close encounters with them can govern long-term orbit estimates.

The corresponding research question for mibz2 is whether the connection spectrum can also predict **where computationally expensive induction stretches occur**, rather than merely bounding the size of the representation.

## 9. The switchable Ratner property and two-handed induction

Your final observation was:

> When proximity to singularities obstructs control in the forward direction, switch to the backward direction (switchable Ratner)

Mibz2 already has several related structures:

- LF and its inverse, Ψ.
- Top and bottom interval tilings.
- Row-column duality.
- Left-handed and right-handed Rauzy moves.
- Forward and backward orbit acquisition.

The journal has already investigated two-handed induction, reporting that allowing flush-left moves reduced the exact aggregate paid-move optimum from 836 to 802 across a census of 911 columns.

The broader principle suggested by the paper is that an obstruction in one orientation need not constitute an obstruction intrinsic to the entire system.

> *Figure description:* A central box labelled State has two outgoing arrows. The left arrow is labelled Alternative and Admissible progress; the right arrow ends at a barrier and is labelled Obstruction and Poor progress.

Possible computational analogue: choose an alternative orientation when the default orientation produces an expensive or obstructed induction stretch.

I would be interested in investigating whether the combination of inverse exchanges and two-handed moves admits stronger amortised guarantees than any fixed-orientation strategy.

However, reversing time and changing the inducing endpoint are mathematically different operations. The switchable Ratner theorem does not itself establish a result about two-handed Rauzy scheduling. The correspondence here is a research hypothesis.

## 10. What the literature suggests investigating next

Having read the journal, I would prioritise the following questions rather than the general-purpose software extensions proposed in our first document.

| Research direction | Question |
|---|---|
| Amortised balance | Can we bound the cumulative prevalence of low-progress induction rounds? |
| Exceptional stretches | Can the connection spectrum predict persistent scheduling obstructions? |
| Band growth | Can temporary increases in band count be charged to subsequent reductions? |
| Acceleration | Can groups of rounds be treated as a single controlled renormalisation stage? |
| Switchable scheduling | Does changing orientation eliminate classes of persistent obstructions? |
| Weighted induction | Which additive observables descend to the existing bands without refinement? |
| Finite Diophantine analogue | Can a deterministic or corpus-dependent condition replace the paper's almost-everywhere hypothesis? |

These would extend the research already underway rather than create a separate project.

## 11. The important mathematical qualification

Kanigowski et al. study continuous IETs with real-valued lengths, infinite induction paths and almost-everywhere statements with respect to a parameter-space measure.

Mibz2 studies finite integer-length exchanges with terminating induction paths and a specific combinatorial input structure arising from the BWT.

A finite LF cycle is periodic, so it does not exhibit mixing in the asymptotic measure-theoretic sense of the paper.

Similarly, the paper's Ratner Diophantine condition cannot simply be imported as a complexity theorem for BWT inversion.

What can be transferred is the first-return formalism, the additive cocycle arithmetic, parts of the suspension geometry, and the strategy of seeking control across selected scales rather than requiring uniform behaviour at every elementary step.

## 12. The overarching significance

I would characterise our two archived documents as contributing a potential **renormalisation-based complexity perspective** to the existing mibz2 research.

The existing journal has already established much of the necessary machinery:

- Exact induction of finite interval exchanges.
- Compressed orbit grammars.
- Weighted Birkhoff sums.
- Suspension strata.
- Connection spectra.
- Fragmentation identities.
- Band calculus.
- Recompression as first return.

The literature provides a possible way to organise the next stage of that research.

In particular, I would extend your original précis with the following mibz2-specific observation:

> The computational analogue of controlling exceptional induction stages is to bound cumulative renormalisation work rather than demand uniform efficiency at each step.
>
> Distinguish balance within a stage from growth between stages, and domain shrinkage from growth of the compressed representation.
>
> For band-neutral recompression, seek amortised control over corner-adjacent mass and cumulative band count. Pathological rounds may be admissible provided their cumulative cost can be controlled.
>
> The objective is to derive long-orbit information from compressed geometric data, with complexity governed by the structure of the exchange rather than the length of the orbit.

That, to me, is the most promising connection between this particular paper and the problems mibz2 is currently trying to solve.
