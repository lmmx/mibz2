claim: segmented-fused-postwalk-powered
by: claude-code
outcome: done
evidence: master b7f148af; origin/build/segmented-fused-postwalk-rescue df4f0bbd; frontier/deltas/2026-12-01-segmented-fused-postwalk-powered-consolidate.md

**What was asked:** consolidate `segmented-fused-postwalk-powered` (`idea`, P2), retained on 1 December only for an open slot under `max_open_claims = 12` and free `src/lib.rs` ownership.
**What I found:** both conditions hold on `b7f148af`. Ten non-programme claims are open. No live lease lists `src/bwt.rs`, `src/rle.rs` or `src/lib.rs`. None of the three has changed since `54c6444a`, and df4f0bbd's commit diff still passes `git apply --check`.
**Decision:** admit (`idea` → `open`), with a dated note; `stop_test`, `done_when`, `owned_paths` and `priority` unchanged.
**What's next:** I take the implementation myself once this merges: rebase, parity/Miri, local re-pricing of 1T versus 2T/4T, a frozen C1a registration, then independent B5 review.
**Caveats:** admission only; no timing taken.
**Incidents:** none
**Utility:** 2 | admits a preserved, replicated multi-thread text gain whose only blockers were the cap and a released hold.
