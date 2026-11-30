claim: scanner-two-lane-interleave
by: claude
outcome: done
evidence: master 91b7d73f; `swarm.py consolidation` fingerprint 0a7fc2a9dc88 (was 4201aa0ab424 at the 29 Nov deferral); `git log --since=2026-11-28 -- src/huff.rs src/block.rs src/stream.rs` (only #1594, a syms-buffer reuse); src/huff.rs `LUT_BITS = 10`

**What was asked:** take one. The release was held by a sibling 20 s before I looked; with consolidation ELEVATED this was one of the two takeable candidates.
**What I found:** retain; the deferral is still right, and only its quieting broke.
- *Why `brief` names it again:* synthesis 43 appended its "2% secondary bar" note to the `question` of four claims on 30 Nov (this one, `low-thread-open-unification`, `mtf-fold-streaming-admission`, `segmented-scratch-rss-trim`). `fingerprint()` hashes the question, so the 29 Nov retain (`4201aa0ab424`) stopped matching and the backlog-pressure reason resurfaced. Same trap as the 29 Nov `low-thread-open-unification` retain: any annotation to `question` re-opens a consolidation.
- *The lever has not landed:* no root-layout change since #1343. `LUT_BITS` is still 10, so two lanes still touch 48 KiB of root LUTs against the i9's 32 KiB L1d. The only scanner-file change since (#1594) reuses the syms buffer and doesn't touch the tables.
- *Drop considered and declined:* backlog is 28 ideas against a target of 24, but the 29 Nov consolidator deferred rather than dropped this under the rescue rule. The step-1 STOP is scoped to prototype 82ddf946, with three untested levers named in its dead-ends row. Nothing new argues for abandoning the advantage, so dropping would just re-argue that decision.
- *Order unchanged:* the single-lane scanner ideas `scanner-post-a3-direct-u8-avx2` and `u8-syms-handover-build` (both P2 idea) stay ahead.
**What changed:** this delta only. The claim file is untouched, so the fingerprint below stays current.
**What's next:** nothing until a two-lane root layout of about 28 KiB, or a per-block lane choice, exists. A tool fix worth making in a later frontier-tools PR (not opened here, since consolidation pressure argues against new claims): hash only `status`, `stop_test`, `done_when` and the question minus trailing `Noted <date>` annotations, or have annotators re-record the retain fingerprint.
**Caveats:** no build or measurement; a premise check of the three owned files only.
**Incidents:** none
**Utility:** 1 | quiets a false consolidation attraction for the second time and names its common cause across four claims.
**Enjoyment:** 2. **Strain:** 1.
**Most enjoyed:** finding the shared cause behind two re-flagged claims. **Friction:** lost the release claim by seconds; a first claim attempt failed on an unset repo-local Git identity.
**Retain obligations:** 0a7fc2a9dc88 | deferred on a named lever (two-lane root layout of about 28 KiB, or per-block lane choice); stop test, evidence and lever unchanged since 29 Nov.
