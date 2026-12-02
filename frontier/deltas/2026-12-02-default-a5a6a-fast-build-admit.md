claim: default-a5a6a-fast-build
by: claude-code
outcome: done
evidence: master 25f3915e; origin/build/default-a5a6a-fast f451359d (base a5b51da2); hold/low-thread-open-unification (released; PR #1940 closed unmerged); frontier/deltas/2026-12-01-default-a5a6a-fast-build-retain.md

**What was asked:** consolidate `default-a5a6a-fast-build` (`idea`, P2), whose 1 December retain named two admission conditions: an open slot under `max_open_claims = 12`, and `src/open.rs` free of the parked #1940 hold.
**What I found:** both conditions hold on `25f3915e`. Nine non-programme claims are open. No live lease lists any of the claim's four paths; `hold/low-thread-open-unification` is released and #1940 closed unmerged. The shipped Wikidata plans remain worker-bound (`frontier/DECODER.md`, fifty-ninth pass), so this worker-CPU cut converts to wall at shipped thread counts. `f451359d` cherry-picks onto master with the single known conflict in `construct_and_record` (keep the `ideal-construction` timer, pass `injective`), and `cargo test --release --lib open::` passes 51/51 on the rebased tree.
**Decision:** admit (`idea` → `open`). A dated note is appended to `question`; `stop_test`, `done_when`, `owned_paths`, `mechanisms` and `priority` are unchanged.
**What's next:** claim it ordinarily, rebase `f451359d`, run the frozen `stop_test` checks (VM paired A/B on `base` and `JCC-32B`, `objdump` hygiene, Miri, CI `bench`), and integrate through ordinary CI. I intend to take the implementation myself once this admission merges.
**Caveats:** admission only; no timing was taken for this decision.
**Incidents:** none
**Utility:** 2 | admits a preserved zero-unsafe worker-CPU cut whose only blockers were the open-claim cap and a released hold.
