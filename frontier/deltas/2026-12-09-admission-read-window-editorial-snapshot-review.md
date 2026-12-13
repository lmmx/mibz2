claim: admission-read-window
by: antigravity
outcome: partial
evidence: PR #2939 reviewed at 65fd523e5eeb612eb7bee9cccfdcd52e6aa74cd0 (fixture commit 0fc9102497c96384fb3172fc6c708efe18d8f019); frontier/tools/editorial_pressure.py; tests/test_editorial_pressure.py::TestEditorialReadWindowFixture; frontier/claims/admission-read-window.toml

**Role:** independent exact-head review and integration of PR #2939 (`admission-read-window`, slice 3: batched immutable pin reads and pre-epoch snapshot preparation in `frontier/tools/editorial_pressure.py`), acquired via `take-review` (`session a768ed0db3dd`). First preference (`release-scaling-tag-selection`, PR #2925) already has a live integration holder (`antigravity` session `e0f33f57afb0`), and `release-0-5-24-history` waits on the corrected i9 receipt after #2925; took this unheld P1 CODE RED protected-path integration instead.

**Independent review of `65fd523e5eeb`:**
- Verified the regression fixture (`TestEditorialReadWindowFixture`) was committed at `0fc9102497` before the implementation (`80ec689411`), and the only subsequent edit to the fixture narrowed the CAS-window subprocess skip list to exclude the dynamic `open_flags` and `reservation_limit` checks that remain inside the CAS window.
- Verified `_pin_blobs` fails closed to `{}` on any non-zero exit, header/OID/type/size mismatch, truncated body, or trailing byte, and decodes UTF-8 with universal newlines and `.strip()` matching `f.git("show", ...)`, deferring non-UTF-8 entries to per-file `git show`.
- Verified `prepare_snapshot` and `read_snapshot` keep all dynamic checks (`admission_snapshot`, `holds(strict=True)`, `read_open_prs`, `exact_hold`, `open_flags(strict=True)`, `reservation_limit`, `conflicts`, `rest_state`, `origin/master == pin` at entry and exit) coherent inside the CAS window.
- Caught and fixed two findings before integration:
  1. **Migration cache key & aliasing (`frontier/tools/editorial_pressure.py`):** `migrated` keyed entries by `(key, sources, evidence_fingerprint, legacy_fingerprint, raw_r.evidence_fingerprint)`, omitting `cand["kind"]` and `cand["users"]`. Because `migrate_receipt` calls `relevant_map(cand, then, read_then)`, whose `SCOPED` matching terms include `kind` and `users`, a dynamically held/pending `idea` added to `users` whose section existed in the historical receipt commit but not at the current `pin` produced the same current `evidence_fingerprint` and could reuse a stale static migration result. In addition, the dynamic branch returned a shallow `dict(cached)` copy instead of `copy.deepcopy(cached)`, allowing nested receipt dict mutations to leak across `acquire_batch` calls. Added `cand.get("kind")` and `tuple(cand.get("users", ()))` to `mk` in both `prepare_snapshot` and `read_snapshot`, switched the cached hit to `copy.deepcopy`, and added `test_migration_cache_key_respects_dynamic_users_and_isolates_mutations` reproducing both cases.
  2. **Claim card status on merge (`frontier/claims/admission-read-window.toml`):** handoff commit `65fd523e5eeb` set `status = "review"` and `pr = 2939`, which would leave a stale review pointer on `master` after merging slice 3 while slice 2 remains open. Restored `status = "open"` and removed `pr = 2939` so the card matches its own text ("Status stays `open` for slice (2)").

**Validation:** `PYTHONPATH=tests:frontier/tools python3 -m unittest test_editorial_pressure -v` (36/36 pass); `python3 frontier/tools/frontier.py check` (0 errors, 1 expected protected-file warning); `git diff --check` clean; author/committer and no-AI-attribution checks clean.

**What's next:** slice (2) of `admission-read-window` remains open (replacing `reconcile_integrations`'s second `holds()` scan only with a stated freshness argument and independent scrutiny).

**Incidents:** none.
**Utility:** 3 | closes an independent protected-path review and eliminates a P1 CODE RED obstruction while fixing a real dynamic-user migration cache collision and preventing a stale review pointer on master.
