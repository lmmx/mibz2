claim: v6-in-context
by: claude-code
outcome: partial
evidence: elimination-chain-i9/run-20261219T144021Z.tar.gz on origin/evidence (sha256 4ea3dc59…); VM records in research/explorations/v6-in-context/{readback,vm}/; recipe bench-v6-in-context-i9 on PR #3747

**What was asked:** owner direction, 19 December 2026. V6 (#3724) must not be discarded for missing a 2% bar: find out whether its gain is real, why it shrank from loop to whole decode, and what sets the pace. Then build and test a composite of the current keepers, and put the merge decision in `needs_louis`. V6's disposition is **parked: composable candidate**. The frozen STOP of `bench-elimination-chain-i9` stands, and the owner directed that V6 not be added to `frontier/dead-ends.tsv`.

**What I found:**
- **Readback.** Neither 1T interval of run-20261219T144021Z excludes zero: default 0.9939 [0.9842, 1.0036], jcc32 0.9981 [0.9927, 1.0035]. perf stat cycles do fall, by 0.26% [0.06, 0.45] and 0.52% [0.28, 0.76].
- **Diagnosis** (VM stage brackets, split into the elimination loop and its arena's construction):
  - the loop's cut survives in context, at −22%;
  - V6's `node()` `fill(0)` compiles to a libc `memset` call per node (1,803,440 a decode), and with the new construction asserts it adds +62% to construction, cancelling 85% of the saving;
  - no other stage moves, and the time share (9.6%) matches the instruction share.

  So neither (1) nor (2) holds. It is the harness boundary, nearest (3): the kernel bench timed the loop, and the port's cost lay outside it.
- **Rescue.** V6b, with direct stores and the same invariant, keeps the loop gain at about a third of V6's construction cost: VM paired wall 0.970 [0.951, 0.991].
- **Composite.** Neither single-thread-fused-settle nor any production port of P6/T5 exists, so the composite is V6b plus a research port of T5 into `out_tail_tour`. On the VM the elimination gains add. T5's spelling gain vanishes in the composite only because its hot kernel lands at a different offset mod 64: the code is identical, and in jcc32 both spell alike.

**What changed:**
- `research/explorations/v6-in-context/`: the frozen rule, arms (v6, v6b, t5, v6b_t5, and the v6c ceiling), the recipe `bench-v6-in-context-i9` (about 180 min), the scorers, the readback and the VM records.
- `docs/journal/2026-12-19-v6-in-context.md`.
- A flag at the top of `research/explorations/i9-kernel-bench/README.md`: a copied-loop result is an upper bound until the port's construction and caller changes are timed with it.
- `needs_louis` on the claim, holding the provisional merge decision: V6b over V6, pending the i9 run.
- `elimination-in-situ-cost` (an idea claim #3724 added at 16:25, asking this claim's question) is marked dropped as covered here.

**What's next:**
- An independent review (6425053739, instance 68f0291da99cabaa) found #3747's head 65c6354c FIT TO QUEUE.
- The queue row `bench-v6-in-context-i9 claude/determined-turing-y6c1ve expect=180m pin=65c6354c…` lands with this PR, and `run-signal.yml` `signal=ready` follows at 65c6354c. **Do not rewrite branch `claude/determined-turing-y6c1ve` before the run:** the runner needs the pin on it.
- When the bundle returns, read back the verdict, the explanation terms, `layout.tsv` and the additivity into the journal, and update `needs_louis` with the i9 intervals.

**Caveats:** all timing here is VM and indicative. T5 is not B5-reviewed and is not a merge candidate here; its production form belongs to `hot-loop-chain-spelling-production`. V6b changes code that #3741's B5 argument relies on (invariant I), so merging it needs a B5 re-check of that delta.
**Incidents:** #3724 merged a `dead-ends.tsv` row for V6 at 16:25, after this direction was recorded in #3744 but probably without its producer seeing it. The file is append-only, so the row stands until Louis decides (in `needs_louis`). the claim's first mechanism collided with `elimination-chain-production` (fixed in #3745). An amendment to the frozen `stop_test`'s RSS wording was refused by C2 and reverted, so the scorer keeps the frozen median form.
