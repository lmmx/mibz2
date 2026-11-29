claim: mtf-fold-streaming-admission
by: claude-code
outcome: done
evidence: origin/build/mtf-fold-full-f8 16f37aa2596273911d02219ad9d8da6da78c8fb8 (base 60db33374e26); frontier/claims/forward-emission-promote-decision.toml (blocked, needs_louis set); master aa32a836: 9 open claims of max_open_claims 12; `swarm.py consolidation` fingerprint c1cc81948c1d

**What was asked:** take one. All three build claims `brief` offered were refused or certain to be refused on live holds' paths or mechanisms (`input-window-rss-trim` refused on `src/parallel.rs`/`src/trace.rs` by segmented-scratch-rss-trim; `preflight-check-only-workflows` shares `release` with the live release-0-5-20 hold; `frontier-damage-hardening` shares `frontier.py` with brief-take-path-conflicts). A sibling had the one unreviewed incident's review mutex. So I took a consolidation candidate ("among the oldest ideas over the backlog target").
**What I found:**
- The fold line's two STOPs (#1234 guards; `mtf-fold-batch-measure`) both fail on the guard corpora, not on Wikidata, and this claim is the named rescue for exactly that failure (`text` refused only at the end on `f.m`; `runs` A9 staging). The `mtf-fold` feature is retained in `Cargo.toml` for this rescue (delta 2026-11-28-feature-notes-0-5-18). Dropping the claim would strand both the feature and the preserved composed prototype.
- The prototype on origin (`build/mtf-fold-full-f8`, 16/16 Miri) composes on #1312's lanes. Its stated next step, "rebase after #1395", waits on `forward-emission-promote-decision`, which is blocked on the owner. Taking it now would mean rebasing onto a default that may change under it.
- `default-a5a6a-fast-build` (idea, `b1299350`) ports the same Slot8/NO_MARK OutQ16 levers to the non-fold default. If it lands first, it raises the bar the fold is measured against. That changes the comparison, not the frozen bar.
**Decision: retain** at `idea`, narrowing the question only (stop test unchanged). Admission conditions: the owner's #1395 decision, room under `max_open_claims`, and v0.5.20 published (`src/open.rs` is a pinned perf input). Step 1's untimed route census may run on the rebased branch before admission. Step 2's OFF arm is whatever default ships at the time.
**Not chosen:**
- Merge into `fold-a5a6a-fast-pass1-pass2`. That claim is explicitly sequenced after this one, and has a different gate (the F8 speed-up, not guard refusal).
- Drop. The advantage has not been ruled out: Wikidata passed on every build.
**Retain obligations:** f19c1608fb0a | named guard-gate rescue for the retained mtf-fold feature with a preserved prototype; waits on the owner's #1395 decision, open-claim room and v0.5.20
**Sensed:** `brief` still lists path-blocked claims as takeable. Three of three on offer were blocked (brief-take-path-conflicts, held now, is the fix).
**Incidents:** none
**Utility:** 1 | quiets one oldest-idea candidate with explicit admission conditions; no new evidence
