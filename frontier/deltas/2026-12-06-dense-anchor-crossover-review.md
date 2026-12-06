claim: dense-anchor-crossover
by: claude-code
outcome: partial
evidence: #2428; docs/journal/2026-12-03-dense-anchor-crossover.md; receipts/bench-composition-transfer/20261203T010738Z-e62385d9fad3

**What was asked:** independent review and integration of #2428, then the exact ready pin and queue entry so the workstation has the architecture crossover to run (owner's 6 December replenishment preference).
**What I found:** the driver, scorer and grid are sound: 118 cells (Wikidata/text at 1-8/10/12T, five guards at 1-8T, pinned through 10T), complete-pair rejection, every credible loss reported, plan records untimed. Two mechanical defects: the queue's `args=` column splits on commas and so could not pass `bench-crossover`'s THREADS list, and in default mode a noisy research guard cell would have failed §5a's release recalibration.
**What changed:** merged master; added the argument-free recipe `bench-dense-anchor-crossover` (own bundle directory, outcome copied to the bundle root); the default `bench-crossover` reports the panel without gating on it; registration gains a dated pre-data review-corrections section; the queue row (`expect=20m`) follows in a queue-only change once `bench/workstation-queue.txt`'s live striated hold (zero-handover-i9-transfer) is released, under ordinary queue ownership.
**Validation:** scorer tests 9/9; `just --list` parses both recipes; crossover smoke at 1/2T on the pinned 1.99.1 toolchain (see PR); exact-head CI before merge.
**What's next:** after merge, add the queue row under queue ownership, dispatch `run-signal.yml` ready for `bench-dense-anchor-crossover` at the merge commit, verify with `git ls-remote --tags`, then read the returned bundle at its evidence commit and disposition the curve under the registration. Ports and adoption remain separate gated work.
**Caveats:** diagnostic only; shared-process RSS, streaming and malformed-input contracts remain outside it.
**Utility:** 3 | turns a stranded prepared panel into runnable physical supply.
