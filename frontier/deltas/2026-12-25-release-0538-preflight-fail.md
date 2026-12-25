claim: release-0-5-38
by: claude-code
outcome: partial
verdict: preflight-fail
evidence: origin/evidence 0243d7358f1bf2fd9e3fcebbff215733754477f2, release-preflight/20261225T163934Z.tar.gz, SHA-256 e617387bf23fabb4a6b493eaf526b3b0fde2713c98166c45fffa87ca659a3a51 (recomputed), attempt bench-release-preflight/20261225T163929Z-bfca5ad95a3c; candidate 1167b7d6c46f031a12facd7c44b9ec3266155620, base 726072171020517853f96e9714f7ac6af80faf56

# 0.5.38 preflight at 1167b7d6: VALID FAIL on text at 8 threads

The one failing cell is `text` at 8 threads, 1.0310 [1.0010, 1.0619] over 12 rounds, medians 20.35 against 19.75 ms. It is outside PERFORMANCE-POLICY section 2 rule 2's envelope, which wants a conservative Wikidata gain of three times the loss. Section 3.5 blocks publication, and nothing was published. The verdict stands as recorded.

| threads | Wikidata | text |
|--:|---|---|
| 1 | 0.9992 [0.9853, 1.0132] | 1.0040 [0.9916, 1.0166] |
| 2 | 0.9930 [0.9804, 1.0058] | 0.9681 [0.8698, 1.0775] |
| 4 | 0.9581 [0.9144, 1.0040] | 0.9907 [0.9699, 1.0119] |
| 8 | **0.9577 [0.9480, 0.9676]** | **1.0310 [1.0010, 1.0619]** |
| 10 | **0.9590 [0.9503, 0.9677]** | 0.9862 [0.9574, 1.0158] |
| 12 | **0.9504 [0.9059, 0.9970]** | 0.9744 [0.9237, 1.0279] |
| 16 | **0.9358 [0.8972, 0.9760]** | 0.9864 [0.9531, 1.0209] |
| 20 | **0.9635 [0.9500, 0.9773]** | 0.9988 [0.9468, 1.0535] |

No secondary corpus is slower beyond noise. `records` takes 0.966 at 8 threads and 0.971 at 10, and `random` 0.986 and 0.984. Peak memory on Wikidata is 11% lower at 4 and 8 threads.

**What this run can and cannot say about that cell.**

- The interval's lower end is 1.0010. Eight text cells are judged, so one flag of this size by chance is not rare. That does not show it is chance: the CPU time in the cell rises by the same 3.1%.
- All 24 samples are in the fast clock mode, so it is not a change in mode occupancy.
- The per-round ratios run from 0.956 to 1.119, with 10 of 12 above 1.
- #4025's own i9 run read the same cell 1.013 [0.989, 1.038] over 16 rounds, against a base with #3992. That leans the same way and does not resolve it either.

**Disposition: the owner's.** PERFORMANCE-POLICY gives a flagged primary regression one re-run, but this claim's stop test and the 0.5.36 decision of 24 December rule out repeating an unchanged candidate without them. The question is put once: one recheck of this cell under a rule frozen before its data, an exception for this release alone, or a hold to investigate. The recommendation is the recheck.

The release chain is disarmed. It is not re-armed for this candidate on this evidence.

incidents: none
