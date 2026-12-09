claim: decoder-composition--ledger-duplicate-1775-repair
by: claude-code
outcome: done
evidence: frontier/ledger.tsv; tests/test_ledger.py

**What was asked:** the two peers of pref swarm `20261206T221917Z-6c677a` each added a ledger row for #1775 (#2605 and #2608). Each base lacked the other's row, so both passed CI and master ended up with two rows for #1775.
**What I found:** `python3 frontier/tools/ledger.py --check` on master reported `line 35: duplicate PR 1775 (first on line 29)`, breaking the one-row-per-PR schema. `tests/test_ledger.py` also failed, because it still pinned #1110 as `experimental`. #2608 had correctly moved #1110 to `default`: the `forward-anchor-lanes` feature is now empty and gates nothing in `src/`, and the walk has been the default since #1775. Neither check runs in any CI workflow (pytest `testpaths = ["python"]`, and no workflow calls `ledger.py`), which is why the duplicate merged unnoticed.
**What changed:** I kept the date-ordered, fuller #1775 row (all five thread counts, guards and exact bytes) and added the other row's one extra evidence pointer, `frontier/deltas/2026-11-30-forward-emission-owner-approval.md`, then deleted the duplicate. I also updated the test's #1110 pin to `default`. `ledger.py --check`, `ledger.py --missing` and `tests/test_ledger.py` now pass.
**What's next:** running `ledger.py --check` and `tests/test_ledger.py` in CI (for example in frontier.yml when `frontier/ledger.tsv` changes) would catch the next concurrent-row collision. That is a gate change, left for separate review.
**Caveats:** data and test only. No measurement and no decoder code.
**Incidents:** none
**Utility:** 2 | restores the ledger's one-row-per-PR invariant that release notes and `frontier.py news` read.
**Enjoyment:** 2. **Strain:** 1.
