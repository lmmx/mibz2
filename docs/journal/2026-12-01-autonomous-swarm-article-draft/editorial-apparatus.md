# Internal Editorial Apparatus (Not a Published Instalment)

> **INTERNAL REVIEW RECORD ONLY.** This file supports owner review of PR #2024 (`autonomous-swarm-article-draft`). Per the owner's 1 December 2026 clarification, the eventual publication is a **blog series of numbered instalments beginning with Part I**—never a published README, standalone prologue, standalone closing, or published editorial apparatus.

---

## 1. Publication Hold, Series Architecture & Venue Status

- **Hold:** All files under `docs/journal/2026-12-01-autonomous-swarm-article-draft/` (and the pointer at `docs/journal/2026-12-01-autonomous-swarm-article-draft.md`) are unpublished journal drafts submitted for owner review only. Zero files under `docs/site/`, blog cards, site navigation, publication workflows, or deployment mechanisms are touched. Ordinary standing blog publishing authority does **not** authorise publishing, scheduling, cross-posting, or advancing any instalment without separate explicit owner approval.
- **Blog-series architecture (owner clarification, 1 December 2026):**
  - Eventual publication is a **blog series of numbered instalments beginning with Part I**.
  - The opening movement (*Where we're going, we won't need ship yapping*) is integrated into [`part-1-dropping-the-coordinator.md`](part-1-dropping-the-coordinator.md).
  - The closing movement (*Trusting the system enough to let go* and candid ledger) is integrated provisionally into [`part-4-the-stigmergic-turn.md`](part-4-the-stigmergic-turn.md).
  - **Provisional outline:** The four-part structure follows the editorial proposal in [`../2026-12-01-autonomous-swarm-narrative-structure.md`](../2026-12-01-autonomous-swarm-narrative-structure.md) and is **not** a fixed owner-approved series length or final boundary between parts. The owner is revisiting the outline.
