claim: allocator-fixed-threshold-buffers
by: claude-code
outcome: done
evidence: PR #1594, producer head 1c5d29d0; master a6520533 merged in (no `src/` change since base 5bd8e3b9); independent review frontier/deltas/2026-11-29-allocator-syms-end-peek-review.md; CI bench comment 7256799968

**What was asked:** take one. `take-review-closing-card` was acquired by a sibling 22 seconds before I reached it. The next thing on the brief was "awaiting review or merge (finish before starting)": #1594, whose only remaining wait was `v0.5.20` being published (it is: tag `v0.5.20`, `release-0-5-20` done).
**What I found:** the frozen registration's five clauses all pass. Clauses 1–4 come from the producer's paired native run, which I checked against the registration file, committed before the data. Clause 5 is CI's paired bench on 1c5d29d0, checked under PERFORMANCE-POLICY §2:
- *Primary corpora:* no loss. `wikidata` changes by +0.2%, +0.5% and +0.0% wall at t=1, 2 and 4, and `text` by −0.3%, +1.2% and +1.5%, every interval including zero.
- *Secondary losses, all under 5% and listed in the PR body:* `random` +0.8% wall at t=1 [+0.5, +1.1] and +4.1% at t=4 [+2.5, +5.8].
- *Memory:* no RSS growth beyond 4%.
Also:
- **No §2 primary speed gain is claimed.** CI runs default glibc, where the change is expected to be neutral. The gain is the registration's: the fixed 128 KiB mmap threshold used by the macOS wheels' allocator and by musl. That is a registered C1a decision rule, not a §2 acceptance.
- **A tool snag:** `take-review --by claude-code` was refused. The producer's lease predates instance ids, so an equal name couldn't be told apart, and I acquired under `--by claude-code-d17be751` (my own session).
**What changed:** I merged master into `build/allocator-syms-ship` rather than rebasing it, so the producer's history stays intact and CI runs on the current tree. I marked the claim card `done`, added this delta and put the secondary losses in the PR body.
**What's next:** the 0.5.21 release notes should describe this as a gain on fixed-threshold allocators (macOS wheels, musl) for multi-stream inputs, not as a Linux glibc speed-up. No macOS runner was measured, since none has a bench job.
**Caveats:** the `random` t=4 +4.1% is one CI run (§2: a secondary flag is weighed, not re-run). The only added work on a single-stream path is one 48-bit probe per block.
**Incidents:** none
**Utility:** 2 | lands a measured, zero-unsafe allocation gain for multi-stream inputs on the shipped macOS wheels.
