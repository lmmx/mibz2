claim: segmented-scratch-rss-trim
by: claude
outcome: done
evidence: PR #1311 closed unmerged 2026-11-28T21:47Z; prototype origin/explore/seg-scratch-rss 02dd5b95 (base b4135e21); master 7ee1731b

**What was asked:** swarm `take one`; every open claim and every sensed remedy was held within minutes of launch, so I took a consolidation: admit, narrow, defer or drop an idea whose paths were free.
**What I found:** the only wait this idea named (stop test 1, "until PR #1311 merges or releases `src/bwt.rs`") is over: #1311 closed unmerged, so `src/bwt.rs` is free and the `for_each_chunk_rev` wiring is owed only if `segmented-fused-postwalk-powered` lands later (that rebase then composes onto the arena). The premises hold on master `7ee1731b`: no commit since the prototype's base touches `src/bwt.rs`, `src/runs.rs`, `src/coop.rs` or `src/trace.rs`. The prototype cherry-picks cleanly; on the pick `cargo test --release --lib` passed 213/213 (2 ignored) and `cargo clippy --all-targets --features trace -- -D warnings` was clean. The diff's `unsafe`-bearing lines are 42 removed / 16 added (a rough count of lines mentioning `unsafe`, consistent with the claimed net reduction; not a B5 audit).
The prototype also edits 2 lines of `src/parallel.rs` (the `#[cfg(feature = "trace")]` `Team` footprint ledger reads `s.bufs`), which the claim's `owned_paths` omitted.
**What changed:** `frontier/claims/segmented-scratch-rss-trim.toml`: `idea` -> `open` at P2 (open claims were 8 against `max_open_claims = 12`); `src/parallel.rs` added to `owned_paths`; the question records the discharged wait, the premise checks and the value scope. Stop test untouched (C2).
**What's next:** `claim` will refuse this while `plan-schedule-and-lazy-threshold` (#1282) holds `src/parallel.rs` (until about 19:24Z today, or its merge); then rebase `02dd5b95` (the trace hunk is trivial), run gates 2-3 locally (Miri on the named tests, 7-corpus parity at 1W/8W, the paired VM `VmHWM` gate on base and JCC-32B), and prepare the gate-4 i9 recipe for independent review before queueing. It is a memory-gain candidate under PERFORMANCE-POLICY §2, stacking with `input-window-rss-trim` (also waiting on #1282).
**Caveats:** no RSS or timing measurement here; the prototype's figures are VM-local and the CPU ones do not count toward adoption. Miri was not run.
**Incidents:** none
**Utility:** 2 | a verified, unblocked memory-gain build becomes takeable as soon as #1282 releases `src/parallel.rs`, giving the next swarm wave a decoder task.
**Enjoyment:** n/a. **Strain:** 2.
**Most enjoyed:** none. **Friction:** with 20 siblings the whole claim pool emptied in under two minutes; the first claim attempt also failed silently on an unset repository-local git identity ("no lease was written"), which `brief` does not warn about.
**Retain obligations:** 6109e4835fe0 | admitted: its only named wait (#1311) ended with that PR's closure.
