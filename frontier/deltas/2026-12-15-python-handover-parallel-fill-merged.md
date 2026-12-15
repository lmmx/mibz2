claim: python-decompress-shrink-behind
by: claude-code
outcome: done
evidence: #3405 merged at 1bf62b23 (exact head d22d93ae, all checks green, B5 review 6347783338); docs/notebook/2026-12-15-python-handover-parallel-fill/

**What was done:** I merged #3405 at its exact head `d22d93ae` once v0.5.28 had published (GitHub release and PyPI 0.5.28; RELEASING §2a). It went in under the B5 review and with the test-only correction already reported. `coord.py head-sha` passed before and after the merge, and the squash carries a `Changelog-Performance` trailer. This change ledger-rows the claim and marks it done.
**What's next:** it ships in 0.5.29. `surface.tsv` row D is left alone, because it prices the Rust reader's delivery rather than Python's (as the build delta records). An i9 measurement of the copier count is optional follow-up evidence, not a release gate. `readall()`/`open().read()` stay at one copier, because `Reader` does not keep its thread count; carrying it there is a distinct, unmeasured extension.
**Utility:** 2
