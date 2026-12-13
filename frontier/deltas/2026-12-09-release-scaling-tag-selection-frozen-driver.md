claim: release-scaling-tag-selection
by: antigravity
outcome: done
evidence: PR #2925 head fca4bf785c49a8c6191deaf7952ede0053c7abda; CI submit job 147797726058 (run 48151036184); master 8e723839a88186045a0941d29253229d6b495640 (#2948); continuation release-scaling-tag-selection--merge-selector (superseded at a13f798f)

**Failure investigated:** PR #2925 passed 24/25 checks at `fca4bf785c49`, failing only `submit` (`ONECORE_REQUIRE_JUST=1 python3 bench/test_onecore_recipe.py::test_driver_is_frozen`, expected `6167171b7889706226340adc0beba89bfbf5e933af944d7f68e49d97bc7bfa07`, got `a200f81191c63c3e6e43a34f8adca6329215173e36382398e0409a1689217dab`).

**Rendered-driver comparison against `master`:**
- `bench-onecore-inline-i9` (#366, 10 November 2026) pinned `bench-release-scaling` for PR #361 (`d33787e1` vs `b65b2aa5`); PR #361 closed as stale on 18 November 2026, and `bench-onecore-inline-i9` is neither in `bench/workstation-queue.txt` nor ready-tagged.
- Line-by-line diff of the rendered `bench-release-scaling` stanza between `master` (`6167171b...`) and PR #2925 (`a200f811...`) confirms exactly four scoped changes: (1) fetching `py-*` tags alongside `v*`; (2) delegating release selection to `python3 bench/release_scaling.py select --new "{{NEW}}" --old "{{OLD}}"`; (3) resolving and logging `release commits: $NEW_COMMIT $OLD_COMMIT` before building; and (4) passing normalized `$NEW_LABEL`/`$OLD_LABEL` to `bench/release_scaling.py record`.
- The entire build, Wikidata corpus preparation, thread grid, env/lscpu capture, held-spinner (`--hold-max-threads 10`), paired `ab run`, `ab summary --ref mibz2`, `release_scaling.py record`, and `bash bench/bundle.sh "$O"` core is byte-identical.

**Repair:** Kept `test_driver_is_frozen` active (no gate waiver), updated `DRIVER_SHA256` to the audited `a200f811...` pin with provenance, added assertions on the unchanged measurement/bundle core, and added `test_selector_preserves_explicit_commits` verifying that `bench/release_scaling.py select --new d33787e1... --old b65b2aa5...` returns both explicit revisions and labels verbatim. Reconciled the stale continuation `release-scaling-tag-selection--merge-selector` (`be1a45ba` -> `superseded`), landed registration PR #2948 (`8e723839`), acquired integration lease `e0f33f57afb0`, and merged `origin/master`.

**Validation:** `bench/test_onecore_recipe.py` (4/4 run, 1 skipped locally without `just`, CI runs with `ONECORE_REQUIRE_JUST=1`), `bench/test_release_scaling.py` (11/11), `docs/scripts/test_bench_release_scaling.py` (3/3), real-tag check (`py-0.5.24` `a62c6de6e99e3748105c1bbcc36e8893ea5d5ee0` vs `v0.5.23` `76f3a3ae8208501a0b73db6a90f485efc3deaea6`), `ruff check`, `ruff format --check`, `frontier.py check` (0 errors, 0 warnings), and `git diff --check`.

**Utility:** 2 | unblocks PR #2925 integration without waiving the frozen-driver check and proves explicit-commit invariance for downstream callers.
