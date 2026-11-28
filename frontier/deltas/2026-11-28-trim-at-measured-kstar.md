claim: trim-at-measured-kstar
by: antigravity
outcome: dropped
evidence: origin/evidence f8b21e4 (recalibrate-0518/run-20261128T100510Z, 648/648 verified pinned records); docs/notebook/2026-11-28-recalibrate-0518-readback/pinned-verdict.txt; frontier/deltas/2026-11-28-recalibrate-0518-readback.md; frontier/dead-ends.tsv

**What was asked:** consolidation under elevated backlog pressure (`claim trim-at-measured-kstar --consolidate`, oldest-idea sensor): is a standalone i9 probe comparing 8 workers (`8/32`) against shipped 7 (`7/28`) at 10 pinned threads still worth keeping open?
**What I found:** no — the exact physical i9-10900K experiment already ran in `recalibrate-0518` (`origin/evidence f8b21e4`, 12 paired rounds, 648/648 verified pinned records) and failed two clauses of this card's frozen `stop_test`:
- `wikidata-x4`: `0.9109 [0.9056, 0.9162]` FASTER (`p = 6.07e-13`), but peak RSS **`1.074×`** (`> 1.05×` FAIL);
- `text`: **`1.0639 [1.0199, 1.1098]` SLOWER** (`> 1.01×` guard FAIL) and peak RSS **`1.066×`** (`> 1.05×` FAIL);
- `random`: `1.0108 [0.9988, 1.0229]` inconclusive and peak RSS **`1.145×`** (`> 1.05×` FAIL);
- Verdict: `A FINDING, NOT ADOPTED` — shipped 10T pinned trim stays `7/28`. Moreover, `#1312` (`forward-anchor-lanes`) shifts `k*` downward toward `~7.2–7.9`, and per-release §5c recalibration (`bench-recalibrate-0519`, already queued in `#1413`) automatically re-tests `8/32` vs `7/28` whenever worker balance changes.
**What changed:** `frontier/claims/trim-at-measured-kstar.toml` marked `status = "dropped"` (`question` and frozen `stop_test` untouched), dated consolidation note and links added, and a scoped `STOP` row appended to `frontier/dead-ends.tsv`.
**What's next:** rely on routine §5c recalibration (`bench-recalibrate-0519`) and `#1282` (`plan-schedule-and-lazy-threshold`, filling odd pinned counts `5T/7T/9T` and lowering `LAZY_FROM_THREADS` to `4`) rather than spending a duplicate standalone i9 run on 10T `8/32`.
**Caveats:** `recalibrate-0518` tested `wikidata-x4`, `text`, and `random` (not `records`); because `text` and peak RSS already fail decisively, adding `records` could not flip the verdict.
**Incidents:** none
**Utility:** 2 | closes a stale P3 i9-probe idea already answered with STOP by physical i9 bundle `f8b21e4`, avoiding duplicate workstation spend.
