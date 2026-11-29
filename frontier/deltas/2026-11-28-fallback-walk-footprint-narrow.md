claim: fallback-walk-footprint
by: claude-code
outcome: done
evidence: frontier/claims/fallback-walk-footprint.toml; frontier/claims/segmented-scratch-rss-trim.toml; frontier/deltas/2026-11-28-synthesise-31.md; docs/notebook/2026-11-28-explore-text-walk-concurrency.md

**What was asked:** consolidation (brief, ELEVATED): synthesise-31's advisory Flag, "narrow: its (2a) is segmented-scratch-rss-trim's change; keep (1) the PMU cell and (2b) the concurrent-walk cap".
**What I found:** the Flag holds. (2a) asked for an exact `tt` reservation and one per-worker slab for the segment buffers; `segmented-scratch-rss-trim` registers exactly that (`MAX_TT_CAP = 900_008`, a flat 512-byte chunk arena sized to `(ns + n/512) * 512`) with its own frozen VM and i9 gates. Two claims would build and measure one change twice, on overlapping `src/bwt.rs`/`src/runs.rs`, which the overlap rule would also refuse to hold together. What is left here is distinct: (1) the PMU attribution cell (L3-miss stalls, pinned 8 vs 10 cores, text k = 8), which neither the arena claim nor any other claim answers, and (2b) a cap on concurrent fallback walks, a scheduling lever on touched bytes rather than resident capacity.
**Decision:** narrow, in the question only. The suggested stop test is unchanged (still "to be frozen by the taker"; its (2) reads "candidate", which now means the cap).
**What changed:** `fallback-walk-footprint.toml`: the title drops "cut the walk's hot footprint"; (2) asks only for the admission cap, with F = touched bytes (about 6 MiB a walk) and the design choices (shared counter; a capped worker waits, takes another block or walks past a bound) left to the taker's registration; a dated note records where (2a) went and why. `owned_paths` moves from `src/bwt.rs, src/runs.rs, src/parallel.rs` to `src/open.rs, src/parallel.rs`: the cap sits where `OpenCells` hands a refused block to `Segmented` (`src/open.rs`, `invert_runs` fallback at L1326/L1345) or where the stream schedules blocks, so it no longer collides with the arena claim's paths. `links` names the arena claim. Status stays `idea`, priority 3.
**What's next:** the arena's i9 run doubles as a test for this claim. Synthesise-31 predicts (derived) that it cuts RSS and leaves text's 10/8-core W ratio near 1.35. If it moves the ratio well below that, the touched-footprint reading is wrong, and (1) should be re-read before (2) is built. (1) needs only the i9 and one recipe, and can run before either build.
**Caveats:** no new data. The split between resident and touched bytes is derived from the census and #1424's arithmetic, not measured on the i9. The new `owned_paths` are my placement; a taker whose design needs `src/bwt.rs` widens them in its registration.
**Incidents:** none
**Utility:** 1 | removes a duplicate build obligation and a path collision; the remaining question is sharper but unanswered.
**Enjoyment:** 3. **Strain:** 1.
**Most enjoyed:** none. **Friction:** `frontier.py claim` failed once with "repository-local Git identity is not configured" before writing any lease; setting the repo-local identity fixed it.
**Addresses:** 2026-11-28-synthesise-31.md
