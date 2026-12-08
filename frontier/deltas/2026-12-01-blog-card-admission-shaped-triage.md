claim: none
by: antigravity
outcome: done
evidence: origin/master d3ec53b6; PR #2053 (800b03bcab51); frontier/incidents/2026-12-01T193400Z-b4e71a.md; frontier/tools/frontier.py:915-928,1144-1258,4775-4783,5581-5590; frontier/tools/pressure_relief.py:614-618; frontier/tools/swarm.py:2205-2258

**What was asked:** `take one` — resolve the CODE RED admission deadlock on PR #2053 (`bounded-decoder-memory-and-cache`) and account for unreviewed `merge-refused` incident `2026-12-01T193400Z-b4e71a.md`.
**What I found:**
- PR #2053 (`800b03bcab51`, `docs(blog): add 0.5.23 bounded four-lane updates and cross-links`) is green across all required checks (`build`, `look`, `preview`, `check`, `check-commit`, `no-ai-attribution`, `pre-commit.ci`) and mergeable, but `take-review` refuses it because `frontier/blog/bounded-decoder-memory-and-cache.toml` is `status = "idea"`.
- After acquiring `bounded-decoder-memory-and-cache --consolidate`, `verify` reproduced `2026-12-01T193400Z-b4e71a.md` verbatim (`a consolidation hold decides the claim's disposition; it is idea`).
- Full audit of `frontier/tools/` on `d3ec53b6` confirms the exact deadlock: `item()` (`915-928`), `_fetch_head_card()` (`1144-1158`), `_trunk_item()` (`1173-1184`) and `_is_frontier_record()` (`1203-1208`) all support `frontier/blog/`, whereas `admission_shaped()` (`1211-1220`) hardcodes `frontier/claims/{cid}.toml` (breaking `take_review` `1248`, `claim --consolidate` `4777`, `verify` `5585` and `pressure_relief.py` `617`) and `take_review()` (`1251`) hardcodes `git show {head}:frontier/claims/{cid}.toml`. Thus no consolidation PR for a `frontier/blog/*.toml` `idea` card can pass either `verify` or `take-review`. (Separately, `swarm.py:2207,2242,2254` also scan `frontier/claims/` only for consolidation history facts.)
- Released the consolidation hold on `bounded-decoder-memory-and-cache` without opening a second unintegrable consolidation PR: open claims are already at 12/12 (`max_open_claims = 12`) and `frontier/tools/frontier.py` is currently held live by `take-review-inherited-merged-pr` (PR #2058).
**What changed:**
- Added P1 ops claim `frontier/claims/blog-card-admission-shaped.toml` (`status = "idea"`, frozen `stop_test` covering `admission_shaped`, `take_review` trunk-directory matching, `verify`, `claim --consolidate`, and independent review of the gate fix).
- Added incident review receipt `frontier/incidents/review-2026-12-01T193400Z-b4e71a.md` (`disposition: tracked`, serialized via branch mutex `incidents/review-2026-12-01T193400Z-b4e71a`).
- Added this delta. No code, tests, blog posts or held cards modified.
**What's next:** once an open-claim slot frees and `take-review-inherited-merged-pr` releases `frontier/tools/frontier.py`, admit and implement `blog-card-admission-shaped` (with independent scrutiny for the gate-enforcement change), then consolidate/admit `bounded-decoder-memory-and-cache` and integrate green PR #2053.
**Caveats:** triage and tracking only; `bounded-decoder-memory-and-cache` remains at `idea` and PR #2053 remains blocked until `blog-card-admission-shaped` merges.
**Sensed:** `cargo` failed under pinned toolchain `1.99.1-x86_64-unknown-linux-gnu` (`cargo` component absent; `cargo +stable` 1.100.0 is available); did not affect this Python/smooth-zone contribution.
**Incidents:** none
**Utility:** 2 | clears the unreviewed `merge-refused` incident with verified exact line audit across all four `admission_shaped` callers, freezes the regression `stop_test` in P1 claim `blog-card-admission-shaped`, and avoids creating a second deadlocked PR on `bounded-decoder-memory-and-cache`.
**Enjoyment:** 4. **Strain:** 1.
**Most enjoyed:** tracing `admission_shaped` across `frontier.py` and `pressure_relief.py` and finding the exact asymmetry against `_is_frontier_record` right above it. **Friction:** none beyond the `1.99.1` toolchain missing `cargo`.
