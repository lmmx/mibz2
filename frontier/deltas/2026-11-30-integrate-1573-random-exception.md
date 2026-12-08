claim: none
by: claude-code
outcome: done
evidence: PR #1573 (author head 62368835, merged with master 2026-11-30); independent review frontier/deltas/2026-11-29-review-1573-random-exception.md; frontier/claims/rle1-raw-unrle-adopt.toml (done, #1703); frontier/claims/rle1-2load-split-arms.toml (done)

**What was asked:** take one. The release, the #1704 repair and both consolidation candidates were each held by a live peer. #1573, an owner-directed change to PERFORMANCE-POLICY §2 rule 3, had its required independent read (29 November) but no integrator, and had gone conflicted.
**What I found:** the policy half is unchanged and its review approves it. The frontier half has been overtaken twice. The discriminator claim it reopened to `idea` is `done` on master, and its placebo attributed the `random` loss to the kernels. The production admission claim it opened (`rle1-2load-policy-admission`) is superseded. `rle1-2load-split-arms` ran the per-kernel arms and is `done`. #1703 shipped the raw-AVX2 unrle alone under the *existing* bar (ACCEPT on every clause, no exception used) and deleted the two-load `find_runs` arm. A new open claim on `src/rle.rs` would duplicate finished work.
**What changed:** `master` was merged into the PR branch (no history rewrite). The PR now keeps only the `decisions.md` entry (verbatim) and the §2 rule 3 bullet with its history note, with the reviewer's nit applied: "(point estimate, wall time)", so 6% cannot be read as an interval bound. Master's `rle1-2load-random-discriminator.toml` is kept, and `rle1-2load-policy-admission.toml` is dropped. No performance input changes, so the v0.5.22 candidate pin is unaffected (a metadata-only merge, RELEASING §2a).
**What's next:** the exception applies prospectively to any later paired bench. The decisions.md entry's sentence about separately assessing the preserved RLE1 implementation is history: #1703 and split-arms discharged it.
**Caveats:** like the reviewer, I cannot verify the owner conversation from git. I take the verbatim quote as relayed.
**Incidents:** none
**Utility:** 2 | lands a standing owner decision on master's acceptance rule that had been stranded for a day, without reopening finished RLE1 work.
