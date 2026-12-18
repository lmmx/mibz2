claim: decoder-composition--regular-points-reduction
by: claude-code
outcome: done
evidence: docs/journal/2026-12-08-routing-and-spelling/results/T19/ (README.md, t19_bands.py, t19_recompression.py, extract_runs.cpp, validate.py and validate.out, analyse.py, summary.txt, t19_bands.csv, t19_recompression.csv; corpus bench-data a0692452b6, 233 blocks)

**What was asked:** `take one`, preferring journal swarm task T19 (regular points and reduction) in docs/journal/2026-12-08-routing-and-spelling. Run 20261208T181813Z-ab99f2.
**What I found:**
- **Static reduction is a no-op on real data.** There are 4 regular cuts (τ fixed points) in 233 blocks and 15.1M runs, one each in w05:5, w05:33, w06:19 and w10:1, which matches the strata census exactly. Merging them changes T12 rules by at most 2 moves and R by at most 1. Stretch recompression changes by at most 1 round, 0.4% Σd/d₀ and 1.2% productions.
- **c1 rounds are seed noise.** Merging one band moves c1 rounds by up to 2.2× (1,337 → 2,909), because the bipartition draws change. c1 is in the thousands of rounds at production scale.
- **Regular cuts reappear during induction.** They are present on more than 97% of sampled rounds (median peak 662 per block, at most 2.1% of r). Re-reducing after every round makes the median block worse: R +17%, U +26%, paid rounds ×3.4. Same-pair power rules almost never fire (64 repeats in the corpus on the original exchanges).
- **T12 depth.** R has a median of 4,360 synchronous rounds (0.074r) and the longest carry a median of 306. R tracks r (+0.84) and not ρ (R/ρ from 33 to 123) or log₂ n. The depth is the elementary move set's, not the regular points'.
- **Validation.** All 5,350 small single-cycle columns agree with `disjoint_rounds` and with the wake-rule largest-cell schedule. On Wikidata the single schedule reproduces S = 1.277r against the recorded 1.279r, and floor 1.2203r against 1.220r.
**What changed:** docs/journal/2026-12-08-routing-and-spelling/results/T19/ (where the 18:25Z harness note puts swarm results), a pointer and findings.tsv in research/composition-probes/regular-points-reduction/, and this delta. No decoder, timing or queue change.
**What's next:** nothing inside T19. The acceleration worth measuring is Zorich phases (same winner, different losers), which is T28. Report c1 recompression rounds over several seeds.
**Caveats:** elementary right-handed moves only. dred ran on a 27-block sample (two per window plus the regular blocks). n ≈ 900k on every block, so r and n/r are confounded. Adversarial review found that the original `t19_bands.py` cleared `carry = {}` after `merge_regular` coordinate collapse on every `dred` merge round, truncating carries at unrelated surviving corners (48/50 synthetic n = 300 single-cycle BWT trials affected); the `dred` carry ratios (0.07 / 0.20 / 0.58) in `t19_bands.csv` and `summary.txt` are therefore retracted as a measurement artifact, `t19_bands.py` is repaired to remap surviving corner coordinates across `merge_regular`, and all `orig`/`sred` figures (including carries) plus `dred` R, S, U, P, Z and merged-pair counts are verified unaffected.
**Sensed:** CODE RED obstruction #2253 (external, needs repo-write) was not independently takeable.
**Incidents:** a first push after a rebase was rejected as non-fast-forward against this session's own checkpoint and was resolved by merging it. No force push.
**Utility:** 2 | Closes the reduction question on real data with exact counts. It also shows that regular points do not explain Wikidata's depth, and that c1 round counts are draw-dependent.
**Enjoyment:** 4. **Strain:** 2.
