# Check: lyndon-cycle-splitting (R1): adversarial check of its STOP

State: COMPLETE (2026-12-24). Build-free; Python + numpy on the captures; scripts and raw outputs are in
checks/lyndon-cycle-splitting/ (selective.py, greedy.py, greedy2.py, greedy3.py, greedy4.py and their .txt
outputs). Blocks: 1, 47, 120, 41 (fit) and 218, 305, 387, 399 (held-out), the same 8 as the candidate.
The script reuses the candidate's `chains()` (e4_thin_excision_ceiling.py) unchanged.

**Verdict: the STOP is PARTIAL.**
- It is sound for families A (blind sigma), B (informed sigma), the thick strips in C, and E2 (Lyndon).
- It is NOT rigorous for family C-thin. The candidate closes C-thin by analogy to LIMIT lowering, which
  is out of scope, and by pricing a naive walk of every group. An oracle-selected, partial (non-tunnel)
  excision clears the bar at the candidate's own visit price.

## What holds
- **T1-T5 algebra.** The algebra is correct. T4 (a duplicated segment needs the pair (psi^l y, y)) is the
  right reduction to the BRIEF s4 obstruction.
- **Decisive arithmetic for full-run tunnels.** 0.0378 x 26,567,581 = 1.004M visits; x 3.38 ns = 3.39 ms;
  x 6.807 ns = 6.84 ms. Both are below the 8.05 ms bar. Recomputed from e4_8blocks.txt: 39,293 / 1,039,298.
- **A (blind sigma), 0 dedup bytes.** This is consistent with T3, since equal necklaces need certified
  k-groups and a blind sigma cannot produce them. The ceiling is 0 ms and the STOP is sound.
- **B (informed sigma).** It reduces to BRIEF s4 with no new acquisition. The STOP is sound.
- **C-thick.** 98% of the excised rows are already unvisited by Open. The STOP is sound.
- **E2 (Lyndon).** Each block has 8-16 distinct factors and one necklace, so the ceiling is 0 ms.

## The gap (C-thin, non-tunnel groups)
The candidate dismisses the 0.519 m of removable thin-group visits on two grounds. Neither covers a
selective excision.

1. **P4 / LIMIT sweep.** P4's stated scope is "Open-shaped retained sets defined by run width". It is
   width-uniform. Moreover, LIMIT lowering can never remove visits to *partially* covered thin runs
   (G_t strictly inside a thin run R'). T5 cut-and-reconnect can, because it moves sigma at G_l.
2. **Naive chain following of all 105,469 groups (5.26 n steps).** This charges every group. It does not
   test the selected few.

The candidate's E4 also over-credits: it counts all w copies as removable. One representative copy must
still be decoded, so the true credit is (w-1)/w of that count. I corrected for this.

**Changed premise.** Excise only the groups worth it. Each selected group is charged:
- strip construction + seal: 23.4 ns (P4);
- elimination: 3.34 steps x {0, 5.5, 11} ns;
- the T4 chain walk: l interval steps at 1.43 ns each (the chase price per step, a generous floor for a
  dependent LF interval step);
- one long-spell copy, 9.4 ns, for each of the w-1 copies.

The group set is chosen greedily over the union, with no double counting.

**Conditional allowance, labelled:** the *selection* (which groups) is an oracle. Results are scaled
x233 by m.

| visit credit | copy cost | groups (8 blk) | removed visits | net x1 ms |
|---|---|---:|---:|---:|
| 3.38 ns (the candidate's own marginal visit) | 9.4 ns/copy | 1,066-1,596 | 0.209-0.227 m | **10.97-12.02** |
| 3.38 ns | 0, and no copy correction (greedy3) | 1,987-4,030 | 0.239-0.272 m | 13.15-15.67 |
| 1.65 ns (chase + wire only; spelling kept) | 0 | 748-1,789 | 0.172-0.207 m | 4.02-5.05 |
| 1.65 ns | 9.4 ns/copy | 503-637 | 0.154-0.165 m | 2.96-3.45 |

The gain is spread across all 8 blocks and is not concentrated in block 41 (greedy4.txt gives cumulative
per-block net values).

## What survives
The selection must be acquired from runs. The selected groups are about 1% of the thin groups (1,066 of
105,469). Screening them by walking costs about 5.26 n, which kills it. A run-only predictor survives only
if:
- it costs below about 0.43 ms per 8 blocks / 105k thin runs, i.e. about **4 ns per thin run** (about 2-3
  interval steps);
- it identifies groups that are long-chain and rich in partial coverage;
- the removed visit is worth the full 3.38 ns, meaning the copies of u are written by memcpy from the
  representative and not re-spelled.

This is narrower than the candidate's reopen condition ("< 16 ns per phrase, the central obstruction"):
- the pairs needed are (G_0, G_l) for about 1% of thin runs, not phrase ends;
- the chain walk is already charged above.

## Corrected verdict
- STOP for A, B, C-thick and E2.
- C-thin, partial selective excision: **OPEN-CONDITIONAL**. The ceiling is about 11 ms (9.4 ns copy cost)
  to 13-16 ms (no copy correction) with oracle selection free, against the 8.05 ms bar. It falls to 3-5 ms
  if the spelling saving is not credited.
- **Next step:** a test of a cheap run-only predictor of selected groups:
  - candidate features: the first 1-2 interval steps, landing in a thick run, w;
  - measure its precision and recall against the greedy oracle set.
  - If that is not affordable, the STOP stands.

## Replay
    cd /home/user/mibz2/research/inversion-discovery/rounds/R1/checks/lyndon-cycle-splitting
    python3 greedy4.py 1.43 3.38 9.4 1 47 120 41 218 305 387 399   # ~40 s per arm
    python3 greedy4.py 1.43 1.65 0   1 47 120 41 218 305 387 399
    python3 greedy3.py 1.43 1 47 120 41 218 305 387 399
