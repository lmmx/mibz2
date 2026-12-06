# Registration: physical i9 wall-time transfer screen of the #2391 and #2392 compositions

Claim `composition-i9-transfer-screen`. Frozen before any i9 data. Policy: PERFORMANCE-POLICY.md
§2c and its research-handoff extension (#2397: "Research-to-production transfer is also in
scope"). Class: diagnostic (RULES C1a). The screen decides no production default and no merge.
It decides whether each composition's VM gain is credible physical wall-time evidence, and so
names the next engineering step.

## 1. Question

Both compositions report paid end-to-end gains measured only on a 2-vCPU Haswell VM, at 1T and
at t = 2, and mostly as CPU time:

- #2391, denser decoupled anchors with inlined fast-LONG slab spelling and an overlapping
  zero-handover pool.
- #2392, direct AVX2 MTF into zero-OutQ16 OpenLF.

The question is whether each composition keeps a paired elapsed-wall advantage over its own
matched research baseline on the physical i9-10900K, at 1T and at representative pool
concurrency, on the primary workload. v0.5.24 (#2389) showed that VM CPU/RSS gains can become
physical wall regressions at 4–12 threads.

## 2. Exact inputs

- **Code.** The ready-tag commit of this recipe's branch. It must contain #2404, the B5-reviewed
  repair of the capacity-relative `ll` reserve in `research/fused-scan-mtf` and
  `direct_mtf.rs`. At the probes' original pins (#2391 `ddcfd1bf`, #2392 `38cf0063`), #2392's
  V1–V6 arms overflow the heap on Wikidata (SIGSEGV or glibc abort, located by valgrind), and
  #2391's `V2MaximalSink` carries the same latent defect. Neither probe's decoder code is
  otherwise changed. The driver (`bench/composition-transfer/driver`) links both probe libraries
  and `mibz2` as path dependencies and adds no decoder code. It is `#![forbid(unsafe_code)]`.
- **Build.** Toolchain 1.99.1 (rust-toolchain.toml), `--release --locked`, with no RUSTFLAGS
  (baseline x86-64 codegen, checked). Probes are built with the release profile of the driver
  crate (opt-level 3, codegen-units 1).
- **Corpora.**
  - Wikidata ×4: `bench/wikidata.json`'s corpus concatenated four times, bz2 SHA-256 `0b820d14…`,
    838,800,784 bytes decoded. This is the primary workload.
  - `ab gen <dir> 4` text: the pinned bench text at scale 4, about 15.9 MB. This is the corpus
    on which v0.5.24 failed.
  - Guards: `records`, `random`, `runs`, `pattern` and `onebyte` from the same generator. These
    include #2392's known secondary regressions (`records`, `random`, `runs`).
  - Probe regime: `keyed_r08`, `keyed_r13`, `open_low_rn` and `open_mid_rn` from #2392's
    deterministic `gen_corpora.py`. These are the inputs on which the VM gains were measured, so
    they separate a machine effect from a workload effect.
- **Parity oracle.** Python's `bz2` (libbzip2): SHA-256 and length of the full output.

## 3. Arms (one process per cell, all arms in it)

| arm | meaning |
|---|---|
| `ship` | shipped `mibz2::BzReader` (`new` at 1T, `parallel(t)` above) |
| `da:bar:C1_v2b`, `da:bar:C2_co16_k12` | #2391 baselines: Track B's `C1_v2b` and matched `C2_co16_k12`; sequential at 1T, the probe's barrier pool (`decode_parallel_sink`, SafeF4 finder) above |
| `da:bar:V2_a32_k12_dual2inl`, `da:bar:V2_a32_k12_inllong` | #2391 kernels (Track B lead and the guard-clean variant), same engines |
| `da:ov:C2_co16_k12`, `da:ov:V2_a32_k12_dual2inl`, `da:ov:V2_a32_k12_inllong` | #2391 overlapping zero-handover pool (`decode_overlapping_sink`), t > 1 only |
| `dm:par:C1_fwd_v2b`, `dm:par:C3_fwd_dmtf_col1rc` | #2392 baselines: Forward reference and the matched Forward DMTF control |
| `dm:par:V1_lf_dmtf_backra`, `dm:par:V4_lf_dmtf_co_k12_s32` | #2392's 1T OpenLF arm and its parallel composition; sequential at 1T, `decode_parallel_sink` (SafeF4) above |

Every decode delivers its complete output into one reused `Vec<u8>`, so the output write is
paid. Before timing, each arm's full output in each cell must equal the oracle's SHA-256 and
length. Every timed decode also re-checks the output length, and the decoders verify every block
and stream CRC.

## 4. Protocol

- **Cells.** Wikidata ×4 and text at t ∈ {1, 4, 8, 10, 12}. 10 is the number of physical cores
  and production's worker knee; 4/8/12 is §2c's starting grid. Guards and probe-regime corpora run at t ∈ {1, 8}.
- **Rounds.** Wikidata 10, text 16, guards and probe-regime corpora 8. In each round every arm decodes once, and the
  starting arm rotates each round from a per-cell random offset. The cell order is shuffled
  (seed 23912392). Cells settle for 1 s between them. Threads are unpinned, as production runs.
- **Outcome.** Elapsed wall time per decode (`Instant`), from the call to the final output byte.
- **Statistic.** Per round, the paired ratio cand/base. Report its median and a 95% bootstrap
  CI of that median (10,000 resamples, a fixed seed per cell). Wins count rounds with a ratio
  below 1.
- **Validity.** A contrast cell is INVALID if either arm's IQR/median exceeds 0.10. A nonzero
  driver exit (parity failure or crash) voids the run's verdicts, and the stderr names the cell.
  The machine checks are i9-10900K, 10 cores × 2 threads, all 20 CPUs available and no
  RUSTFLAGS; a clean checkout is required. A failed check writes VOID.
- **Expected duration.** About 15 minutes including builds, corpus generation and references;
  the timed part is about 8–10 minutes. Upper bound 25 minutes.

## 5. Decision rule (frozen)

**Cell class** for each contrast:

- HARM: CI low end above 1.00 and median above 1.02, a credible wall regression.
- WIN: CI high end below 1.00.
- NEUTRAL: otherwise.
- INVALID: per §4.

**Primary contrasts:**

- #2391:
  - `2391-kernel`: `da:bar:V2_a32_k12_dual2inl` vs `da:bar:C2_co16_k12`, all t.
  - `2391-composition`: `da:ov:V2_a32_k12_dual2inl` vs `da:bar:C2_co16_k12`, t > 1. This is the
    full composition, kernel and pool, against the matched baseline.
- #2392:
  - `2392-composition`: `dm:par:V4_lf_dmtf_co_k12_s32` vs `dm:par:C3_fwd_dmtf_col1rc`, all t.
  - `2392-openlf-1t`: `dm:par:V1_lf_dmtf_backra` vs `dm:par:C3_fwd_dmtf_col1rc`, t = 1.

**Verdict per composition**, applied in order:

1. **VOID** if any cell crashed or failed parity, or a machine check failed.
2. **REGRESSES** if any primary contrast is HARM in any Wikidata or text cell.
3. **INCONCLUSIVE** if any deciding cell is INVALID.
4. **TRANSFERS** if every deciding cell is WIN. The deciding cells, on Wikidata ×4:
   - #2391: `2391-kernel` at t = 1, and `2391-composition` at t = 8 and t = 10.
   - #2392: `2392-openlf-1t` at t = 1, and `2392-composition` at t = 8 and t = 10.
5. **NO-TRANSFER** otherwise.

**Reported but not deciding:** the secondary contrasts (the `inllong` variants, pool-only
`da:ov:C2` vs `da:bar:C2`, vs `C1`, vs `ship`, the DMTF control `C3` vs `C1`, and #2392 `V1`
above 1T), every guard cell and every probe-regime cell. A guard HARM is a scoped secondary regression to be carried
under §2's trade-off rules. It does not change the transfer verdict. #2392's known `records`,
`random` and `runs` regressions are expected and preserved.

**Next step per verdict:**

- TRANSFERS: the composition may be proposed for a production port, which still owes the
  ordinary §1–2 gates and its own §2c pre-merge screen. This screen is risk reduction, not
  production acceptance.
- NO-TRANSFER: no port on presumed transfer. Locate the scaling or physical obstruction, using
  proxies only to explain it.
- REGRESSES: port blocked pending a scoped repair, with the regressing cell named.
- VOID or INCONCLUSIVE: fix the cause. One rerun only after the cause is fixed, never to chase a
  pass.

## 6. Scope

The research probes' pools are not production's scanner/worker architecture. Their absolute
standing against `ship` is reported for orientation only. Physical evidence for a production
port comes from that port's own screen. No root `src/` change, no default change, and no new
infrastructure. One queued run under the standing workstation authorisation.
