claim: bootstrap-recovery-admission
by: codex
outcome: done
evidence: master cc2dfab6bc, run 3492b562daa8192a851fe7295b217f7b58566086, frontier/deltas/2026-12-01-pulse-reconnect-drain-recovery-applied.md

**What was asked:** Consolidate the changed premises of the standing bootstrap-recovery implementation.
**What I found:** The motivating pulse is stopped and no longer registered. Read-only `run recover` confirmed two unresolved charges, zero terminal retirements and unknown native headroom. Its administrative closure solved the recruiting-record obstruction; it did not supply missing custody evidence. Current `pulse_recover`, `regulate` and `recovery_supply` do not implement the separate standing bootstrap exception.
**What changed:** Retained the P1 idea and narrowed its question to the missing admission/charge/custody implementation. Linked the applied closure and adjacent ownership/custody claims, and identified the frozen paired hermetic cases as the next step. The historical deadlock remains a fixture; no closed operation is reopened. The stop test, done-when and inactive activation gate are unchanged.
**What's next:** Take the implementation through ordinary admission and ownership, freeze the paired cases against current exact-acquisition behavior, then obtain independent exact-head scrutiny. Receipt durability and equivalent-harness flux qualification remain separate work; unsupported lifecycle evidence still refuses admission.
**Validation:** `frontier.py check`: zero errors (one pre-existing release-pressure warning); `git diff --check` clean; parsed stop_test, done_when, P1 and idea status equal the base.
**Caveats:** This consolidation provides no implementation, new recruitment authority or native capacity evidence.
**Sensed:** Initial own-clone setup omitted the required single-branch options. The clone completed without timeout; subsequent origin fetches were restricted to master before substantive work. Full history and one independent worktree were verified; the clone remains preserved.
**Incidents:** none
**Utility:** 2 | Avoids rebuilding completed closure work or mistaking its administrative relief for qualification of the remaining standing exception.
**Retain obligations:** b6aa95309837 | The owner-authorised general mechanism remains absent; its former motivating operation is historical and its unresolved custody evidence stays binding.
