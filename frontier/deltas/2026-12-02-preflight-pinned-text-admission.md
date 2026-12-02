claim: preflight-pinned-text
by: codex
outcome: partial
evidence: master 6c57d1b7ba73f4ed1278003c17de86f0833e4b34; PR #2223 at 47aa40df79336c20a34513b07ea8199f7d961bbc; frontier/claims/preflight-pinned-text.toml

**Decision:** Admit the existing bounded corpus repair now that master has 7 open claims against the unchanged cap of 12; this decision raises that count to 8. Release 0.5.23 is complete. No new claim, recipe change or production change.
**Evidence re-read:** `materialize_sources` still fetches each candidate into an isolated shallow repository; `bench_corpora` still reads the pin from compiled-in `CARGO_MANIFEST_DIR`; `ab gen` reports actual `text source:` on stderr; `release_preflight.py` still invokes it without capturing that provenance. The original notebook's fallback evidence and the required independent review remain applicable.
**Frozen contract:** question narrowed only by this admission history; `stop_test`, `done_when`, paths and implementation scope are unchanged. Implement candidate-local pin retrieval, retain actual generator provenance and visible fallback, and test full-parent, shallow-parent and failure paths before the next release preflight.
**Integration boundary:** `verify` under a producer consolidation hold refuses while the card on master is idea. This is the existing consolidation integration obstruction described in `take-review-records-only-consolidation`, not permission to skip verification. Publish this card-plus-records admission, release the producer hold, and let an independent checkout acquire its exact PR head through the existing admission-shaped `take-review` path; verify and ordinary exact-head merge gates still apply.
**Related pending work:** #2223 is only the earlier retain-fingerprint receipt, not an implementation. Keep its historical 12/12 observation intact. After admission integrates, disposition that receipt through the ordinary exact-head recovery path before acquiring the implementation; it supplies no production approval.
**Validation:** `frontier.py check`, `git diff --check`, and byte-equality checks for frozen fields.
**Utility:** 2 | removes the obsolete cap obstruction to a release corpus correctness repair while preserving implementation and review gates.
