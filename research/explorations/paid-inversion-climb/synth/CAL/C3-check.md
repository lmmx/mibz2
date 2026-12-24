# C3 check: Runs -> Strips+ThinQ by ordered phrase translation (independent, blind)

Status: IN PROGRESS (counts and exactness reproduced; pricing being written). Checker of the C3
worker's summary as relayed in the task text. Blind: the checker did not read C3-price.md, nor any
prior-outcome record; inputs were synth/README.md, synth/tools.py, captures/, vocab/prices.md,
research/cost-map/, research/lean-bwt/, bulk-operation-synthesis/blocks.py and the shipped source.

## Reproduced so far (own code, scratch scripts listed under Witness)

- Suppressed rows (identity tiers, L < F): 48.1-49.8% of rows on all 16 blocks; p suppressed in 12/16.
- LF_R(x) = C'[phrase(x)] + rank (lex order, prefix first): 0 mismatches on all 4,476 exhaustive
  small blocks (identity and two K=2 tierings) and on 16/16 captures; decode from the relocated mark
  (x0 = LF^k(p) in R, skip k bytes) exact on 4,476/4,476 and 16/16.
- Forcing p into R: breaks LF_R on 5 of the 6 x1 blocks where p is suppressed, 22,215 rows (exactly
  the worker's figure); 197 of 737 small blocks.
- x1-8 counts: records 726,150; maximal runs 686,039; retained parts 387,742; suppressed parts
  298,297; no run straddles its byte's boundary C[c+1] (0 of 686,039); retained parts wholly ahead
  of their image 375,184 (96.76%), wholly behind 12,557, overlapping 1; suppressed parts reaching
  ahead 0; image segments: suppressed 316,198 (0.461 per maximal run), retained 422,118 (0.615);
  multi-segment parts 26,331; phrase-run merges 6,717; phrase column maximal runs 415,401 (0.6055);
  records 434,552 (0.5984); thin rows m' 669,637 (0.5963); strips 13,270 (0.6044).
- Per-record retained/suppressed branch: 0.293 transitions a record; simulated gshare 0.254 misses a
  record (proxy), i.e. 15.1 ms x1 if branchy, not 23.8.
