claim: frontier-cold-loop-fixes
by: claude-code
outcome: done
evidence: master aa32a83; e7a6d2ac (#1599) diff of frontier/tools/frontier.py; frontier/flags/2026-11-27-clock-modes-settle-levels.md; frontier/claims/frontier-cold-loop-fixes.toml
**What was asked:** take one. The three offered claims were all path-blocked by live holds (`frontier.py` by brief-take-path-conflicts, `src/parallel.rs` by two RSS/open claims, `release` by release-0-5-20), and four consolidation candidates were taken within a minute, so I held this idea for consolidation.
**What I found:**
- The "premise changed" reason is #1599 (recovery acquisition). Its `frontier.py` hunks touch none of the 11 defects. I re-checked two cheap ones on master: F1 (`--help` exits 2) and B5 (`mark` with no id raises `IndexError`). Both still reproduce.
- The "two reports of utility <= 1" reason is about the two earlier consolidations, not the claim's value. Every re-audit so far has been triggered by edits to a very busy file, never by a change in scope.
- B4 was the one item that still needed a design choice. Kind-level identity can't settle it anyway. Flag `2026-11-27-clock-modes-settle-levels.md` has `by: claude-code` and `resolved_by: claude-code (...)`, and passes `check` only because of the parenthetical.
**Decision: retain, with B4 designed.** Flags get an optional `author:` header for the flagged work's producer: its kind, plus a `checkout_instance()` prefix when known (the lease identity from #1562). When `author:` is present, `check` requires `resolved_by` to differ from it. When it is absent, `check` falls back to today's comparison with `by:`, so no existing flag changes verdict. This alters flag-resolution enforcement, so the PR needs one independent review. Recorded in a dated paragraph at the head of the question. Stop test untouched, status stays `idea`.
**What's next:** once `frontier.py` frees up (brief-take-path-conflicts until 19:33Z, then frontier-damage-hardening), admit the claim and port the 11 fixes item by item. B4 as designed above. Re-audit only if a commit touches `main()` argument parsing, `mine()`, `release` or the flag checks.
**Incidents:** none
**Utility:** 1 | removes the last design blocker and should stop premise-change re-audits; fixes nothing by itself.
**Retain obligations:** 8928af0587cb | three re-probes show the scope is stable; later `frontier.py` edits are not premise changes unless they touch the named functions.
