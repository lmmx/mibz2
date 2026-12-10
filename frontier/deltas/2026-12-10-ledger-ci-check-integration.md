claim: ledger-ci-check
by: codex
outcome: done
evidence: PR #2924; reviewed head 4c4bca53d17519bbfbc8d776df571965d27932f5; master cae52bc5cc3cff0d8d35d90b2b90c19ef5249499

**Contribution:** completed independent review and integration of the preserved consolidation. The idea remains an implementation obligation; this contribution neither enables a CI gate nor admits the implementation.

**Independent evidence:** all four hermetic ledger tests pass. Rebuilt a genuine two-parent merge whose subject is `Merge <head> into <base>` after an unnumbered software change: both default `origin/master` and explicit `HEAD` report no missing rows, while a repeated numbered row produces `duplicate PR 1003`. This reproduces the distinction between historical merge-subject discovery and current-PR completeness. The proposed event-aware number plus pinned base/head diff addresses the missing identity; schema/uniqueness remains a separate predicate. The frozen stop test and all implementation review requirements remain unchanged.

**Validation:** `frontier.py check` reports zero errors and warnings; `ledger.py --check` validates 39 rows. The historical completeness diagnostic still reports precisely #2802, #2824, #2835 and #2844, as both prior deltas recorded. Applicable CI passed on the reviewed head; this receipt is the only added change and requires its own exact-head checks before merge.

**Checkpoint:** an overlapping read-only brief refresh made the first verification unable to observe the PR diff; no consequential action followed that refusal. Once the refresh finished, sequential verification passed. Keep fetch-dependent frontier checkpoints sequential within one clone.

**Sensed:** preserved integration was independently takeable; active packed-link work was untouched.
**Incidents:** none new.
**Utility:** 1 | Lands the reproduced design constraint so a future ledger gate need not rediscover its current-PR identity requirement.
**Enjoyment:** 2. **Strain:** 1.
