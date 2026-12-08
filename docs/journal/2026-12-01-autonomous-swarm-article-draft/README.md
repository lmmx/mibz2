# Autonomous Swarms Without a Coordinator — Multi-File Blog-Series Draft (Internal Index)

> **Published, 1 December 2026.** By the owner's decision of 22:19 UTC (PR #2024, comment 7327641572), this draft is published as the five-part series *Letting go* on the mibz2 blog, starting at [Part I](../../site/blog/2026-12-01-letting-go-1-from-coordinator-to-custodian.md). The files here are the preserved sources and revision record; later corrections are made to the live posts.

> **INTERNAL DRAFT INDEX ONLY — NOT A PUBLISHED INSTALMENT.**
> **Publication hold:** Prepared outside `docs/site/` under the owner's 1 December 2026 drafting authorisation and revised against the owner's editorial notes, publication-architecture clarification, 19:03 UTC five-part scope correction, and Claude's independent editorial review (comment `7326593179`) on PR #2024. Publication, scheduling, cross-posting, release, site navigation, and advancement to any blog card remain explicitly reserved for separate owner approval. Target venue remains undecided (`ocu.spin.systems`, `cog.spin.systems`, or the `mibz2` site).

## Intended Publication Architecture

Per the owner's 1 December 2026 clarifications on PR #2024:

