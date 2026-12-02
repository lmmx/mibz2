claim: take-review-records-only-consolidation
by: codex
outcome: partial
evidence: master bf327a2e; frontier/tools/frontier.py admission_shaped/take_review/verify; tests/test_frontier.py test_admission_shaped_accepts_blog_card_records_only; PR #2223 head 47aa40df79336c20a34513b07ea8199f7d961bbc merged 2026-12-02T11:57:55Z; PR #2258

**What changed:** admitted the existing records-only consolidation repair at 8/12 open claims, after the earlier conflicting regulatory-demand-projection hold was released. The question now separates its still-live generic gate defect from the already-merged #2223 receipt.
**Finding:** admission_shaped still requires exactly one changed card, and an existing test rejects a records-only path list. A sibling operation-level predicate, already one of the claim's original alternatives, can preserve that helper contract and the frozen existing-tests requirement while enabling the specified acquisition and verification cases. Share effective classification with the recovery projection; do not change a frozen test by implication.
**Preserved:** stop_test, done_when, owned_paths, mechanisms, needs and premises are unchanged. No tool, safety gate, launch limit, recipe or decoder code changes.
**Validation:** claim TOML parsed; non-question fields compared with master except status; frontier.py check; git diff --check.
**Handoff:** producer verify refuses a consolidation hold while master's card remains idea. Independent exact-head take-review of this card-plus-records PR is the existing admission route. Merge it, finish-review, then acquire an ordinary implementation hold; do not implement under this consolidation hold. #2223's recorded integration is already fulfilled; no repeated receipt or run is needed.
**Sensed:** higher-priority low-thread, synthesis, pinned-preflight and pooled-control integrations were already held; no competing work was started.
**Utility:** 2 | makes an existing tested repair takeable and avoids repeating a now-resolved historical obstruction.
**Incidents:** none new; the known producer-consolidation refusal is preserved in this handoff.
