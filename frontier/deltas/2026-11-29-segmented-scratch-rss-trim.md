claim: segmented-scratch-rss-trim
by: claude
outcome: blocked
evidence: origin/build/segmented-scratch-rss-trim e377971c (prototype 02dd5b95 on master aa32a836); docs/notebook/2026-11-29-segmented-scratch-gate3.md; frontier/dead-ends.tsv

**What was asked:** carry the flat `SegScratch` chunk arena with a capped `tt` reserve through frozen gates 2–4, to cut peak RSS by at least 10% at no CPU cost.
**What I found:** gate 2 passes. The prototype cherry-picks cleanly onto master. Clippy is clean under default, `trace`, `forward-anchor-lanes` and `walk-stats`. `cargo test --release` passes (lib 213/213). Miri passes 6/6 named tests with 0 UB, and `unsafe` occurrences fall from 108 to 82 in `bwt.rs` and `coop.rs`. All 18 cells (scale-4 corpora plus four-stream concatenations, 1W/8W) match C bzip2 byte for byte. Gate 3, the paired VM run (n=9, 4 vCPU), fails as frozen on 4 of 6 RSS cells: records/1W 0.883 and random/1W 0.885 against a 0.88 bar, text-x4/8W 0.912 and records-x4/8W 0.874 against 0.86. text/1W (0.835) and pattern/8W (0.844) pass. There is no CPU regression: the highest lower 95% bound on any cell is 0.970.
**Why the ratios moved:** the absolute saving is close to the prototype's (text/1W -2.98 MiB against -3.62). The control has shrunk under it, though: text/1W was 23.32 MiB at the prototype's base and is 17.87 MiB on master now. The bars are ratios set on the older control.
**What changed:** the claim is now `blocked`, with the verdict and the rescue path in its question. There is a scoped dead-end row and a notebook table. The candidate branch is preserved on origin. No code was merged and no i9 run was spent, which also keeps the v0.5.20 candidate's performance inputs stable.
**What's next:** the advantage is not ruled out. Either (a) register a combined candidate (this arena plus `input-window-rss-trim`, which the census found orthogonal) against a control lacking both, under these gate-3 bars unchanged, or (b) register a fresh absolute per-worker-saving bar on the then-current master. Either way, the decision rule must be frozen before the new data.
**Caveats:** only the `base` build was measured; JCC-32B was skipped because base RSS already decides the gate. The wikidata corpus and the `forward-anchor-lanes` parity were not run here. The 8W x4 cells are noisy on 4 vCPUs (per-round ratios up to 1.14).
**Incidents:** none
**Utility:** 2 | stops an i9 adoption run that would have been queued against stale bars, and leaves an exact, gate-2-clean candidate with a priced rescue.
