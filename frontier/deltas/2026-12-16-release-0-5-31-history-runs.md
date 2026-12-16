claim: release-0-5-31
by: claude
outcome: partial
verdict: runs-recorded
evidence: release-scaling/run-20261216T094200Z (sha256 690692034d475fe5c0d456aeb3717e7081b4f7d6d6cee9af88c9fe53ee2c8331, evidence 69fe1924), release-scaling/decode-parallel-20261216T095329Z (sha256 148f9c1b2bac0214a3736087c6a83e6f3264dd060f5f4055541881dbbf3310ba, evidence 84af2157), release-scaling/in-memory-20261216T050543Z (sha256 693bf622023e70d5a1303b23c19863979923008e98d6ee8426fea0f84c4ab001, evidence 7dea8540)

# 0.5.31 post-release runs, and the signal-pin defect

**Why they were late.** The scaling and decode-parallel ready tags were set at the tag commit `020a96d397ab`, whose queue still carried the 0.5.29 and 0.5.28 rows (the 0.5.31 rows merged in #3550 afterwards). `bench/ab_recipe_ci.py` `refusal()` admits a parameterised recipe only for the rows its pin carries, so the workstation refused both at that pin and nothing started for four hours. Verified locally: at `020a96d3` both are refused ("queue arguments v0.5.31,py-0.5.30 that no validated queue row carries"); at `2a30b96a` (the #3550 merge) both are admitted with the real check runs. In-memory was unaffected (no parameterised validator; its bundle records release 0.5.31). Both were re-signalled at `2a30b96a` with the `refs=` pins unchanged (v0.5.31 at `020a96d3`, py-0.5.30 and v0.5.30 at `93b115bb`) and started at 09:41Z (scaling) and 09:53Z (decode-parallel). The fix for the next release is #3555: `run-signal.yml` now runs `ab_recipe_ci.py signal` before the tag moves, and RELEASING section 5 signals the queue PR's merge commit, not the tag commit.

**Results, 0.5.31 against 0.5.30, i9-10900K, ten paired rounds.**
- Release scaling (streaming reader), Wikidata wall, new over old: 1T 1.008, 2T 0.945 [0.802, 1.114], 4T 1.010, 8T 0.977 [0.950, 1.006], 10T 1.001 [0.993, 1.009], 12T 1.006, 16T 0.985, 20T 1.023. Every interval includes one: no clear change, as expected for a release that changes only `decode_parallel` at one cell.
- Whole-output `decode_parallel` (`mibz2-whole`), single Wikidata corpus (210 MB output), old over new wall: 1T 0.979, 4T 1.025 [1.012, 1.039], 8T 0.986, 10T 0.996 [0.971, 1.023], 12T 0.993, 16T 1.008, 20T 1.003; CPU old over new 1.063 at 12T and 1.085 at 20T, peak RSS 267 against 249 MB at 12T. Same bytes everywhere. No gain at 10T on this corpus: its interval includes one.
- In-memory (recorded in #3552): no wall change on x4 at ten threads.

**What this means for the claim.** Neither History run includes Wikidata x4, and the single-corpus 10T cell shows no change, so the shipped release's x4 gain still rests on the physical screen of the same placement code (API 0.9357, wall 0.9673, 184.06 to 172.30 ms) and not on a release-level x4 comparison. The preflight's regular-corpus wall gain was 1.4% at 8T and 10T (intervals below one); this decode-parallel run does not reproduce it. The 0.5.31 gain on the regular corpus is therefore small to absent and the x4 gain is the release's evidence. A release-level x4 comparison of 0.5.31 against 0.5.30 is the first continuation: queue `bench-release-decode-parallel` with an x4 corpus or a dedicated recipe, at a queue-row merge pin.

The `needs_louis` on the release card is cleared: the cause was the signal pin, not the runner.