- The eventual publication is a **blog series of numbered instalments, beginning with Part I** — *not* a single monolithic essay with internal sections, and *not* separate published README, prologue, closing, or editorial apparatus pages.
- **Five-part progression (owner correction, 1 December 19:03 UTC):** Part I (*Dropping the Coordinator*) → Part II (*Things Fall Apart*) → Part III (*The Shape of the Work*) → Part IV (*The Stigmergic Turn*) → **Part V** (*provisional title: The Splendour of the Short-Term Idea*, incorporating the rhizome, plateaus, and short-term Idea material from [PR #2001](https://github.com/lmmx/mibz2/pull/2001), not a separate article).
- The **opening movement** (*if you love something, let it go* / *where we're going, we won't need ship yapping*) lives **inside Part I**.
- The **closing movement** (*Trusting the system enough to let go*, changed human attention, and compact empirical limits) lives **at the end of Part V**.
- **Provisional titles and boundaries:** Part V's inclusion is the owner's explicit correction; exact instalment titles (including Part V's provisional title) and boundaries remain open for owner review.
- **Single scope preserved:** One coherent series draft, one claim (`autonomous-swarm-article-draft`), and one PR (#2024). Prior revisions remain preserved verbatim in Git history on this branch: initial single-file draft at `fea59ad537cc5a52228611c493ace482b2c4a244`, first multi-file pass at `cdcd413050b2c573337d036e053818565d6a9525`, and second five-part pass at `733aff4221ee85292af6bb1d8a49e8aeb89c7dc2`, with [`../2026-12-01-autonomous-swarm-article-draft.md`](../2026-12-01-autonomous-swarm-article-draft.md) retained as a pointer to this directory.

## Draft Files & Reading Order

| Order | File | Role | Status |
|---|---|---|---|
| 1 | [`part-1-dropping-the-coordinator.md`](part-1-dropping-the-coordinator.md) | **Part I — Dropping the Coordinator** (compressed opening, owner's Rosenstiehl–Petitot translation pp. 45–53 & 61–62, Paradigm 3 full result, rupture & funnel, custodian initiative vs hierarchy, Grassé/Wilson stigmergy provenance, recruitment modes) | Third revision pass (`rev3`); includes `[Editorial placeholder]` for recalled `participants`/`ants` screenshot |
| 2 | [`part-2-things-fall-apart.md`](part-2-things-fall-apart.md) | **Part II — Things Fall Apart** (custody recovery & cross-harness invariants, global pulse barrier ending in owner's 19:12 UTC manual stop vs counterfactual replay, 40-peer shared-devbox three-capacity split; availability & `v0.5.18` stall) | Third revision pass (`rev3`); removes inline PR/hash/incident IDs from prose, corrects Gen 5 ending and 40-peer scope |
| 3 | [`part-3-the-shape-of-the-work.md`](part-3-the-shape-of-the-work.md) | **Part III (provisional) — The Shape of the Work** (Tube policy & distance field pinching → valuation metric, Macarena ledger, Permutation Atlas & Constructor Golf `v2`–`v6`, ideal-parts interaction analysis, systems-biological bridge to Part IV) | Provisional title; third revision pass (`rev3`) fixing construction-vs-total scope slip and removing premature ants quote |
| 4 | [`part-4-the-stigmergic-turn.md`](part-4-the-stigmergic-turn.md) | **Part IV (provisional) — The Stigmergic Turn** (three orders with documentation foil + prospective CI-scope sensing, Thom's mosquito cloud & catastrophe gloss beside owner's third-order rule, qualitative sensate backpressure sensors) | Provisional title; third revision pass (`rev3`) restoring owner's framing and joining into Part V's Batesonian plateau |
| 5 | [`part-5-short-term-idea.md`](part-5-short-term-idea.md) | **Part V (provisional) — The Splendour of the Short-Term Idea** (Batesonian non-escalating plateau joined to Part IV, writing with short-term memory vs reading with long-term memory, careful map/tracing vs Permutation Atlas analysis, Moore 1964 vs Rosenstiehl 1966 & p. 21 summary, **series closing**) | Third revision pass (`rev3`); replaces box-and-arrow Figure 6 with lyrical visual motif |
| — | [`editorial-apparatus.md`](editorial-apparatus.md) | **Internal Editorial Apparatus** (publication hold, primary-source audit table with exact repo IDs/hashes/PRs, unresolved leads & owner questions, SVG asset inventory) | Internal only — never published as an instalment |

## Draft Visual Assets (`figures/`)

Standalone, accessible SVG figures and editorial visual motifs stored outside `docs/site/` in [`figures/`](figures/) (all animated SVGs carry `@media (prefers-reduced-motion: reduce)`):

- [`figures/motif-rhizome-trajectories.svg`](figures/motif-rhizome-trajectories.svg) — Editorial motif: rhizomatic participant trajectories routing around an obstruction (Part I, Rupture section)
- [`figures/fig1-coordinator-vs-custodian.svg`](figures/fig1-coordinator-vs-custodian.svg) — Figure 1: Retired Coordinator Star vs Custodian + Shared Frontier (Part I)
- [`figures/fig2-participant-stigmergy-loop.svg`](figures/fig2-participant-stigmergy-loop.svg) — Figure 2: Disposable Participant Lifecycle across marker-based & sematectonic stigmergy (Part I)
- [`figures/fig3-pulse-barrier-and-capacities.svg`](figures/fig3-pulse-barrier-and-capacities.svg) — Figure 3: Global Barrier (owner stop at 19:12 UTC) vs Counterfactual Replay and Three Distinct Capacities (Part II)
- [`figures/fig4a-atlas-vs-tree.svg`](figures/fig4a-atlas-vs-tree.svg) — Figure 4a: Arborescent Trial-and-Error & Effective Geometry vs Permutation Atlas (Part III)
- [`figures/fig4b-constructor-golf-ledger.svg`](figures/fig4b-constructor-golf-ledger.svg) — Figure 4b: The Macarena Ledger — Constructor Golf Progression (Part III)
- [`figures/fig5-stigmergic-turn-mosquito-cloud.svg`](figures/fig5-stigmergic-turn-mosquito-cloud.svg) — Figure 5: Three Orders of Intervention, Thom's Mosquito Cloud, and Qualitative Self-Relieving Sensors (Part IV)
- [`figures/motif-plateaus-and-traces.svg`](figures/motif-plateaus-and-traces.svg) — Editorial motif: Non-escalating plateaus, fixed traces, and short-term Ideas acting at a distance (Part V; replaces `fig6-short-term-idea-non-contiguity.svg`, which remains in Git history at `733aff42`)

---

*Next: [Part I — Dropping the Coordinator →](part-1-dropping-the-coordinator.md)*
