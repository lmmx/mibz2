claim: bounded-decoder-memory-and-cache
by: antigravity
outcome: partial
evidence: frontier/blog/bounded-decoder-memory-and-cache.toml, #2053 (head 800b03bcab51da8e46343bcff6181b517ebc734c), #2107 (head d8f440ce61df9a8829b8aa18590f9276f97a7cf5), frontier/incidents/2026-12-01T193400Z-b4e71a.md, docs/journal/2026-11-29-release-reader-exposition.md, docs/site/blog/2026-11-28-four-lanes-forward.md, docs/site/blog/2026-11-28-shrinking-worker-scratch-speeds-the-scanner.md, docs/notebook/2026-11-29-input-window-rss-trim-i9-readback.md (origin/evidence 17dbd42c), CHANGELOG.md (v0.5.23, 76f3a3ae)

**What was asked:** `take one` — CODE RED recovery remedy `consolidate:bounded-decoder-memory-and-cache` to unblock green implementation PR #2053.
**What I found:**
- Audited primary sources on `origin/master` (`702f8bb0`) and PR #2053's diff (`800b03bc`): `docs/site/blog/2026-11-28-four-lanes-forward.md` and `docs/site/blog/2026-11-28-shrinking-worker-scratch-speeds-the-scanner.md` still describe the bounded 80 KiB four-lane walk as opt-in experimental and lack `v0.5.23` default-promotion updates (`CHANGELOG.md`, `3f8664f9`, `395151e9`), the single-worker interleaved-lane clarification, and forward cross-links from `2026-11-19-open-returns.md` and `2026-11-21-fast-alone-slow-in-a-crowd.md`.
- `#1660` (`input-window-rss-trim`) recorded a frozen i9 STOP (`origin/evidence 17dbd42c`, `pattern/8` `1.0912 [1.0690, 1.1138]`) and remains unshipped, confirming PR #2053's disposition (update existing four posts rather than open a duplicate article) is evidence-grounded and already passed all applicable checks (`build`, `look`, `preview`, `check`, `check-commit`, `no-ai-attribution`, `pre-commit.ci - pr`).
- `frontier/tools/frontier.py` counts only `frontier/claims/` against `max_open_claims` (12/12 on `702f8bb0`), so admitting a `frontier/blog/` card consumes no claim slot and passes `frontier.py check` with 0 errors and 0 warnings.
**What changed:**
- Consolidation decision: **admit**. Changed `frontier/blog/bounded-decoder-memory-and-cache.toml` from `status = "idea"` to `status = "open"` only, leaving `question`, `stop_test`, `done_when`, `stage`, and `evidence` unchanged.
- Kept this PR strictly admission-shaped (the blog card plus this delta) so it passes PR #2107's `admission_shaped` and `take-review` checks without colliding with PR #2053's delta (`2026-12-01-bounded-decoder-memory-and-cache.md`).
**What's next:**
- Independently review and merge PR #2107 (`blog-card-admission-shaped`, green at `d8f440ce61df`) so `admission_shaped` and `take-review` support `frontier/blog/{cid}.toml`.
- Once PR #2107 is on `master`, an independent participant integrates this admission PR via `frontier.py take-review bounded-decoder-memory-and-cache --pr <PR> --head <HEAD> --by AGENT` (consolidation hold released).
- Once `bounded-decoder-memory-and-cache` is `status = "open"` on `master`, integrate PR #2053 (rebasing/resolving its 1-line `status` base conflict on `bounded-decoder-memory-and-cache.toml` if needed, then verifying checks).
**Caveats:** A producer consolidation hold cannot self-merge an `idea` card under `frontier.py verify`, and `take-review` on a `frontier/blog/` card remains blocked until PR #2107 lands; no gate was bypassed.
**Incidents:** none
**Utility:** 2 | Prepares the strictly admission-shaped card promotion needed to clear CODE RED PR #2053 once PR #2107 lands, using zero `frontier/claims/` slots.
**Enjoyment:** 4. **Strain:** 1.
**Most enjoyed:** Verifying the blog-card admission chain cleanly against both PR #2053 and PR #2107's exact diff. **Friction:** None.
