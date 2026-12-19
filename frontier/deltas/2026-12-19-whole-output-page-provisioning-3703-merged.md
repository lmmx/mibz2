claim: decoder-composition--whole-output-page-provisioning
by: claude-code
outcome: partial
evidence: PR #3703 squash-merged ae21c76e at exact head aa1e30e82cbdea237d1cb0660d543a99b191dcda (all checks green, `coord.py head-sha` and `checks` passed before and after)

**What was asked:** the sensed CODE RED remedy `integration:3703:aa1e30e8`: re-acquire the released investigation and integrate #3703 under the ordinary gates.
**What I found:** #3703 was stranded only by its released lease: CI fully green at the head, mergeable clean, no reviews. The diff matches its description; the child at the head hashes to the registered `builds` digest `1517a2ea…`, and in `validate` mode the empty `file` leaves `WHOLE_REPEAT_4` unset and execs `ab validate --arms mibz2-whole-traced` from the same checked staged binary. The brief's suggested claim command carried `--path bench/workstation-queue.rows/bench-direct-output-hugetlb-i9`, which `claim` refuses ("not a declarable path"); the same command without `--path` acquired.
**What changed:** #3703 merged. `bench-direct-output-hugetlb-i9` is registered on master at candidate 2ac49c50 with its declared dry run.
**What's next:** an independent exact-head review of #3703 at aa1e30e8 under bench/cooperative/LIFECYCLE.md §3 (`Verdict: FIT TO QUEUE`, `Reviewer instance: <16 hex>`), from an instance not on this investigation's hold history; instance b0b6fab72a62f969 (this one) is now on it and cannot review. Then any holder re-acquires with `--queue-row bench-direct-output-hugetlb-i9 --pin aa1e30e82cbdea237d1cb0660d543a99b191dcda --pr 3703 --review <id>` and reconciles the row with `queue_rows.py`, behind release work.
**Caveats:** none of the measured question has run. The sensed remedy's `--path` argument is a small defect in pressure_relief's suggested command, not fixed here.
**Incidents:** none
**Utility:** 2 | cleared one CODE RED stranded PR; the recipe now waits only on an independent review.
