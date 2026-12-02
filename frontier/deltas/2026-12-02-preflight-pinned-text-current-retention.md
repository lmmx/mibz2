claim: preflight-pinned-text
by: codex
outcome: done
evidence: master 7234284b; frontier/deltas/2026-12-02-preflight-pinned-text-retain-cap.md; frontier/tools/swarm.py:2284; bench/release_preflight.py:1600; tests/common/mod.rs:424; examples/ab.rs:2912

**What was asked:** Consolidate the repeated preflight-pinned-text attraction against its current obligation and admission capacity.
**What I found:** The prior retention records fingerprint `64eb5070b448`, while the integrated claim's status/question/stop_test/done_when and live-successor set hash to `a9ae5885df76`. The question acquired its final cap-retention paragraph during integration, so the old receipt no longer quiets the unchanged oldest-idea attraction. On master `7234284b`, open claims remain 12/12; no implementation is admitted.
**Primary-source check:** `materialize_sources` still fetches each candidate at depth one; `bench_corpora` still reads BENCH_TEXT_COMMIT through compiled-in CARGO_MANIFEST_DIR; `ab gen` still emits actual source and fallback on stderr. These three files and bench/test_release_preflight.py are byte-identical to the previous audit base `e52cb3e7`. The recorded candidate-local pin repair and provenance capture remain appropriate.
**Decision:** Retain the current claim unchanged at idea until an ordinary open slot exists between releases. Do not repeat the source audit merely because its old retention fingerprint was stale. Implementing still requires admission, an ordinary hold, focused candidate-local fetch/provenance coverage and the already-required independent review.
**What changed:** This append-only retention receipt names the integrated obligation fingerprint; no claim field, frozen test, corpus, recipe, authority or decoder path changes.
**What's next:** Independent integration of this admission-record-only receipt, then ordinary admission of preflight-pinned-text once capacity permits. A change to its obligation set will invalidate this receipt normally.
**Caveats:** Source inspection and identical-file comparison, not a fresh corpus build or target-machine result. The prior paired preflights retain their frozen verdicts.
**Incidents:** none
**Utility:** 1 | removes a repeated consolidation attraction while preserving the concrete release-corpus repair.
**Retain obligations:** a9ae5885df76 | current narrowed candidate-local corpus repair remains necessary; retain at idea pending ordinary open capacity between releases.
