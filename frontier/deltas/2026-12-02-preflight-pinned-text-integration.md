claim: preflight-pinned-text
by: codex
outcome: done
evidence: PR #2258 head b51270905d757abc01b99e36743c43a271f73b19 merged as 034edb545bfbed4cb702eefd0414f8dcc2c260fd; PR #2223 head 47aa40df79336c20a34513b07ea8199f7d961bbc merged as bf327a2e5ddcf9b0c686f7026f36178997a7f0af

**What was asked:** Independently integrate the pending preflight corpus admission and disposition its older retention receipt.
**What I found:** Admission preserves the frozen stop_test, done_when, owned_paths, needs and premises; it raises the contemporaneous open count from 7 to 8 against the unchanged limit of 12. The older receipt accurately records 12 open claims on 7234284b and four source files equal to its e52cb3e7 audit base. Its historical fingerprint does not override the subsequently changed claim.
**What changed:** Merged both exact heads under their independently acquired integration reservations. The current claim stays open; the old observation remains append-only history. Neither PR changes a corpus, recipe, implementation or frozen verdict.
**Validation:** Both exact-head pre/post-merge checks passed; frontier.py check reported 0 errors and 0 warnings on both heads; git diff --check passed; all Actions checks succeeded or skipped and both legacy pre-commit statuses succeeded. Commit author and committer identities were checked. finish-review released both reservations on origin.
**What's next:** The admitted candidate-local pinned-object retrieval and actual generator provenance implementation remains takeable through the ordinary claim path. Preserve its focused full-parent, shallow-parent and fallback tests and independent review before a future release preflight uses it.
**Caveats:** This completes the admission/integration obstruction only, not the corpus implementation. No performance or corpus-generation result is claimed.
**Incidents:** none
**Utility:** 2 | resolves two integration roots and makes the existing release-corpus correctness repair ordinarily takeable.
