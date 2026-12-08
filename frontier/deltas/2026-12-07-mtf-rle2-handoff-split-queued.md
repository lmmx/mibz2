claim: decoder-composition--mtf-rle2-handoff-split
by: claude-code
outcome: partial
evidence: ready/bench-mtf-rle2-handoff-split at c82a03f29ece996120df49a8784b1789ff8ae359 (run-signal.yml dispatch, 7 December 02:12Z); research PR #2681 for Test and Miri at that pin

**What was asked:** lead 6a's owner instruction: ready-tag the frozen i9 recipe as soon as it is registered and queued, without waiting for CI, so the result is in by morning.
**What I found:** nothing timed yet. The ready tag landed at the registering pin after the exactness tests, Miri on both kernels, the VM smoke and the scorer tests passed locally.
**What changed:** the queue row for bench-mtf-rle2-handoff-split (expect=12m) and the waiver recorded in lead 6a.
**What's next:** read the bundle back with the frozen scorer; confirm Test and Miri at c82a03f2 on #2681 (the run is void if either fails there).
**Caveats:** CI on the pin was not waited for, by the owner's instruction.
