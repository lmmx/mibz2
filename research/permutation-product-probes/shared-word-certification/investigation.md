# Append-only investigation log

1. Registration committed at `648fda35`, before executing the reference.
2. First implementation: SHA-256
   `de33663d8cfa10e710cabf4dc6bd2121bd6108e881c0d121173e22aa0d1cdf0c`.
   `results-first.json` retained: all exactness checks pass. Its counter records
   pair intern calls, word comparisons and target comparisons, but excludes
   power-jump construction, query bit tests and setup from that sum. Those were
   always real costs; the preliminary ratio is not a full work comparison.
3. Accounting refinement, with no algorithm change: separately count jump
   compositions, query bit tests, dictionary partition bit tests and setup
   scalar items (4n+D+3q for base validation/initial arrays, dictionary leaves
   and initial query arrays). Retain the narrower counters and expose their
   expanded sum as `charged_work_units` in `results-accounting.json`. These heterogeneous
   logical operations are not instruction counts or elapsed time. Dictionary
   metadata, hash-table implementation and allocations still cost constants
   beyond this abstract model; O(n+D+q) storage includes them.
4. Bound correction from source inspection, not an acceptance-rule change:
   the contract permits unused empty dictionary entries. With n=D=q=0 and d
   such entries, checking their type alone takes Omega(d) work. The general
   bound therefore needs dictionary entry count d: O(n H+D+d+q H) operations
   and O(n+D+d+q) storage including input. For nonempty words d<=D, recovering
   the original bound. Add an explicit 1,000-empty-entry check and charge the
   four per-entry scans to setup; final evidence is `results.json`. The frozen
   universally stated D-only bound is refuted at this metadata corner, retained
   above, and replaced only by this explicit corrected theorem.
5. Integration boundary: PR #2336 at
   `dd31e86464d7968e2db380cffe67e287d31d4145` has no check runs or Actions runs;
   aggregate commit status is pending with no contexts. The research checks
   passed locally, but the merge gates remain unmet. `continuation.py declare`
   rejects this investigation's double-hyphen ID before writing a continuation.
   Follow CONTINUATIONS.md's exact-pin PR/delta fallback, release the hold and
   leave the branch preserved; the PR body records the final handoff head.
