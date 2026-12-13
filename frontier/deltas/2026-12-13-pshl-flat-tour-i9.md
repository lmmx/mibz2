claim: decoder-composition--pshl-flat-tour-i9
by: claude-code
outcome: partial
evidence: [record](../../research/composition-probes/pshl-flat-tour-i9/README.md), [screen](../../research/composition-probes/pshl-flat-tour-i9/results/screen1_outcome.txt)

The Flat/Tour campaigns (#3194, #3199–#3204) each won on the VM against their own control, in different harnesses, and each asked for the same physical test inside the whole-block pool. Their mechanisms overlap, so I put them in one harness instead of adding their percentages: one driver, one `src/` (master 61de4015), one codegen, each campaign's own patcher applied unchanged, and the stock pool (PSHL on today's decoder) as the common baseline.

On a 4-vCPU cloud screen (pool, 3 workers, Wikidata ×4, 5 paired rounds), every arm is exact. That covers 54/54 libbzip2 decodes, and 48/48 damaged-input replies identical to stock, half of them reaching inversion and failing on block CRC. `G32`, `OSF` and `SLF` lead at 0.889–0.902× stock and are not separated from each other (`G32`/`OSF` 0.989 [0.957, 1.022]). `OSF` (#3200) is the only one that lowers peak RSS (0.975×). `CF` alone gives 0.973×. `QT` (#3204) shows no pool gain (1.015×, 1.129× `OSF`) and is not a physical arm.

Registered the atomic i9 diagnostic `bench-pshl-flat-tour-i9` with a frozen rule. Paid wins need wall below stock with CPU, peak RSS, IMC bytes, 4/20-thread scaling and four guards all held. Overlapping winners are compared only with the leader. The queue card `pshl-flat-tour-i9-queue` stays at `idea` because open claims are at the cap.

**Next:** obtain an independent exact-head review, admit the queue card when a slot opens, set the ready tag, then read the bundle back with `physical.py score`.

Utility: 3 | Replaces seven incommensurable VM claims with one direct comparison and a bounded physical test against the strongest paid comparator.
