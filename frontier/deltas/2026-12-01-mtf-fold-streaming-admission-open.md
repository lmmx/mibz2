claim: mtf-fold-streaming-admission
by: codex
outcome: done
evidence: master 3e4ad10e; preserved prototype 16f37aa2596273911d02219ad9d8da6da78c8fb8; promotion d025effb (#1775); release completion frontier/deltas/2026-12-01-release-0-5-23-complete.md; release classification ad254999 (#2023); frontier/claims/mtf-fold-run.toml

**What was asked:** Reassess the deferred fold rescue against its recorded admission conditions and preserved implementation.
**What I found:** All three admission prerequisites now hold: bounded forward lanes are default, 0.5.23 and its post-release readback are complete, and 10 claims are open against the limit of 12. The just-corrected release-due signal concerned research-only replay, not a release candidate in validation.
**Composition:** On full history, `git merge-tree --write-tree 3e4ad10e 16f37aa2` has one `Justfile` import conflict and none across the eight changed source files (temporary result tree `6c4bea0b89f98c27bc156d927aa3e1f07b5e41fc`). No build or timing was run. `default-a5a6a-fast-build` remains at idea; the eventual OFF arm must still be the then-shipped default.
**Ownership gap:** The preserved candidate changes four more striated files than the card listed: `Justfile`, `.just/mtf-fold-i9.just`, `bench/mtf_fold_i9.py`, and `bench/test_mtf_fold_i9.py`. The inherited diagnostic/run obligation also needs `.just/bench.just` to freeze its two-second settle and `bench/workstation-queue.txt` to publish a qualified run. Added these exact paths; the consolidation lease owns none of them.
**Decision:** Admit the existing bounded rescue to `open`, with its original stop test unchanged. Keep the former STOP, same-binary local guards, diagnostic K1–K4/VOID rules and subsequent independent C6 review intact. This is not an implementation, adoption or ready-tag approval.
**What's next:** Merge this admission after checking current capacity. Then an ordinary claimant can acquire once overlapping source ownership is free, rebase the preserved prototype, resolve both recipe imports, and run the frozen route census before timings. `low-thread-open-unification` currently owns overlapping source paths and is not preempted.
**Validation:** Parsed comparison confirms only status, owned paths and the dated question note change; `stop_test`, `done_when`, priority and all other fields are identical. `frontier.py check` and `git diff --check` pass.
**Handoff:** The trunk card is still `idea`; the producer's consolidation lease cannot satisfy `verify` before this admission merges. Use the existing independent exact-head `take-review` path after this lease is released, as documented in `2026-11-30-verify-consolidation-integration.md`; the PR/continuation carries the exact pin.
**Caveats:** Old CPU figures establish a plausible worker-side opportunity, not a current paid gain. No new decoder price, experimental verdict, route claim or release requirement is inferred from this source audit.
**Incidents:** none
**Utility:** 2 | restores a bounded core-decoder rescue to ordinary acquisition after its blockers cleared, with ownership covering its preserved recipe and inherited run work.
