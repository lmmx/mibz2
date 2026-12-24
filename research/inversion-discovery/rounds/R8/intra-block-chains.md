# R8 intra-block-chains (frame R copy route, multi-chain) — IN PROGRESS

Status: in progress (checkpoint 1: inputs read, plan fixed; scripts being written under
`rounds/R8/intra-block-chains/`).

## Question
W6-1 / R5 N1 with the changed premise (P11.1 addendum: gather-free K-T16 lane-step measured 2.07-2.16 ns VM,
used as realised i9 price per the P9.3 convention). Decide (1) a <= 5 B/run select structure whose select is one
16-B line load + <= 3-4 compares, (2) its window-step and L2 census on the B2 first-visit stream, (3) chain anchors
and the source-restriction phrase penalty for 8/16 chains, (4) the residual for parse acquisition, (5) the other
charges; full ledger against 72.0 ms.

## Plan (checkpoint 1)
- Sample: fit 34 (median r), 101 (p75), 173 (p90), 51 (p95); held-out 223, 317 (median), 380 (p90), 270 (max r).
- layout.py: F-order pieces -> 16-B lines (formats F4/F4b/F5), bytes/run, psi identity asserted.
- chains.py: decode-order models (sequential; M1 equal segments C=8/16 byte-lockstep; M2 flagged width-1 anchors,
  K=8C segments list-scheduled on C lanes); tau-restricted greedy LZ77 (exact LPF under "decoded before" via
  PSV/NSV of tau in rank order), B2 first-visit stream in tau order, window-step census, 64-B 4-way LRU.

## Mechanism or bound (exact)
## Exactness
## Counts
## Charged budget
## Verdict
## Replay
