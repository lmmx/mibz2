claim: explore--p-fused-constructor
by: claude-code
outcome: partial
evidence: research/composition-probes/p-fused-z-0540/{HANDOFF.md,README.md,patches/,results/,i9/}, bench/cooperative/bench-p-fused-z-0540-i9.json (registration 52dc36b79fcc), base 2791a628, candidate 21ac2c82

# The front-only fused constructor Z is registered for one i9 attempt against 0.5.40

**What was asked:** Louis directed on 29 December 2026 that front-only Z go from research/p-fused-z-0540 at 33ecd268 through its registered recipe, and into 0.5.41 only if the frozen rule passes.
**What changed:** the recipe, plan, scorer and patch are those of 33ecd268, unaltered. This adds the branch's own queue row, which selects the recipe for validation, and this record. The row requests nothing until a separate queue change names the reviewed head. `Cargo.toml` here is also line-wrapped by the repository's formatter, with the same contents as the candidate's; the arms are built from the pinned base and patch, not from this file. `src/` differs from the candidate in one place: two helpers in `out_tail_tour/program.rs` may be unused where the front does not queue ranks. Without that, 0.5.40's own source fails the aarch64 lint, and so did this branch.
**The rule:** one attempt. PASS needs Wikidata x4 faster in both code layouts with the pooled 95% interval below 1, and no guard or memory loss. LOSS goes to Louis. STOP closes Z on 0.5.40 with no retry.
**What's next:** independent review and CI at the exact head, the queue row, then the read-back, whatever it says.
**Caveats:** no physical result yet. Position-composed Y and the b2v9 constructor stay out; `retained.rs` is untouched.
**Incidents:** none
