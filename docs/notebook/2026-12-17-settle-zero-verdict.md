# Settle 0 against settle 2 on the i9: not clean; the 2 s pause stays

17 December 2026. The frozen comparison (`docs/journal/2026-12-17-settle-zero-registration.md`, #3631) ran once on the i9-10900K. Attempt `bench-settle-zero/20261217T210321Z-ed65bd987bea` ran from 21:03 to 21:29Z, after 0.5.33's History runs. Its bundle is `settle-zero/run-20261217T210326Z.tar.gz` on `evidence` at dfbf04f3, sha256 `9f727c36…adbe2`, and the digest checks against the receipt. One `ab` and a byte-identical copy (sha256 `295f9e07…`) were built at ed65bd98.

**Outcome: VALID NOT CLEAN.** Settle 2 stays in both families. `bench/settle_policy.json` is unchanged apart from its verdict field. There will be no rerun to chase a result.

**Validity.** All of the following held:
- The two builds were identical.
- Every planned run was present and successful.
- Each corpus produced one output hash.
- The machine was an i9-10900K.
- At settle 0, the gate sampled only before the first run (2 per family) and when more than 3 other tasks were runnable (2 pinned, 3 unpinned). The other 1911 settle-0 runs went back to back.

**Cells.** Of 20 cells, 3 were clean: pinned Wikidata at 4 and 20 threads, and pinned text at 8 threads. In both families every thread count paused in at least one corpus, so the rule pauses everywhere. None of the cells showed a false difference by a wide margin: the one R1 failure, pinned Wikidata at 8 threads, was 0.9937 [0.9877, 0.9998]. What failed was the measurement's quality and the clock:

- **Pair noise and spread (R2, R3).** These were wider at settle 0 in 15 cells, by up to 4x in the unpinned family. Examples of pair SD (settle 0 against settle 2):

  | cell | settle 0 | settle 2 |
  |---|---|---|
  | unpinned Wikidata, 10 threads | 0.181 | 0.075 |
  | unpinned text, 1 thread | 0.211 | 0.060 |
  | unpinned text, 8 threads | 0.271 | 0.071 |

  A release comparison at settle 0 would need several times the rounds for the same interval.
- **Clock (R4) at 1 thread.** Back to back, a 1-thread run gets `cycles_per_ref` 1.326 (all-core turbo, about 4.9 GHz) in every pinned text cell. After a 2 s gap it gets 1.43 (about 5.3 GHz). The same holds for pinned Wikidata at 1 thread (1.399 against 1.433). A narrow run that follows wide ones without a gap does not get the few-active-cores turbo bin. That is consistent with the package still counting recently busy cores as active. It is an inference, not measured here.
- **Clock and wall (R4, R5) on short unpinned runs at 8–20 threads.** On text, where a run is about 20–30 ms, settle 0's median clock fell to 0.66–0.94 against 1.22–1.24. Walls were 1.15–1.59x, with runs down to 0.35. Pinned text at 20 threads did not show this (wall level 0.94).
- **Position.** The reported first-run-against-second term was large at settle 0 in several cells, and not at settle 2. Examples:

  | cell | settle 0 | settle 2 |
  |---|---|---|
  | unpinned text, 8 threads | 0.821 | 0.997 |
  | unpinned Wikidata, 1 thread | 1.077 | 1.005 |

  So carryover across a cell boundary is real without a gap.

**Against the 28 November clock-modes verdict.** That verdict found settle 0 clean at 1 and 6 threads, with one thread count at a time. Here the thread counts interleave within every round (1, 4, 8, 10, 20, as the release recipes run them). That interleaving is where the harm appears: the 1-thread boost bin and the short unpinned runs. The two results do not conflict. The earlier test did not cover transitions.

**What this leaves open.** This is not a finding to act on here; any change needs its own frozen registration. The clean, cheap case may be back to back within a thread count, with a pause where the thread count changes, above all before a narrower run. The settle policy cannot express that today: `settle_at` is per thread count, not per transition. A new design would need its own frozen registration and comparison.
