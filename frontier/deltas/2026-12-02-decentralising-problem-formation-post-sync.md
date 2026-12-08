claim: decentralising-problem-formation
by: antigravity
outcome: done
evidence: docs/site/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems.md, frontier/deltas/2026-12-02-decentralised-problem-formation.md, frontier/tools/research_conditions.py

**What was asked:** Reconcile the newly published methodology exposition (#2266) with the concurrently developing operational implementation PR #2265 (`35331c23`, `decentralised-problem-formation`), which merged onto master while #2266 was running CI.
**What I found:** #2265 implemented and verified (6 hermetic sandbox tests in `TestProblemFormation`, independently reviewed) the advisory *Research conditions* surface (`frontier/tools/research_conditions.py`), non-owning `--draws-on` provenance, `explore` as a category-free programme with lease reformulation, and optional `findings.tsv` early checkpoint circulation—leaving #2266's "not yet built" wording stale on master within minutes of merge. #2265 also documents two concrete limits: deterministic projection has no semantic deduplication, and prose-only contrasts (including selective partial contraction's 68 → 28 ms vs. 1,470 ms) do not auto-project until given structured records; undirected autonomous swarm behaviour remains unobserved.
**What changed:** Updated the intro, Figure 1 panel 3 and caption, Sections 3–5, and Sources of `docs/site/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems.md`, and appended #2265 evidence/use paths to `frontier/blog/decentralising-problem-formation.toml` (frozen `stop_test` untouched).
**What's next:** Release the hold once merged; subsequent independent critical reading remains post-publication.
**Caveats:** Dek and title unchanged, so social card and `cards.json` remain exact; no claim of observed swarm efficacy.
**Incidents:** none
**Utility:** 2 | Prevents stale implementation claims on master immediately after publication.
**Enjoyment:** 5. **Strain:** 1.
