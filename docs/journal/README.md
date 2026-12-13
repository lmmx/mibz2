# The development journal

Dated entries (`YYYY-MM-DD-topic.md`), one per experiment or line of inquiry, kept on
master. They are the intellectual history: what was tried, why, what came of it, and what
remains open. Results that are measurements live in the bench comments and the results
store; actionable hypotheses, with their gates, live in GitHub issues.

## What gets recorded

A finding goes into an entry, and into its issue where it has one, when it materially
changes our understanding of a performance mechanism, an experiment or a decision. Not
every suggestion, but every change of mind. Each records:

- **what we believed**, and **the evidence that changed it**;
- **provenance:** a primary source (cited exactly), our measurement (CI or local, said
  which), or our hypothesis (untested, said so);
- **the mechanism** it proposes, **its cheap falsification test**, and **its outcome**
  when there is one.

Rejected ideas stay visible: an entry for the negative, a line in its issue. An idea is
reopened only on a condition named when it was closed. Update an existing issue before
opening a new one.

Every figure says what it measures. In particular, it says whether it is in decode
order, or a repeat over retained working memory (`2026-10-27-walk-sweep.md`).

## The bibliography

Every work an entry cites by arXiv number, DOI, Electronic Journal of Combinatorics article
or publisher link is collected on the site's
[bibliography](https://lmmx.github.io/mibz2/background/bibliography/), rebuilt from this
directory on every site build by `docs/scripts/bibliography.py`. Nothing needs doing when an
entry cites something: it appears at the next build. Citations by author and year alone
("Huffman (1952)") are matched to a listed work by first author and year, and otherwise listed
for curation. [bibliography.toml](bibliography.toml) holds what an identifier cannot say
(title, authors, year, venue, with where each was read) and resolves author-year citations;
add a record there to name a work properly. Its `[[about]]` records give the names the
journal uses for a work in prose ("AMAC") and say what the work led to (adopted, implemented,
measured, shipped, or an obstruction established), each with evidence in the repository: when
an investigation closes on a work, add the relation there.

## Continuing research programmes

- [Permutation atlas and persistent mathematical software research (30 November 2026)](2026-11-30-permutation-research-programme.md): product discovery, constructor records, independent library and current decoder valuation; the research cycle, ownership, evidence and stopping rules. See also [recent arXiv leads](2026-11-30-permutation-arxiv-leads/README.md).
  - [Inducing directly onto a sparse trigram interval (1 December 2026)](2026-12-01-trigram-interval-induction.md): run-level trigram selection, direct labelled endpoint induction, exactness, cost bounds, and staged construction alternatives.
- [Relational permutation atlas (30 November 2026)](2026-11-30-relational-permutation-atlas/README.md): exact transformations between representations, conditional construction costs, composed routes and shared intermediates. Separate [frontier claim](../../frontier/claims/permutation-atlas-relations.toml).

## Process reviews

- [Why the gap work stalled, and what changes (8 December 2026)](2026-12-08-why-the-gap-work-stalled.md): intervention before diagnosis, the swarm's drift to decidable closures, two steering voices on one lead, mining aimed at the wrong stage; the diagnose-first gate and the gap as the score.
- [Reading the admission-window receipt, and a drafted steering change for lead 0 (8 December 2026)](2026-12-08-admission-window-reading-and-steering.md): UNSEPARATED kept; post-run findings on concurrency and waiting; the decode target of about 605 core-ms with nine workers busy; two discriminating tests and the Open walk's footprint as a candidate; one integrated brief, independent readings.
- [Fully paid first, and contention is not pool-specific (8 December 2026)](2026-12-08-fully-paid-first-and-contention-is-general.md): run #2840 before the contention tests; per-block inflation follows active decoders, not the pool; the interval-cut consumer's g may become wall time where workers are the bottleneck, which prices local evaluation at about 151 µs a block.
- [Observation, evaluation and the representation families (8 December 2026)](2026-12-08-observation-evaluation-and-representation-families.md): constructive synthesis from an encounter with arithmetic geometry; output-relevant freedom on observation fibres, economical realisation, prior algorithms as non-exhaustive representatives, and a matched experiment on representation-dependent concurrency. Intellectual direction for the existing research programmes.
- [Harnessing the convergence (8 December 2026)](2026-12-08-harnessing-the-convergence.md): drafted lead text for integration: a representation-under-contention test with four frozen outcome classes (decoder-composition, after test A), and oracles as specifications with an observation-evaluation factorisation on the residual (grothendieckian-synthesis); priced representatives are benchmarks, not boundaries.
- [The disorder is paid somewhere (8 December 2026)](2026-12-08-the-disorder-is-paid-somewhere.md): the permutation's disorder is paid as dependent gathers, scattered stores or passes; the exchange rate moves with cache per decoder, so acquisition orders that lose in isolation may win under load; a cheap i9 kernel test at 1 to 9 concurrent instances decides it; fibre-placed emission; the acquisition algebra as (work, dependent depth, footprint).
- [Fibrewise evaluation, forwards: one payload per piece (8 December 2026)](2026-12-08-forward-fibre-evaluation/README.md): monoid prefixes carried forward through the clock-fibre wavefront are constant on each sub-piece, so every excursion's summary (length, RLE1 state, CRC) costs one composition per sub-piece with no fragmentation; reference check 59,842 cases, 0 mismatches; summaries buy independence, not bytes.
- [Routing and spelling (8 December 2026)](2026-12-08-routing-and-spelling/README.md): the minimal routing alphabet 1 + des(P⁻¹) separates progression from emission; a junction bound shows routing runs and word runs almost coincide on text (synthetic census: alphabet halved, pieces unchanged); nesting widens pieces (3.30 to 7.46 rows each); the disorder is paid per irreducible piece, not per byte.
- [From walking the BWT to building an output recipe (8 December 2026)](2026-12-08-from-walking-the-bwt-to-building-an-output-recipe.md): ChatGPT Dot's reading of why guarded induction, exact decoded positions and copy-based emission now reinforce one another, and what the fully paid test must establish.
- [2026-12-08-exchange](2026-12-08-exchange/README.md) — the day's steering-chat exchange verbatim (ChatGPT, Claude, relayed messages), with figures and links to the reference checkers.
  - [BWT inversion research: round map](2026-12-08-exchange/round-map.md): ChatGPT Dot’s numbered reading of the exchange and its shifts in direction.
- [The level-one wavefront builder: a consolidated candidate (8 December 2026)](2026-12-08-level-one-builder-candidate.md): clock-fibre wavefront, first-target coordinates, birth-depth ownership with packed payloads, bitmap-rank ordering and sequential dictionary reconstruction, with per-sub-piece budgets (6.7 to 8.8 ns) and a suggested admission of `interval-cut-wavefront-builder`.

## Release regulation

- [Release significance and hill climbing (30 November 2026)](2026-11-30-release-significance.md): verbatim outside review of release cadence and the structural work task for evidence-based release initiation.
