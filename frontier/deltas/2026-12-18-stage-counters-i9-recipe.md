claim: stage-counters-i9
by: antigravity
outcome: partial
evidence: [recipe README](../../research/explorations/stage-counters-i9/README.md), [run.sh](../../research/explorations/stage-counters-i9/run.sh), [discover_pmu.py](../../research/explorations/stage-counters-i9/discover_pmu.py), [score.py](../../research/explorations/stage-counters-i9/score.py), [test_recipe.py](../../research/explorations/stage-counters-i9/test_recipe.py)

# Stage counters on the i9: frozen recipe (`bench-stage-counters-i9`) ready for independent review

Prepared the frozen i9 hardware-counter recipe `bench-stage-counters-i9` (`expect=20m`) for shipped `v0.5.33` (`3271d52f660922c0d5d08856b407fa67e069f665`) on Wikidata x4 with zero changes to the repository's `src/`.

## What is built and verified on the VM

- **Frozen design & stage mapping** (`research/explorations/stage-counters-i9/README.md`): pins `v0.5.33` (`3271d52f660922c0d5d08856b407fa67e069f665`) and Wikidata x4 (`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`, 838,800,784 B decoded), 7 repetitions (min and median), `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`) builds, across 1 thread (`mibz2::decode`) and 10 threads unpinned (`mibz2::decode_parallel(&data, 10)` direct contiguous route + `StreamDecoder::new(10, ...)` keeping the scanner thread and worker threads strictly apart).
- **Runtime PMU discovery** (`discover_pmu.py`): enumerates `/sys/bus/event_source/devices/` (`cpu_core` + `cpu_atom` on hybrid parts, else `cpu`) and `perf list -j` / `--details` with zero CPU-model-name checks; resolves core events (`cycles`, `instructions`, `branches`, `branch-misses`), Top-Down Level-1 (`PERF_METRICS` slots group or sysfs `topdown-*` with `.scale` files, or direct atom slots), and Top-Down Level-2 where advertised; probes each group pinned to a CPU of that PMU and records any unavailable counter explicitly without failing silently.
- **Stage instrumentation & whole-process check** (`harness/patch.py`, `harness/stage_perf.rs`, `harness/stage_counters.rs`, `harness/stage_whole.rs`): patches only a throwaway `v0.5.33` worktree (`--features stage-counters`) while building unmodified `stage_whole` in a separate throwaway `v0.5.33` worktree for whole-process `perf stat` accounting (including a `read_only` startup/read control and measured 64-read empty-bracket overhead). `stage_perf.rs` records `sched_getcpu()` mapped to each PMU's CPU mask per stage transition.
- **Recipe & queue** (`.just/stage-counters-i9.just`, `Justfile`, `bench/workstation-queue.txt`): follows `OPERATIONS.md` (`mkdir "$O"`, console logger restore, `bench/bundle.sh "$O"`, nothing in `$HOME`, `expect=20m` appended at the end of `bench/workstation-queue.txt`, moving no existing row).
- **Tests passed locally:** `test_recipe.py` (all unit tests for hybrid/homogeneous/no-PMU discovery, zero model-name checks, Top-Down L1/L2 & `perf stat` accounting math, plus real release builds of both throwaway `v0.5.33` worktrees and exact byte/SHA-256 verification across `1t`, `10t_direct`, and `10t_stream`), `bench/test_workstation_queue.py`, and `frontier.py check`.

## Exact next action (durable handoff)

1. Independent review (RULES O2) of this recipe PR (`research/stage-counters-i9`), merge to `master` under the merge gates (`coord.py head-sha` before and after).
2. Dispatch `.github/workflows/run-signal.yml` (`signal=ready`, `recipe=bench-stage-counters-i9`, `commit=<merged master SHA>`) and confirm `git ls-remote --tags origin ready/bench-stage-counters-i9`.
3. Once the i9 archives the bundle on `origin/evidence`, read back `report.md` / `summary.tsv`, record the per-stage instructions, cycles, branch misses, and Top-Down L1/L2 slots in `research/explorations/stage-counters-i9/README.md`, remove the completed queue row, write the completion delta, and mark `stage-counters-i9` done.
