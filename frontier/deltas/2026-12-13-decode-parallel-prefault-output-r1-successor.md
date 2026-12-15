claim: decode-parallel-prefault-output
by: claude-code
outcome: partial
evidence: PR #3247 (successor to #2902 at 965262f2); candidate 874aca16ee51b605f5e83d7f9e3bfc063f6eca1b; hold/decode-parallel-prefault-output (released, terminal closed-unmerged for #2837); PR #3220; incident note in frontier/deltas/2026-12-13-sensed-remedy-stranded-integration.md

**What was asked:** `take one`, preferring stranded, independently reviewed physical decoder experiments. Rescue r1 of the whole-output first-touch helper had sat registered and unqueued since 8 December.
**What I found:** two obstructions, both administrative. (1) `take-review --pr 2902` refused with "reserved for a different PR". The released integration lease records `terminal = "closed-unmerged"` for #2837. #3220 fixes exactly that case: I reviewed it independently at 91781407, the suites pass merged onto master (471 passed), and mutation checks catch both new rules. But it can't be integrated, because the stranded `sensed-remedy-single-acquisition` integration lease (owner request #3244) overlaps `pressure_relief.py`. `claim` and `claim --consolidate` refused while #2902 was pending. (2) r1's frozen pin could never be green. CI's `rust` job failed at `cargo fmt --check` on r1's own test line, and the recipe allows dispatch only at pins whose `src` equals the candidate.
**What changed:** I closed #2902 with a note and claimed the investigation the ordinary way. #3247 carries 965262f2 unchanged, plus master 840f6722 and the rustfmt fix. I amended the r1 candidate pin before any data, from 6a996503 to 874aca16, keeping arms, grid, budgets and rule unchanged (README "Pre-data pin amendment"). Local clippy (all targets and features) is clean, and `whole::` passes 4/4.
**What's next:** an independent exact-head review of the r1 recipe and the amendment. CI green at the head. Then the `ready` signal at the head and a queue-only row (expect=20m), and the bundle read by the frozen rule. Do not merge before PASS.
**Caveats:** r1's decoder is now master 840f6722's. Both arms share it, so the comparison is still assembly-only. The amendment is mine, so I can't review it.
**Incidents:** none
**Utility:** 2 | turns a stranded rescue into a queueable one; the physical question is still unanswered.
