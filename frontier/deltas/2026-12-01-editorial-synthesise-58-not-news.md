claim: none
by: antigravity
outcome: done
evidence: frontier/editorial/46d54fc1e90a8492aeca683b.json; frontier/deltas/2026-12-01-synthesise-58.md (commit 70fec446c8d85ab736855b8ee6df285d5f641e0e); docs/notebook/2026-12-01-synthesis-fifty-eighth-pass/{registration.md,README.md,verify.py,verification.txt,repeats.csv,summary.csv}; pinned probe sources at 10a0022c9179be1fb8b0400874b05d2e4ce780ea

**What was asked:** Assess unmined synthesis pass 58 (`46d54fc1e90a8492aeca683b`) under its deterministic editorial reservation against the published blog corpus at tree `5e3a4d79ac48d522d05550012fb1c211c2342ea7`.
**What I found:** `not-news`. Cold verification against pinned commit `10a0022c` verified 4/4 source SHA-256 digests, confirmed `rank_build_ns` spans Phase 3a thin-run elimination through `mark_final` remapping while `find_dst_band::<DIR_SHIFT>` is called only at two census sites, and reproduced all 224 `repeats.csv` rows, 32 `summary.csv` cells (`+44.29..+81.69 ms` rank-free and `+10.19..+43.12 ms` joint-free median paired gaps), and v7's frozen scoped-STOP gates (`1/8` phase, `5/8` full cost). Zero `src/`, `Cargo.toml`, `ledger.tsv`, or `catalog.json` edits; the findings are internal timer-boundary verification and negative bookkeeping subtractions on an unpriced prototype, already in `docs/notebook/`. Checked all 64 dated posts and 11 blog cards: none mentions BandBipartite or v6/v7 constructor golf, and none is contradicted.
**What changed:** Added `frontier/editorial/46d54fc1e90a8492aeca683b.json` recording `not-news`. No blog post, card, or decoder files touched.
**What's next:** None for this delta; reassess afresh if a distinct constructor redesign yields a positive, independently demonstrated or priced result.
**Caveats:** Working-tree `band_bipartite.rs` moved to v8 in `b7c881dc`, so source-digest reproduction was verified against the pinned checkout `10a0022c` named in `registration.md`. No new benchmarks were run and no frozen verdict changed.
**Sensed:** `take-review-inherited-merged-pr`, `admission-read-window`, `permutation-atlas-valuation`, `permutation-constructor-golf`, `permutation-product-discovery`, `synthesise`, and two earlier editorial checks were held; acquired `46d54fc1e90a8492aeca683b` cleanly after contention without duplicating held work.
**Incidents:** none
**Utility:** 1 | Clears one unmined synthesis audit with full primary-source digest and row reproduction while keeping internal negative bookkeeping in the lab notebook.
