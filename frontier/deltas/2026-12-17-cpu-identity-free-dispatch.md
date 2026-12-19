claim: cpu-identity-free-dispatch
by: claude-code
outcome: partial
evidence: tests/cpu_identity.rs, research/composition-probes/general-dispatch-i9/README.md, bench/cooperative/bench-general-dispatch-i9.json
verdict: pending

**The dispatch no longer reads CPU identity.** Inventory of what identity gated, and what replaces it:
- `SERVICE_NAME`, `SERVICE_CPU`, `service_target`, `Machine::service_target`: the service core's default at ten threads. That branch was unreachable: the plan at 10 threads on 10 cores is ten workers, so `TEN_CORES`' three-by-three teams never came up. It is removed; the explicit `StreamDecoder::service` and `SERVICE_PLAN` stay.
- `i9_profile`, `measured_i9`, `pinned_i9`, `i9_cpus`, `may_be_i9`, `CpuId`, `cpu_ids` and `/proc/cpuinfo`: the trimmed worker cells, now general.
  - Pinned one CPU a core on exactly the threads asked (`pinned_one_a_core`), from `PINNED_FROM_CORES` = 4: `trim_cell`'s cells (3/5/6/6/7/7 lazy at 4/6/7/8/9/10).
  - A shared affinity (every SMT sibling) of at least `SHARED_FROM_CORES` = 10 cores, the plan a worker a core, at least as many threads asked: `shared_workers(P)` = P−2 lazy. On 11+ cores the plan is teams, which this rule does not trim.
  - Unpinned 4 to 7 threads: no cell. The plan's own workers take the lazy kernel at full count on any machine (`open_at_full_count`), so this is the same decoder.
- `UNPINNED_FROM_TEN` and `POOL_WORKERS_FROM_TEN`: whole outputs (`decode_parallel`'s direct contiguous attempt, `BzReader::parallel_in_memory`'s pool) now follow `whole_output_workers`: a shared affinity of at least `DIRECT_FROM_CORES` = 10 cores, at least as many threads as cores, the kernels and no quota, giving min(T, P) workers and the pool one fewer.

The guard is `tests/cpu_identity.rs`. It scans non-test code in `src/` for identity reads and names (a mutation reading `/proc/cpuinfo` fails it), checks dependencies, and checks that the machine facts carry only cores, CPUs and L3.

On the i9 the rules reproduce the old cells exactly, deterministically in tests. Measurement is pending:
- `ab` gains `ARM+general` and `ARM+older` (`with_general_from(1)` and `usize::MAX`) and `--cores T=N` (every CPU of the first N cores).
- An i9 recipe, registered before data (`bench-general-dispatch-i9`, candidate 5004c300; `research/composition-probes/general-dispatch-i9/`): the whole machine and 4, 6 and 8 whole cores, general against older, and the shipped route against master's own build (c85b6d2c). It needs an independent review of its registration, then a ready signal and a queue row behind the 0.5.33 release rows.
- A CI comparison on the free runners (2 cores × 2 SMT: only the whole-output route differs, at 4 threads).

CI result (run 50122605765, `research/composition-probes/general-dispatch-ci/`): on the free runners (AMD EPYC 7763, 2 cores × 2 SMT), general over older for whole outputs at 4 threads is 1.14–1.95 (`decode_parallel`) and 1.61–2.33 (in-memory pool), on every corpus. The streaming null pairs read 0.993–1.018, the method's ~2% floor. `DIRECT_FROM_CORES` stays at 10 by core count. The thresholds stay at ten cores until the i9 evidence says otherwise. `SHARED_FROM_CORES` and `DIRECT_FROM_CORES` stay where they are unless the i9's restricted runs support fewer cores.

The claim is refused: its paths overlap `aarch64-neon-pmull-kernels`' integration hold (codex, PR #3397, conflicted and idle since 15 December). The work is on the PR branch, and the claim is to be retried before integration. No `src/` merge before v0.5.33.

Utility: 3 | The tuned routes become a predictable function of general machine facts, testable anywhere.

incidents: claim refused (hold overlap with aarch64-neon-pmull-kernels, PR #3397)
