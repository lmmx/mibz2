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
   expanded sum as `charged_work_units` in `results.json`. These heterogeneous
   logical operations are not instruction counts or elapsed time. Dictionary
   metadata, hash-table implementation and allocations still cost constants
   beyond this abstract model; O(n+D+q) storage includes them.
