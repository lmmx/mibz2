claim: decoder-composition--call-scratch-acquisition
by: claude-code
outcome: partial
evidence: 12e56299 (source), research/composition-probes/call-scratch-acquisition/ (protocol, rows, i9 registration)

**What was asked:** take one, preferring work that a fresh `decode_parallel` still pays.
**What I found:** beside its output, a fresh call touches 47 MB of its own memory on Wikidata x1 at ten workers and 94 MB on 436 distinct blocks. Part of it is never needed: runts spread full-size page tapes over some 40 queue buffers, and construction's work area was zero-filled whole. Removing that takes 27% off the faults beyond the output on x1 and x4, and 12 to 15% on distinct blocks. The first frozen rule, time on x1, is NULL on the VM. A second, on five 1.5 MB files of unseen blocks, is a gain: 0.972 [0.961, 0.985] default, 0.968 [0.957, 0.979] aligned.
**What changed:** `src/placed/contiguous.rs` and `src/open/out_tail_tour/program.rs` (safe Rust) in the pull request, unmerged; the i9 comparison `bench-call-scratch-i9`; the claim `call-scratch-i9-queue`, now dropped.
**What's next:** nothing on this scope. Louis parked #3987 on 24 December unless a revised scope offers a separately justified material gain, so `call-scratch-i9-queue` is dropped and nothing was queued. A revival also has to merge with #3940, which edits `src/placed/contiguous.rs`. The largest item left on distinct blocks is the fallback's 32 MB T-vector, which #3932 and #3934 own.
**Caveats:** no i9 timing. Files of 12 MB and more were unresolved, with A/A cells from 0.951 to 1.083. text and random read slow by 2 to 5%, unresolved.
**Incidents:** none
**Utility:** 1 | a small saving with a registered test; it grows as files shrink.
