claim: decoder-composition--decode-parallel-scaling-heterogeneity
by: antigravity
outcome: partial
verdict: candidate-ready
evidence: branch research/decode-parallel-scaling-heterogeneity; research/composition-probes/decode-parallel-scaling-heterogeneity/REPORT.md; patches/m1ab_o16.patch (clean on 29ce1ebc, zero unsafe, 27/27 placed::contiguous tests); results/{sweeps-reconciled,census,sim_pool,probe_matrix_v3,cachegrind}.txt

# Reconciled v0.5.38 decode_parallel scaling sweeps; Q2 OutQ16 STOP; Q1 M1AB_O16 candidate ready for 2x2 i9 run with A2 (#4104)

- **Sweep reconciliation (SHA-256 verified `origin/evidence`):** the 41.89 ms gap (125.77 ms → 83.88 ms on Wikidata ×4, 10T) breaks into +19.45 ms concurrency tax (`inmem-lent` 1T 834.8 ms → 10T 1029.3 ms CPU; 8T→10T slope doubles to +30.2 ms/worker; copy penalty doubles +25.9 → +53.3 ms), +17.99 ms direct/fresh-output delta (1209.22 − 1029.31 ms CPU), and +4.85 ms serial/idle gap (`4.27 ms fixed + 0.14 ms/x1`).
- **Q2 (`outq-cold-bucket-compaction`): STOP.** Exact 233-Open-block census gives 346.01 KiB alloc / 222.70 KiB payload (123.31 KiB waste), but best tiered first-chunk (`t0 = 64`, 256 B) reclaims only 34.36 KiB/block (< 50 KiB gate) at +58.02 extra chunks/block.
- **Q1 (`direct-pool-admission-and-lifecycle`): `M1AB_O16` candidate (`patches/m1ab_o16.patch`).** Single-scope scan+decode with lazy parallel `Decoder::default()` init (9 vs 18 OS spawns, no malformed double-decode) + runt-exempt Open-bounded admission (`OPEN_IN_FLIGHT = 16`, `free_small`, `MAX_LOOKAHEAD = 128`) + waiter-gated wakeups.
  - `wikidata-x4.bz2`: exact hash, `liveO` 42→16 (−62%), `pOpen` 40→16, `pFreeO` 42→16, `minflt` −4,754, `VmHWM` −20.2 MiB, `spawns` 18→9.
  - `wikidata.bz2` ×1: exact hash, `liveO` 44→16, `minflt` −3,026, `VmHWM` −12.6 MiB. Cachegrind (`2 MiB 16-way`): `Ir` −30.8 M (−1.30%), `Dw` −30.6 M (−10.2%), `LLd` +1.2% (`drop_buf` churn on `s.ll`-swapped tiny blocks; eliminated when composed with A2/#4104).
  - `runt-storm.bz2`: exact hash, `liveO` 43→16, `minflt` −3,235; discrete-event replay cuts idle 6.23%→1.53%.
  - `bomb-tiny-span`, `malformed-dense/trunc/flip`: all `REFUSED` with no double-decode and `malformed-dense` `minflt` 168 vs 120 base.
- **Frozen i9 forecast:** `M1AB_O16` −1.5 to −3.5 ms on `wikidata-x4`, −1.5 to −3.0 ms on `wikidata` ×1, −16 to −22 MiB RSS. Next: independent review of `waiters`-gated `Condvar` + single-scope production wiring in `budget::attempt_budget`, then 2×2 cooperative i9 run (`base`, `A2`, `M1AB_O16`, `A2 + M1AB_O16`). No heavy CI, i9 dispatch, or production merge executed.

incidents: none
