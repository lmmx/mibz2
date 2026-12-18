claim: python-decompress-shrink-behind
by: claude-code
outcome: partial
evidence: docs/notebook/2026-12-15-python-handover-parallel-fill/ (section C); src/handover.rs; src/python.rs

**What was asked:** carry the parallel fill of #3394's handover into production, under the narrowed rule fixed in #3398.
**What I found:** I rebased onto merged master bb6d710c, which includes #3394. The narrowed rule **passes** on the VM. For Wikidata `decompress`, wall at t4 fell from 314.9 to 254.8 ms (0.799 [0.766, 0.848]) and at t2 by 7% (0.926). At t1 it is unchanged at 0.990. Peak RSS is unchanged (≤ 1.006) and CPU is +2%. The 1 MiB input is unchanged.
**What changed:** `handover::move_back_first` takes `piece` and `copiers`, and splits each step among scoped copiers; the last piece is written by the calling thread. `bytes_from_vec` takes `copiers`. `decompress` passes its `threads`, capped at 4. `readall` passes 1, which is unchanged. The step becomes `4 MiB × copiers`. A new Miri test, `miri_move_back_first_with_copiers`, sweeps lengths, steps, pieces and copier counts from uninitialised memory.
**What's next:** an independent B5 review of the copier change, then an exact-head merge and inclusion in 0.5.29. 0.5.28 is pinned at 2a34e816.
**Caveats:** these are VM figures and make no i9 claim. `readall()`/`open().read()` stay at one copier, because `Reader` does not keep its thread count. `surface.tsv` row D is left alone: that row prices the Rust reader's delivery, not Python's.
**Utility:** 2
