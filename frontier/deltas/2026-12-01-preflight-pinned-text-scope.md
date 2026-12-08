claim: preflight-pinned-text
by: codex
outcome: done
evidence: 10a0022c9179be1fb8b0400874b05d2e4ce780ea; bench/release_preflight.py::materialize_sources; tests/common/mod.rs::bench_corpora; examples/ab.rs::gen

**What was asked:** consolidate the deferred preflight corpus repair against current release state and its exact source-lookup mechanism.
**What I found:** 0.5.23 is complete; its between-release deferral has cleared. The parent checkout already has the text pin, but the actual helper creates a depth-one candidate repository without it. The generator looks there through compiled-in CARGO_MANIFEST_DIR, so a parent fetch or changed cwd alone cannot fix the fallback.
**Evidence:** a local file-origin replay of materialize_sources at the named master produced a shallow candidate at the exact head; the parent could read the pin, the candidate's git ls-tree exited 128, and an exact-pin depth-one fetch into the candidate changed that result to 0 while preserving HEAD. This exercised source lookup, not a decoder benchmark or full corpus-generation run.
**What changed:** narrowed the claim to candidate-local pin availability and actual stderr provenance; included bench/test_release_preflight.py in owned_paths; admitted it from idea to open (10 existing open cards before this edit, limit 12). The frozen stop_test is byte-identical.
**Validation:** python3 bench/test_release_preflight.py: 22 tests pass; frontier check: 0 errors, with a concurrent release-due warning after #1943. No recipe, production code, frozen verdict or past bundle changed.
**What's next:** take preflight-pinned-text normally, fix candidate-local object access and inputs/report provenance, cover full-parent and shallow-parent cases, then obtain the existing independent review before the next preflight uses it. No workstation run is queued by this consolidation.
**Handoff:** PR #2016 admits the claim. The producer consolidation hold cannot pass verify while master still has status idea; the existing exact-head admission integration path requires a different instance (review-2026-11-30T115853Z-dca7aa.md). Its continuation records the exact head and next action; release the producer hold for that path, without bypassing verify.
**Caveats:** the exact-pin retrieval experiment demonstrates the root cause and a feasible repair, not a merged fix. Existing paired preflight results remain valid in their recorded scope.
**Incidents:** none
**Utility:** 2 | makes the inter-release corpus repair takeable with an exact reproduction and avoids a parent-only fix that would leave the fallback intact.
**Retain obligations:** 64eb5070b448 | the corpus pin still fails in the isolated candidate; the release deferral has cleared and the repair is narrowly actionable.
