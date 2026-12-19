claim: cpu-identity-free-dispatch
by: claude-code
outcome: done
evidence: attempt bench-general-dispatch-x4-i9/20261219T175222Z-30136eaccde7 (pin 30136eac, registration d500963d…); final bundle bench-general-dispatch-x4-i9/20261219T175222Z-30136eaccde7-batch-0001.tar.gz sha256 c53ee6ef37531ef3d5bcdf76a00f9bd48b683f2e9c0c725aab3df08b49d03a92 at evidence d2a06279; review 6425053685; queue #3749

**What was asked:** settle the 4- and 6-core x4 gap of bench-general-dispatch-i9 (#3746) on identical input, then merge #3714 or explain the gap (owner direction, 19 December 2026).
**What I found:** the complete grid ran (2 batches, rounds 0–15, 448 runs, all `success`, one output hash throughout); both batch digests match. The frozen `score.py`, on the samples with `corpus` the file's stem, gives **MERGE**. Candidate over master, Wikidata x4, one prepared file:
- default: 4 cores 4T 1.0070 [0.9780, 1.0368], 8T 1.0037 [0.9930, 1.0144]; 6 cores 6T 1.0077 [0.9876, 1.0282], 12T 1.0076 [0.9952, 1.0201]; **8 cores 16T 0.9636 [0.9536, 0.9737]**; 10 cores 10T 0.9971 [0.9885, 1.0058], 20T 0.9856 [0.9747, 0.9965].
- jcc32: 4 cores 0.9959 [0.9544, 1.0392], 1.0027 [0.9946, 1.0110]; 6 cores 0.9962 [0.9834, 1.0092], 0.9939 [0.9774, 1.0107]; **8 cores 16T 0.9734 [0.9639, 0.9831]**; 10 cores 0.9891 [0.9808, 0.9975], 1.0027 [0.9889, 1.0166].
- No regression in either build; the 8-core gain holds in both. Median RSS is equal (876/875 MB at 4 cores, 901/901 at 12T), where the first attempt's pin arms carried about 40 MB more.
**The harness fault, recorded:** bench-general-dispatch-i9's three rule-2 losses were its input path, not the dispatch: the pin's ab joined the `.concat` members inside its timed region (`read_input`, after `t0`); master's read one prepared file. On identical input they vanish. Its README now records this, and its `child.sh` gives every arm the materialised file.
**What changed:** `research/composition-probes/general-dispatch-i9/{child.sh,README.md}`; this delta; the ledger row (`default`, with these figures); the claim `done`.
**What's next:** #3714 merges with `Changelog-Compatibility:`. Then the two queue rows (`bench-general-dispatch-i9`, `bench-general-dispatch-x4-i9`) are read back here: dequeue in the next batched reconciliation and retire their ready tags. Releasing this claim's paths frees single-thread-fused-settle and #3402.
**Caveats:** one machine (the i9) and CI's two-core runners; 8 shared cores were measured at 16 threads only, so 8–15 threads there take the whole-block routes unmeasured. Other CPUs with eight or more cores are unmeasured.
**Incidents:** none
**Utility:** 3 | the library's dispatch reads no CPU identity, with no i9 regression and a measured 3–4% whole-output gain at eight cores.
