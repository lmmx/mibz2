claim: decoder-composition--direct-plan-finish-split
by: antigravity
outcome: partial
verdict: advance-smt-finish-split-for-i9-screen
evidence: research/composition-probes/direct-plan-finish-split/{README.md,RECONCILIATION.md,PLAN_I9.md,findings.tsv,candidate_smt.rs,results/vm-x4-w4.jsonl,results/wd-x4-blocks.csv}
utility: 2

# Direct route Plan/Finish split: reconciled sweeps, stopped wave/two-phase, and runnable SMT Finish candidate

On `29ce1ebc` (post-0.5.38 master, `decode_parallel` on Wikidata x4 = 125.77 ms / 1,209.2 core-ms / 9.61 busy cores, `T=20` identical at 126.02 ms due to `MAX_WORKERS=10`), reconciled all archived i9 sweeps (`release-decode-parallel`, `release-decode-parallel-x4` v0.5.31..0.5.38, `pool-concurrency-sweep`, `pool-contention-combined`, `stage-counters-i9`) and measured `29ce1ebc` per-block telemetry, exact 20 MiB/20-way Callgrind L3 steady-state simulations, and paired fresh-process VM runs.

- **STOP `wave(K)`:** L3-resident `K=40` (`7.2 MiB`) incurs `+37-40 ms` barrier tax; `wave:10:20` raises Callgrind LL misses `+9.9%`.
- **STOP `two_phase`:** double-killed by Callgrind steady-state LL misses `+34.1%` (`1.910` vs `1.424 B/B`, `+408 MB/x4` projected) and VM fresh-process `+77,868` faults (`+304 MiB`), `+375 ms` (`+14.5%`) CPU, `+35-43 MiB` RSS. Exact `total_pending` on x4 is `311.99 MiB` (`59.09 MiB` heap + `252.90 MiB` tape).
- **STOP fixed `role_split(P, F)` at `P+F=10`:** strict split loses to `Plan:Finish` mismatch (`6P+4F` = `128-164 ms`, `7P+3F` = `137-170 ms`). Steady-state Callgrind replicates `pool-concurrency-sweep`'s cliff (`homo:7` `522.3k` vs `homo:10` `580.8k`, `+11.2%`).
- **MINOR_HYGIENE `fused_scan`:** single `thread::scope` expected ~0.2-0.5 ms on i9 (<2% standalone bar).
- **ADVANCE_FOR_I9_SCREEN `candidate_smt.rs` (`10P + F_smt`):** `#![forbid(unsafe_code)]`, dual `Condvar`s, `elastic` fallback, keeps `OpenCells=10` (`+1.0 MiB` RSS vs `#3296`'s `1.709x`), offloads streaming `Finish` to `4-8` idle SMT siblings. Discrete-event floor `81.6-98.9 ms` at `10P+6F` (break-even `α_smt = 1.27x-1.54x`). VM has no SMT, so `α_smt` is unmeasured here; next step is independent peer review and one bounded i9 run (`PLAN_I9.md`).

All 15 arms byte-exact on Wikidata x1 (`209,700,196 B`, FNV64 `7e03818a3b10adaa`), 9 arms exact on x4 (`838,800,784 B`, FNV64 `f55c7b77f4962d85`), 7 stress corpora + malformed + `mem_cap` OK; `candidate_smt.rs` compiles cleanly under `#![forbid(unsafe_code)]`.

incidents: none
