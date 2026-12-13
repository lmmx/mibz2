claim: decoder-composition--quantum-tag-shared-pool-tour
by: claude-code
outcome: done
evidence: [addendum](../../research/composition-probes/quantum-tag-shared-pool-tour/README.md#addendum-13-december-recovery-of-pr-3204-the-kernel-contract-repaired), [contract.py](../../research/composition-probes/quantum-tag-shared-pool-tour/contract.py), [findings](../../research/composition-probes/quantum-tag-shared-pool-tour/findings.tsv)

Recovered PR #3204 after its producer released the hold with the PR open, and resolved the internal-contract failures it disclosed. Six of its 11 failing `open::` tests were a real contract break: on a Flat arena overflow the QuantumTag kernel returned `None` for a block that had passed its cap, which callers read as "past cap" (`expect("no cap")`). End to end `OpenCells` fell back to `Cells::invert`, a path none of the recorded streams ever reached. `contract.py` rebuilds such a block inside the kernel with the stock induction and stock walks: 41/11 becomes 47/5, and 52/0 on both `QT_FlatComp` and `QT_SelfDesc15` once four white-box assertions about the stock dictionary's shape are gated, with every byte-exactness assertion kept. `test_edge` (11 valid streams on three routes, 45 malformed) passes on the repaired build. The frozen verdicts and timings stand; Wikidata x4 never overflows, so the repaired arm executes as measured there.

**Next:** a `QT_FlatComp` arm in the physical PSHL comparison (the live `pshl-flat-tour-i9` and `flat-tour-pshl-transfer` investigations) should be built with `patch_stock_fallback`; a production port must restate the white-box statistics for the new representation rather than drop them.

Utility: 2 | Turns a disclosed contract break into an exact, tested in-kernel fallback, so the remaining Flat/Tour candidate can enter the physical comparison contract-clean.
