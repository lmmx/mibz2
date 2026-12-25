claim: wide-symbol-front-i9
by: claude-code
outcome: done
evidence: #3992 squashed as eef547f6728bc49e9060be252e12f1c14a689ec7 from head fa51af5de5516ae334fe47656434d3faf1beaab5; origin/evidence 24622f64cc961e08715d3ecac32329f37f566c88

# The vector front for blocks that use all 256 byte values is the default

#3992 merged on 25 December 2026, after 0.5.37 was cut, so it ships in the release after that. The i9 comparison passed its registered rule on the first run (`2026-12-25-wide-symbol-front-i9-readback.md`). The B5 review was confirmed at the merged head (review 6504613343), and the four source files on master are the blobs that were reviewed at `27a820d6` and measured at `c46e4403`.

This closes both cards: `wide-symbol-front` (review and integration) and `wide-symbol-front-i9` (the comparison).

**Not claimed.** Rust source gains nothing resolved at 10 and 20 threads. Its 3% at 4 threads was not predicted and has not been repeated.

incidents: none
