claim: decoder-composition--sibling-span-tags
by: claude-code
outcome: done
evidence: research/composition-probes/sibling-span-tags/ (PLAN.md frozen and pushed before any count, LOG.md, lean/Lockstep.lean, results/), one row in frontier/dead-ends.tsv

**What was asked:** find a genuinely different exact way to invert from the run structure, with less information built before text is emitted and a short, predictable traversal. I chose an online constructor: the tour builds exact copy records for its lockstep siblings itself.
**What I found:** STOP at the frozen screen. The construction is exact on 233 of 233 Wikidata Open blocks. Lean proves the lockstep invariant with no sorry. It reaches further than #4010's twins: twelve lanes leave 70.1% of link reads and 67.6% of spellings (twins 76.0% and 74.4%), worth 35.5 ms on `10t_direct` by #4010's copy pricing (twins 28.2). Its bookkeeping costs 3.38 times the plain chase, projecting 71.0 ms against 24.9 ms allowed. A diagnostic run after the verdict puts the bare branch-free interval update alone at 2.0 times. The plain chase is issue-bound at about 12 instructions a visit, so per-visit state costs about a chase step, while a copy saves at most about 0.8.
**What changed:** a research directory and one STOP row. No `src/`, queue or release change.
**What's next:** with twin copies (3.21 times) and Open^2 (it loses even with a free constructor), this closes lockstep siblings on Open's tour unless finding a copy costs nothing at chased visits. That needs the first-reached rank and lockstep length of each group before the tour, and both depend on tour order.
**Caveats:** times are from a 4-vCPU VM with safe-Rust kernels in #4010's harness, not the i9 or production. Span fields use link bits that production may not have free. The implementation was rewritten once before the full screen, and that development reading is logged.
**Incidents:** none
**Utility:** 1 | closes the cheapest remaining form of tour-time lockstep copying, and measures the per-visit state price that any similar scheme must beat.
