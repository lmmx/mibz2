claim: release-scaling-tag-selection
by: codex
outcome: done
evidence: d68f5e657f5ca3e7b1b7e08baee13860a8b93f18:release-scaling/run-20261207T094646Z.tar.gz; receipt sha256 dee3b144647a9dce824dc5f8329b626058388d8b63db1e8cba97223b9e7ae9a3

**Failure:** the post-tag recipe ran successfully at py-0.5.24's commit, but its
v-only automatic selector timed v0.5.23 against v0.5.22. Successful submission
and receipt identity do not establish which releases were actually measured.
The existing bundle remains unchanged and is not relabelled.

**Repair:** release scaling fetches both stable tag families, sorts versions
numerically, deduplicates aliases by peeled commit, and rejects divergent
crate/Python aliases before timing. Two explicit revisions remain available
for registered comparisons. Python aliases produce plain version labels in
History metadata. The console records both resolved release commits.

**Validation:** eight actual-Git fixture tests cover Python-only publication,
annotated matching aliases, divergent aliases, numerical ordering, prerelease
exclusion, explicit revisions, missing predecessors and CLI failure. Existing
History scaling tests pass (three); Ruff check/format and the rendered Bash
recipe's syntax check pass. Frontier check: zero errors, zero warnings.

**Exact corrected-run handoff:** after this repair merges, queue one corrected
post-release scaling run using this recipe with `py-0.5.24` (peeled commit
`a62c6de6e99e3748105c1bbcc36e8893ea5d5ee0`) against `v0.5.23`
(`76f3a3ae8208501a0b73db6a90f485efc3deaea6`), ten paired rounds and the existing
thread grid/protocol. The queue recipe must include this fix; moving a ready
signal back to the old release commit would select the wrong pair again.
Use the normal queue ownership, registration and exact-pin signal procedure.
This is a correction of wrong input selection, not a statistical repeat.
The `release-0-5-24-history` continuation owns verification and recording of
that returned run. Crate publication remains owner-blocked and is unchanged.

**Utility:** 2 | removes silent selection of the wrong release after partial publication.
