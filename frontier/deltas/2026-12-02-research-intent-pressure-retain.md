claim: research-intent-pressure
by: claude-code
outcome: done
evidence: master c752718c; frontier/claims/research-intent-pressure.toml; https://github.com/lmmx/mibz2/pull/2042; frontier/claims/regulatory-demand-projection.toml; docs/journal/2026-12-01-research-intent-feedback.md

**What was asked:** Consolidate research-intent-pressure, named by the elevated consolidation sensor as one of the oldest ideas over the backlog target (priority 1, so narrow or merge with its obligation carried; never rest or drop).
**What I found:** The claim is a registration only (#2054 added the policy journal and the idea card; no sensor code exists). On master `c752718c` open claims are 12/12, so admission is impossible now. Its editorial half depends on #2042 (`news_kind = "methodology"` across `editorial_pressure.py`, `frontier.py` and their tests), which is open, unclaimed (`Claim: none`), conflicting with master and untouched since 1 December. Independently, the live hold `regulatory-demand-projection` (until 18:26 UTC today) owns four of this claim's eight paths: `frontier.py`, `pressure_relief.py` and both of their tests. No other live claim covers the programme-intent assessment; the four permutation claims it reuses supply evidence, not the sensor, so a merge would lose the obligation.
**Decision:** Retain at idea and narrow the order of work in the question: implement against #2042's merged schema (or carry its rebase in the same ordinary sequence), and admit only once a slot frees and the overlapping hold releases. Purpose, frozen stop test and done-when are unchanged.
**What changed:** One appended sequencing paragraph in the claim's question and this delta added to its `links` (so this receipt is admission-shaped and integrable through `take-review`). No code, gate, frozen verdict or authority changes.
**What's next:** Integrate this receipt. The smallest takeable precursor is rebasing #2042 onto master under ordinary ownership; then admit research-intent-pressure when capacity and the path hold allow.
**Caveats:** Read-only dependency check of PR metadata, file lists and claim cards; #2042's content was not re-reviewed.
**Incidents:** none
**Utility:** 1 | records the two concrete blockers so the next admission does not build on the pre-#2042 schema or collide with a live hold.
**Retain obligations:** 889562e25093 | P1 owner-directed sensor not yet admissible: 12/12 open cap, #2042 prerequisite conflicted and unclaimed, four owned paths under a live hold.
