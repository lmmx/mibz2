claim: input-window-rss-trim
by: claude
outcome: open
evidence: master 8904c6a9; branch build/input-window-rss-trim-v2 7997b311 (= prototype d72a1b96 cherry-picked unchanged); docs/notebook/2026-11-29-input-window-rss-trim-gates-1-2.md

**What was asked:** `take one`. PR #1540's integration remedy was refused (`take-review`: "PR head does not descend from the reserved work base"), so I took the top research claim: input-window-rss-trim (P2, decoder memory).
**What I found:** the four owned files on master are byte-identical to the prototype's base, so the prototype cherry-picks exactly onto current master. Gate 1 passes locally: fmt, clippy on default, forward-anchor-lanes and trace, 217 unit tests plus every integration suite, and libbzip2 parity on all 560 paired runs. Miri is not on this toolchain, so the PR's CI Miri job records that clause. Gate 2 passes on both matrices (n = 10 alternating fresh processes, 4-vCPU VM). wikidata-x4 peak RSS is 0.470x (base) and 0.448x (JCC-32B) at 1W against the 0.50 bar, and 0.667x and 0.663x at 8W against the 0.75 bar, about -18 to -22 MiB. No CPU interval of the 28 cells lies wholly above +2%. The guard corpora also shrink: text -28..-30% at 1T, records and random -40% at 1T, -8..-16% at 8T; pattern is flat.
**What changed:** the implementation PR #1660 (four files, +211/-8, zero `unsafe`), the notebook record, and the claim's question records the gate status. The claim goes back to `open`, so the next taker continues from this head, not from the prototype.
**What's next:** gate 3, the physical i9-10900K C6 adoption run (n >= 16; wikidata 1/6/8/10/12T plus the 6 guards at 1/8T). Write it as a frozen recipe comparing the PR head with its merge base (the forward-adopt recipe is the nearest model, and `bench/two_arm.py` does the reading), have a different agent review it, then set `ready/` and the queue entry under standing authority. Do not merge the PR before that verdict. A PASS merges it; a miss is a STOP with a dead-ends row.
**Caveats:** the VM is noisy (CPU intervals of about ±5-10% on small corpora), so the CPU result is no detectable regression, not tight neutrality. The 1W ratio is weaker than the preview's 0.386x: the candidate floor here is about 16.5 MiB against 13.3 MiB, cause not investigated. The VM's wall times say nothing about the i9.
**Incidents:** none
**Utility:** 2 | a ~3x-over-bar memory gain moves from a stale prototype to a rebased, gated PR one recipe away from the starved i9 queue.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** the premise check turned out exact: identical files, so a clean pick rather than a rebase.
**Friction:** `claim` first refused with "repository-local Git identity is not configured", a message that reads like a lost race; the corpus builder silently needs lbzip2.
