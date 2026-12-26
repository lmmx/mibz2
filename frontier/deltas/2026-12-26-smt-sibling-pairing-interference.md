claim: decoder-composition--smt-sibling-pairing-interference
by: antigravity
outcome: partial
verdict: minimal-6arm-i9-falsification-ready
evidence: research/composition-probes/smt-sibling-pairing-interference/{README.md,PLAN_I9_MINIMAL.md,findings.tsv,candidate_paired.rs,sim_smt_pairing.py,run_followup.py,results/paired-driver-verify.txt,results/followup-ablations.json}
utility: 2

# SMT sibling pairing, heterogeneous contention & minimal i9 experiment (14-20T frontier)

Distinct from primary 10-worker 83.88 ms objective, held `idle-smt-finish`, and held `smt-finish-backpressure`. Anchored to fresh v0.5.38 i9-10900K counters (`origin/evidence 042915f95`, `run-20261226T191212Z`: 127.09 ms, `user=961.2`, `sys=255.6` = 21.0% kernel, IPC 1.69, `stall_mem=24.3%`, DRAM 3.254 GB; `A2` `#4109` STOP at `1.0044x`, `+151 MB` DRAM) and clean min-of-4 `wd-x4-blocks.csv` (`0d055ac5`).

- **Role pinning (`0..9`) dwarfs sibling pairing:** unpinned CFS loses `+9.9 to +12.4 ms` median (`P_pp=35-39%`, `alpha_pp=1.65`; `F=4` worst draw `133.28 ms > base 130.47 ms`).
- **Window residency trap (fixed):** `next-front < W` lets `assigned_q` explode to `559` blocks / `100.86 MiB` live / `475 MiB` `pre_cap` at `F=4` (`107` blocks at `F=6`); `bound_assigned=true` (`next-done < W`) caps at `39` blocks / `8.96 MiB` live / `33.5 MiB` `pre_cap`.
- **Tiny-block window confound exposed:** `T3_sibling_inline_tiny@W40` (`96.89 ms`) matches `T2_sibling_paired@W74` (`96.50 ms`, `+0.39 ms`); 90% of `T3@40`'s apparent `-6.4 ms` gain was expanding the Open-block window past the `45.9%` tiny non-program blocks.
- **Pure sibling pairing (`T2 - T1` at matched `W=40`):** modest `-0.29 ms` (`c_xfer=20 us`) to `-3.35 ms` (`150 us`) at `F=6` (`cross` `91.2% -> 53.8%`).
- **Falsification & extra compute:** `T2` at `a=b=1.25` cuts wall `-27.2 ms` while adding `+236.7 core-ms` (`+19.8%` extra compute). Break-even needs `E_pair >= 1.01-1.07`; `-5%` bar needs `E_pair >= 1.12-1.16` (`x4`) and **`>= 1.21-1.22` (`distinct`, strictest guard)**; `E_pair <= 1.05` falsifies the class.
- **Safe exact candidate (`candidate_paired.rs`, `#![forbid(unsafe_code)]`):** fixes `candidate_smt.rs`'s two CV deadlocks, spawn-failure hang, and discarded multi-epoch growth; also fixed missing `assign_front()` at epoch startup caught by our driver. Verified: 9/9 config matrix, 12/12 multi-epoch growth (`epochs=3`), 14/14 malformed/CRC/limit/late-corrupt refusals, 64/64 randomized stress configs exact & deadlock-free.
- **Next step:** independent review + optional execution of minimal 6-arm draft [`PLAN_I9_MINIMAL.md`](../research/composition-probes/smt-sibling-pairing-interference/PLAN_I9_MINIMAL.md) (~10-15 min on i9-10900K; not queued, not dispatched, no CPU-model-specific production dispatch).

incidents: none
