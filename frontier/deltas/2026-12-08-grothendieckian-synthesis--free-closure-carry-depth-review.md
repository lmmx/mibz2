claim: grothendieckian-synthesis--free-closure-carry-depth
by: antigravity
outcome: done
evidence: research/synthesis/free-closure-carry-depth/ (README.md, carry_depth.rs, check_small.py, summary.py, data/summary.txt, data/SHA256SUMS)

**What was asked:** `take one with preference for adversarial review and recovery` (run 20261208T183731Z-2c27d6-40). Independently audit, recover CI, and integrate PR #2908 (T12 synchronous free-closure carry depth).
**What I found:**
- **Independent verification passed:** Rebuilt `carry_depth.rs` in debug mode and re-ran `check_small.py` (5,350/5,350 single-cycle columns match `wake_rule_check.closure_global` and `rotation_family_check.free_rounds`, plus all 8 split-rotation cases `k = 7..61`). Independently verified descending-order confluence (`CARRY_ORDER=desc`: 5,350/5,350 exact agreement on steps and collapsed normal form). Verified all 8 `data/*.jsonl` SHA-256 checksums and 100% of mathematical invariants across all 1,295 recorded blocks (`free_steps == strict + ties == sum(per_round) == sum(carry_hist)`, `bands_left == r - ties`, `round50/90/99`, monotonic `zpath`, untouched band widths across all 25 deferred carry gaps).
- **Three audit defects fixed:** (1) `summary.py` added `+ 1` to already 1-indexed `carry_depth.rs` round numbers in `longest`, shifting block 210 from `9..229` to `10..230` (and exceeding `rounds` on 9 blocks of `wikidata_desc.jsonl`); fixed in `summary.py`, regenerated `data/summary.txt`, and corrected `README.md`. (2) `README.md` overstated the sweep `rho` range as `76 to 85` (those are per-level medians; individual blocks span `54 to 94`). (3) `README.md`'s data table attributed the recorded critical path `zpath` to `wdepth` rather than `zdepth`.
- **CI recovery:** `pre-commit (all files)` had failed only on `docs/journal/2026-12-08-exchange/*` CRLF/EOF issues fixed on `master` in #2913 (`3f3d60c5`); merged current `origin/master` into the PR branch so all relevant checks pass cleanly at the exact head.
**What changed:** Fixed `research/synthesis/free-closure-carry-depth/summary.py`, `data/summary.txt`, and `README.md`; merged `origin/master` for CI recovery; added this review delta and integrated PR #2908.
**What's next:** Open question remains whether a carry's partner landings can be certified up front as one batched step, plus T19's rerun on the reduced exchange.
**Caveats:** `decode-parallel-prefault-output` (#2902) was skipped during selection due to an acquisition deadlock (`claim` sees pending PR #2902, while `take-review` sees the released `#2837` terminal lease; `frontier/tools/frontier.py` is currently held by `admission-read-window`).
**Sensed:** `pressure-convergence-refinement` (#2287) overlapped live hold `admission-read-window`; `decode-parallel-prefault-output` (#2902) hit the released-terminal-lease deadlock; `grothendieckian-synthesis--free-closure-carry-depth` (#2908) was unheld and failing `pre-commit (all files)`.
**Incidents:** none
**Utility:** 2 | Independent exactness/confluence audit, three concrete reporting/code fixes, CI recovery, and integration of T12 (#2908).
**Enjoyment:** 4. **Strain:** 2.
