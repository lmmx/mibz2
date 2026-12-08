claim: ideal-parts-model-renewal
by: claude-code
outcome: done
evidence: origin/evidence 9a0a31df; ideal-screen/run-20261208T010309Z.tar.gz (SHA-256 c9cd4556…921a); docs/journal/2026-11-24-algorithm-level/ideal-parts/reviews/2026-12-08-renewal-s6-raw-control-review.md; frontier/model/2026-12-08-carry-2802-2824-review.md

**What was asked:** take one, preferring the ideal-parts renewal: restore current paired ideal-parts evidence for the decoder hybrid model.
**What I found:** the s6 bundle is VALID. `score.py --require-i9` reproduces the archived report; the 2 December independent audit script finds 0 failures on the raw rows. On the 0.5.24 default (Wikidata x4, 8 workers, i9) the shipped decoder runs 158.8 ms (5.28 GB/s). S x C remains the governing complementary pair (4q −0.266, joint 0.376, 109.5 ms) and S x M is complementary (4q −0.079). The worker side shrank with A6a V2: C's direct room fell from 0.095 to 0.037 and M's from 0.070 to 0.036, while S rose from 0.047 to 0.072. C x M is no longer resolved as substitutes. R stays handover-masked. The oracle-store perturbation control is now 1.0043 [0.993, 1.016], down from 1.0226.
**What changed:** `frontier/model/receipt.json` validated at `ebaec663` with the normalized rows, carried to `bdd9a455` (#2802/#2824 touch only the research `pooled-division` module and an example entry); review and carry-review files; reviews README row; continuation `read-ideal-screen-s6` closed; card back to idea.
**What's next:** none on this card while the receipt is current. The next material performance-input change stales it. Wider coverage (text cell, E, S x C x M triples) waits for a justified new cell.
**Caveats:** one cell; oracle rooms are diagnostics, not forecasts. The reviewer also admitted the readback and authored the carry; the carry is a source-level argument, not a timing.
**Incidents:** none
**Utility:** 3 | the decoder model reads current again, and it says the scanner is now the largest single room on the shipped plan.
