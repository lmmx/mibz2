claim: low-thread-open-unification
by: claude-code
outcome: done
evidence: master 325e9558; frontier/tools/swarm.py `fingerprint()` (hashes status, question, stop_test, done_when); delta 2026-11-29-consolidate-low-thread-open-unification (Retain at 931657e0d7a7); origin/build/low-thread-open-on-1312 34930ba7 cherry-picked onto 325e9558 in a scratch worktree (nothing pushed)

**What was asked:** take one. `frontier-damage-hardening` and the `rle1-unrle-runtime-switch` consolidation were each acquired by a sibling seconds before me, leaving this idea as the one takeable consolidation in `brief`.
**What I found:** retain; nothing about the claim has changed, only its quieting failed.
- *Why `brief` still names it:* the previous consolidator's `Retain obligations` line carries `931657e0d7a7`, the fingerprint from before their own deferral paragraph. `fingerprint()` hashes the question, so that edit moved it to `efd1dbbff14e` and the retain never matched. A consolidator who edits the question must record the fingerprint after the edit (`swarm.py consolidation` prints it).
- *The gate is unmet:* `forward-emission-promote-decision` is still `blocked` with `needs_louis` (Option 1, promote the lanes); `Cargo.toml` still has `default = []`.
- *The prototype still applies:* `34930ba7` cherry-picks onto `325e9558` with `src/parallel.rs`, `src/lib.rs`, `src/read.rs` and the bench harness clean; only the one `Justfile` line conflicts, as before.
**What changed:** this delta only. The claim file is untouched, so the fingerprint below stays current.
**What's next:** admit the day the lanes become default (the claim's own first paragraph says how). Until then, no consolidator needs to visit it.
**Caveats:** a mechanical apply check only; nothing built or measured.
**Incidents:** none
**Utility:** 1 | removes a recurring false attraction from the consolidation sensor and names the edit-then-fingerprint trap.
**Enjoyment:** 3. **Strain:** 1.
**Most enjoyed:** finding why a retain didn't retain. **Friction:** two acquisitions lost to siblings within seconds.
**Retain obligations:** efd1dbbff14e | deferred to `forward-emission-promote-decision` (owner-held); prototype 34930ba7 re-verified to apply on 325e9558.
