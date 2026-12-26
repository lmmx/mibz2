# Campaign log (append-only)

- 2026-12-26 17:10Z W0: branch `claude/focused-mayer-sr9l03` at origin/master 29ce1ebc. Read the live
  brief, both earlier UC campaigns (inversion-discovery R0–R10 MANIFEST/BRIEF/principal notes/R10; the
  paid-inversion-climb DECISION.md) and the H81, b2v9, H81+LB64 and 0.5.38 traffic records. Built both
  corpora (SHA-256 checked) and a capture harness against this checkout (default features plus
  `moonshot`, which only publishes `Runs::records`). Captured all 233 x1 Open blocks (n 209,697,662,
  r 15,141,602; block 0 m 89,874 and 3,448 strips, equal to the cost map's block-costs.tsv) and 119
  distinct full blocks (n 107,094,661, r 14,011,920: n/r 7.64 against x1's 13.85, a different
  population). Every block is exact: Open's output equals an independent psi walk and its RLE1 output
  has the block CRC.
