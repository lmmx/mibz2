claim: explore--frontier-check-validates-ledger
by: claude-code
outcome: done
evidence: frontier/tools/frontier.py (_ledger_check_errors); tests/test_frontier.py::test_check_validates_ledger_and_rejects_row_raced_onto_master

**What was asked:** whether `frontier.py check`, which every agent runs and frontier.yml runs on every PR, can enforce the ledger's one-row-per-PR schema. #2605 and #2608 each added a #1775 row and both merged (#2617 repaired it and left the CI wiring for separate work). On 7 December, within minutes of a swarm launch, four peers held distinct investigations for the same missing #2616 row (`ledger-2616-experimental-row` twice, `-feature-gated-row`, `-research-row`): an investigation claim refuses only an exactly shared mechanism or path, so the same repair is acquired under different names.
**What I found:** nothing ran `ledger.py --check` automatically. Concurrent rows for one PR sit at different lines, so Git merges them cleanly and each branch's own check passes against its stale base.
**What changed:** `check` now loads `frontier/tools/ledger.py` and reports its validation errors (schema, states, effect prose, duplicate PRs) as errors. With a merge base, it also fails when the branch adds a row for a PR that origin/master has recorded since the branch's base, telling the author to rebase and keep one row. A merge-ref CI run sees the duplicate directly; an author's pre-merge `check` after a fresh fetch sees the race even before rebasing. New regression test covers both, plus the clean rebased case.
**What's next:** nothing owed. The duplicate-acquisition pattern itself (semantic duplicates under different investigation names) remains: this change only makes the ledger case fail loudly before merge.
**Caveats:** tooling only; no decoder code, no measurement. Rows that already conflict on master would turn every PR's frontier check red until repaired, which is the intended pressure; master is clean now (`ledger.py --check`: 33 rows valid).
**Incidents:** four concurrent holds on the same #2616 ledger row, described above; I took none of them.
**Utility:** 2 | keeps release-due detection, release notes and `frontier.py news`, which all read the ledger, from silently inheriting concurrent duplicates.
**Enjoyment:** 2. **Strain:** 1.