- **History preservation:** The initial single-file draft (`docs/journal/2026-12-01-autonomous-swarm-article-draft.md`) is preserved verbatim in Git history at commit `fea59ad537cc5a52228611c493ace482b2c4a244` (and `558bff99f89558db57780aefcccebda499f49645`) on the same branch (`journal/autonomous-swarm-article-draft`) and single PR (#2024).
- **Venue (undecided):** Retained open between `ocu.spin.systems` (AI writing), `cog.spin.systems` (technical write-ups), and the `mibz2` site.

---

## 2. Primary Sources & Evidence Audit

| Series topic / claim | Source record & provenance | Evidentiary status |
|---|---|---|
| Opening reflection, coordinator → custodian shift, 26–30 Nov timeline | `docs/journal/2026-12-01-autonomous-swarm-reflection.md` (PR #1989) | Primary owner-endorsed record |
| Themes 1–20, ship yapping, process theatre, Tube model, personas, three orders, practical failures | `docs/journal/2026-12-01-autonomous-swarm-editorial-intent.md`; `docs/journal/2026-12-01-autonomous-swarm-narrative-structure.md` | Primary owner transcripts & notes |
| First-pass editorial revision notes & blog-series publication architecture | PR #2024 owner comments (1 Dec 2026, 19:00:29Z & 19:02:30Z) | Direct owner editorial direction |
| Macarena analogy, permutation atlas narrative, plateaus bridge | `docs/journal/2026-12-01-rhizome-article-notes.md` (PR #2001) | Primary owner transcript (keep second rhizome article distinct) |
| Bluesky exchange on marker-based vs sematectonic stigmergy (Marco Z) | PR #1993 (`docs/journal/2026-12-01-bluesky-swarm-reception.md`) | Documentary transcript (original ChatGPT thread not in repo) |
| Twitter exchange on custodian vs dispatcher & Figure 1 schematic | PR #1994 (`docs/journal/2026-12-01-twitter-swarm-reception.md`) | Documentary transcript (earlier Twitter posts not yet supplied) |
| 5-day channel audit (46.1% coordinator traffic, 2,748 comments), Paradigm 3 (`paradigm3.org/research/swarms`), Toby Ord (`tobyord.com/writing/swarm-scaling`), Pathfinder (`#314`) & MONODROMY (`#346`) | `docs/journal/2026-11-26-rhizomatic-swarms-cross-reading.md`; `docs/site/blog/2026-11-26-dropping-the-coordinator.md` | Verified repository audit & published references |
| MONODROMY / Rauzy–Veech experimental kernel (0.82–0.86× shipped stage on Wikidata, 1 thread, cloud VM) | `docs/site/blog/2026-11-10-rauzy-veech-reconstruction.md` (PR #351) | Verified published experimental record (not production) |
| Owner's English translation of Rosenstiehl & Petitot (1974, pp. 45–62, DOI `10.3406/comm.1974.1337`), incl. p. 45, p. 49–51, p. 50 Thom mosquito quote (`#p50`, `#fn-10`) & p. 62 metaphor caution (`#p62`); Deleuze & Guattari (*A Thousand Plateaus*, Massumi trans., pp. 16–18) | `qu-reeds/asoc-autom`: `texts/automate-asocial/translation.md`, `original.md`, `sources/deleuze-guattari-1980.md`, `sources/thom-stabilite-structurelle.md`; public reading site `https://reed.spin.systems/automate-asocial`; observatory `https://qu-reeds.github.io/asoc-autom/` | Verified against `asoc-autom` files and README; printed French editions not directly collated |
| Custodian/held-work mutual exclusivity & handoff | `frontier/SWARM.md` ("Custody"); PR #1455 (merged), PR #1459 (merged) | Verified merged protocol & historical handoff |
| Atomic Git CAS lease + shared admission epoch | `frontier/tools/frontier.py` (`write_lease`) | Verified in live implementation |
| Part II, Ep. 1: Custody discrepancies (7/10 → 10/10 archived via `depart` and `preserve/`) | `frontier/claims/custody-recovery.toml`; `frontier/deltas/2026-11-28-custody-recovery.md` (PR #1438, merged) | Verified recorded outcome |
| Part II, Ep. 2a: Antigravity devbox `inherit`-only workspace → own-clone recipe | `frontier/incidents/2026-11-29T111000Z-7a4e1c.md`; `frontier/SWARM.md` ("Shared-filesystem runtimes: own clones") | Verified incident & integrated protocol |
| Part II, Ep. 2b: Codex API allowlist block (open) vs missing archive across 6 slots → verified terminal retirement | `frontier/claims/codex-env-github-api.toml` (blocked); `frontier/incidents/2026-11-30T114003Z-ed44c9.md`; `frontier/SWARM.md` ("Finite swarms without a native archive") | Distinct verified incidents; API allowlist still blocked |
| Part II, Ep. 3: Cross-swarm pulse barrier (32/32 archived blocked by 40/35 reswarm) & 40/harness vs 80-hold split | `docs/journal/2026-11-30-pulse-cross-swarm-barrier.md`; `frontier/deltas/2026-11-30-pulse-local-custody-barrier.md`; PR #1808 (merged 30 Nov); `frontier/swarm.toml`, `frontier/limits.toml` | Verified diagnosis & merged concurrent-pulse repair |
| Part II, Ep. 4: Reconnect-induced pulse expiry closure (2 unresolved starts retained) | `frontier/deltas/2026-12-01-pulse-reconnect-drain-recovery-applied.md` (PR #1987, merged) | Verified recorded outcome |
| Part II, Ep. 5: Antigravity 40-peer shared-devbox run, CPU oversubscription (~4× vCPU reported), hard stop, PR #2006 merged, 40 unresolved | `swarm/run/20261201T183807Z-54164e/run.json`; commit `060682a2cb3bb8234da7e5f80943fe27305bd989`; PR #2006 (merged); owner comment on PR #2024 | Verified run ledger & stop commit; resource observations explicitly attributed as custodian's reported figures, not archived telemetry or proof of exclusive CPU causation; smaller separate devboxes noted as prospective |
| Availability, not reawakening | `research/event-stigmergy-shadow/README.md` (PR #978) | Research note & offline shadow prototype (not live event broker) |
| Release `v0.5.23` measured Wikidata scaling (11–13% at 8–10T, 8–10% at 12–16T) | `frontier/deltas/2026-12-01-release-0-5-23-complete.md` | Verified i9 post-release scaling record |
| Permutation atlas programme, prebuilt witnesses (`F1a` 40.10 ms, `F1b` 27.95 ms, `F4a` 25.88 ms vs 80.21 ms control; 8.8–11.3 s offline; `#1038` 95.94 ms / 30.6 ms floor) | `docs/journal/2026-11-30-permutation-research-programme.md`; `frontier/atlas/README.md`; `frontier/atlas/catalog.json` | Verified pinned catalogue & historical witnesses |
| Constructor golf online progression (`v2` 522.77 ms → `v6` 313.41 ms vs 255.62 ms control; `v6` Rule 1 refutation; `v7` coarse-directory rejection) | `frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md`, `...-v3-...`, `...-v4-...`, `...-v5-...`, `...-v6-sampled-cut-direct-elim.md`, `2026-12-01-band-bipartite-v7-coarse-directory.md`; `frontier/atlas/valuations/2026-12-01-multi-interval-and-v6.md` | Verified exact unpriced receipts & independent valuation audit |
| Ideal-parts interaction matrix (8W: `S` −3%, `C` −6%, `S+C` −36%, 195 → 125 ms) | `docs/journal/2026-11-26-rhizomatic-swarms-cross-reading.md` §1.3; `docs/site/blog/2026-11-26-complementary-bottlenecks.md`; `docs/site/blog/2026-11-26-true-floor-and-pooled-scan.md` | Verified i9 factorial matrix |
| Existing CI-scope policy vs prospective CI-scope sensing (Part IV) | `.github/ci_scope.py`; `CLAUDE.md` ("Run only relevant heavy checks", "When not to wait for CI"); owner comment on PR #2024 | Existing prose rule & workflow classifier verified; third-order CI-scope sensor explicitly labelled **prospective / not yet implemented**; no new engineering claim created |
| Sensate backpressure & three live sensors (workstation #1093, release #1241/#1341 + `v0.5.18` stall, editorial `EDITORIAL.md` / `editorial_pressure.py`) | `frontier/sensate-backpressure.md`; `frontier/claims/workstation-pressure.toml`; `frontier/claims/ship-completion-pressure.toml`; `frontier/EDITORIAL.md`; `frontier/tools/editorial_pressure.py` | Verified merged mechanisms & conceptual bounds |

---

## 3. Unresolved Source Leads & Editorial Questions for Owner Review

The following items remain explicitly marked, softened to recollection, or held as open decisions for owner review:

1. **`participants` / `ants` screenshot placeholder (Part I):** Inserted verbatim as an editorial placeholder at the `participants`/`ants` passage in [`part-1-dropping-the-coordinator.md`](part-1-dropping-the-coordinator.md). Do not invent the Russian-looking word, screenshot, or tokenisation explanation; drop the image and caption in if located, or remove the placeholder before publication.
2. **Series length, instalment boundaries & titles:** The owner is revisiting the original outline. Confirm:
   - Total number of instalments and where each part begins/ends (including whether **The Stigmergic Turn** belongs immediately after **Things Fall Apart**—connecting directly from the `v0.5.18` stall—with **The Shape of the Work** placed later, or vice versa, or split across more instalments).
   - Series umbrella title and Part I–IV instalment titles (keeping titles intelligible cold to an outside reader).
   - Target venue (`ocu.spin.systems`, `cog.spin.systems`, `mibz2`, or cross-post).
3. **French editions & printed pagination:** Deleuze & Guattari (*Mille plateaux*, 1980; Massumi trans., 1987, pp. 16–18) and René Thom (*Stabilité structurelle et morphogenèse*, p. 319, quoted via Rosenstiehl & Petitot 1974, p. 50) were verified via `qu-reeds/asoc-autom`'s English translation and source records, not directly collated against printed French editions.
4. **London Underground graph attention neural network (Part III):** Architecture, dual-head structure, loss, ETA metrics, and illustrative travel times (West Ham–Limehouse on c2c; Stratford International–King's Cross St Pancras ~7 min vs ~30+ min by Tube) remain labelled recollections. Link the original repository or check timetables if you want them cited as measured data.
5. **Omitted unverified external anecdotes:** (a) Provisionally dated May 2026 Hugging Face message-board incident ("phase one [big]") and "swarm hunters / colonised wikis"; (b) personal speculation regarding Steve Yegge / Gas Town and "AI psychosis" (the critique of unintelligible private taxonomies is retained without naming or diagnosing anyone). Confirm whether both stay omitted.
6. **Christmas 2025 harness inflection:** Retained explicitly as personal recollection rather than established industry chronology.
7. **Release `v0.5.23` superlative:** Reports verified Wikidata scaling gains (11–13% at 8–10T, 8–10% at 12–16T) without claiming an unverified all-time record across all historical releases.
8. **Missing external conversation excerpts:** Earlier Twitter posts preceding T1 (`PR #1994`) and the original ChatGPT thread behind the Bluesky excerpt (`PR #1993`) remain outside the repository.

---

## 4. Draft SVG Asset Inventory (`figures/`)

All Mermaid mock-ups were replaced with standalone, accessible SVG files stored outside `docs/site/` under [`figures/`](figures/). Each SVG includes `<title>`, `<desc>`, readable sizing (`viewBox`), static balanced resting positions (for static/Markdown/reduced-motion renderers), and purposeful SMIL motion where it clarifies mechanism:

| File | Placed in | Visual role & SMIL motion | Static / reduced-motion & caption boundary |
|---|---|---|---|
| `figures/motif-rhizome-trajectories.svg` | Part I | Editorial visual motif: rhizomatic branching paths & peer particles drifting around a fractured obstruction (asignifying rupture) | Balanced static nodes/trajectories at `t = 0`; `@media (prefers-reduced-motion: reduce)` rule included; decorative/conceptual motif |
| `figures/fig1-coordinator-vs-custodian.svg` | Part I | Architectural side-by-side: Retired Coordinator Star vs Custodian + Shared Frontier (with explicit `NO TASK ASSIGN` callout); subtle bidirectional flow dots | Static arrows and resting dots legible without animation; four participants explicitly noted as illustrative, not a launch ceiling |
| `figures/fig2-participant-stigmergy-loop.svg` | Part I | Two-band environmental diagram (Marker-based vs Sematectonic stigmergy) around the 7-step participant loop + CAS-lost retry arc; travelling spine token | Static numbered sequence and band arrows carry full meaning; CAS prevents protocol conflicts, not uncooperative pushes |
| `figures/fig3-pulse-barrier-and-capacities.svg` | Part II | Top/middle: 30 Nov global boolean barrier vs scoped local-custody + shared-constraints repair; bottom strip: 1 Dec 40-peer three-capacity split (launch / compute / absorption); status indicator pulse | Static badges (`BLOCKED` / `CLEAR`) and bottom capacity cards stand alone; shared limits still bind when contested |
| `figures/fig4a-atlas-vs-tree.svg` | Part III | Left: arborescent backtracking tree + pinched travel-time geometry vignette; right: four decoupled Permutation Atlas obligations; subtle rail & cost-ledger pulses | Static geometry curves and obligation boxes complete without motion; analogy explicitly distinguished from learned policy |
| `figures/fig4b-constructor-golf-ledger.svg` | Part III | Data-accurate horizontal stacked bar chart of the Macarena Ledger (`v2`–`v6` online C+E vs `ctrl_fwd` 255.6 ms, with separate broken-scale band for offline `F1a` 8,772 ms build); paired with plain Markdown table | Fully static data chart (no animation needed); separates offline witness from single-round online records and annotates `v6` Rule 1 refutation |
| `figures/fig5-stigmergic-turn-mosquito-cloud.svg` | Part IV | Top: Three Orders staircase (tagging CI-scope sensing prospective); bottom left: Thom's mosquito cloud interior drift + half-space boundary discontinuity; bottom right: changing pressure gauges for the three live sensors | Resting particles, shaded half-space, sharp red turn arrow, and pressure bars read cleanly statically; analogy explicitly bounded by p. 62 caution |
