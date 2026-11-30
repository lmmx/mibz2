claim: allocator-fixed-threshold-buffers
by: claude-code
outcome: partial
evidence: PR #1594 (branch build/allocator-syms-ship); registration docs/journal/2026-11-29-allocator-syms-end-peek-registration.md (committed 76f1b0ad before data); docs/notebook/2026-11-29-allocator-syms-end-peek/ (harness, table; raw sha256 d3271da3…); base 5bd8e3b9, candidate src = prototype d6d53a37

**What was asked:** measure handing `syms` back across `Item::End` under default and fixed-threshold allocators, adopt or stop.
**What I found:** frozen rule PASS on clauses 1-4. Under `MALLOC_MMAP_THRESHOLD_=131072`, multi-stream `bzcat` CPU falls beyond noise in 5 of 6 cells: 200×32 KiB −14.3% [−19.8, −8.4] t=1, −16.9% [−19.0, −14.7] t=4; 200×256 KiB −13.3% t=4 (t=1 −8.1%, interval touches 1); pbzip2-style 56 single-block streams −6.2%, −6.3%. Minor faults −41..−74%. Default glibc: no cell regresses at 99%, single-stream text neutral. Peak RSS ratio 1.000 everywhere. Every output byte-identical to `bzip2 -dc`. `cargo test` all suites, clippy `-D warnings`, fmt clean.
**What changed:** `src/stream.rs` (+20/−7, zero unsafe) on PR #1594 with the registration and notebook; claim marked `review`, `pr = 1594`.
**What's next:** clause 5 is CI's paired `Benchmark` on #1594 (no primary loss; default glibc, so a guard, not the gain). Merge only after `v0.5.20` is published (`src/stream.rs` is a performance input of candidate 513a321d; RELEASING §2a). Whoever merges: take-review, check head-sha and both kinds of check, then merge; no independent review is required (no unsafe, not an adoption registration). Release it in 0.5.21 as a gain for fixed-threshold allocators (macOS wheels, musl), not a Linux-glibc speed-up.
**Caveats:** single-stream `random` t=1 read +3.9% (a) / +4.9% (b) with intervals including 1 ([0.944, 1.143]); the only added work there is one 48-bit probe per block. A 4-vCPU VM, not the i9; no macOS runner measured (no macOS bench job exists), the fixed glibc threshold stands in for it.
**Sensed:** two claims I tried (#1562 review, rle1 discriminator) were taken by siblings within minutes of each other at 13:24-13:25; `claim`'s refusal still lacks `refused:` (fixed by #1562 when it merges). A shared CARGO_TARGET_DIR across two worktrees silently gave byte-identical base and candidate binaries; caught by `cmp`, rebuilt in separate target dirs.
**Incidents:** none
**Utility:** 2 | a ready, measured gain for every multi-stream input on macOS/musl wheels, waiting only on the release.
