# Stage Hardware Counters on the i9 (`bench-stage-counters-i9`)

*Claim `stage-counters-i9` (owner direction, 18 December 2026). Measurement input for instruction-count ideation (round 3: fewer instructions per output byte in full decoding — induction, spelling, move-to-front and pass 1). Research diagnostic only: no source change to the shipped decoder, not a candidate, and not production acceptance evidence.*

## 1. Frozen Question and Pin

Measure the shipped **v0.5.33** decoder (commit `3271d52f660922c0d5d08856b407fa67e069f665`, tag `v0.5.33`; zero changes to the repository's `src/`), on **Wikidata x4**, at **1 thread** and **10 threads**, in both the **default** build and the **32-byte branch-aligned (`jcc32`)** build (`RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`).

- **Pinned decoder commit:** `3271d52f660922c0d5d08856b407fa67e069f665` (`v0.5.33`).
- **Corpus:** Wikidata x4 (`wikidata-x4.bz2`, four concatenated copies of `corpora/wikidata.bz2` built by `bench/wikidata.py` from `bench/wikidata.json`).
  - `corpora/wikidata.bz2` SHA-256: `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (11,854,933 B compressed, 431 blocks, 209,700,196 B decoded).
  - `wikidata-x4.bz2` SHA-256: `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e` (47,419,732 B compressed, 1,724 blocks, 838,800,784 B decoded).
  - Exact output length (`838,800,784` B) and SHA-256 parity across all modes and builds are verified before and during the run.
- **Repetitions:** 7 repetitions per cell (`REPS=7`), reporting **minimum** and **median** across the 7 repetitions.
- **Expected duration:** `expect=20m` (estimated ~6–10 min on the i9 workstation including building both builds across the unmodified and instrumented throwaway worktrees).

## 2. Measurement Design (Frozen Before Data)

### Why stage-bracketed `perf_event_open` groups + unmodified whole-process `perf stat`

1. **1 thread (`1t`, `mibz2::decode`):**
   In `v0.5.33`, `mibz2::decode(&data)` decodes every block on the calling thread through `Scanner::next_compact` -> `decode_routed_block_compact` -> `SeqRouted::invert_runs` (`Open::try_run` -> `try_walk_direct`, or `Cells` fallback) -> `finish` (`rle::unrle` + `crc::crc32`). Every pipeline stage is a single non-overlapping call per block. A continuous per-thread `perf_event_open` `PERF_FORMAT_GROUP` read at stage entry/exit preserves the real warm cache state block-to-block (matching `examples/phases.rs`), makes `sum(all stages) == thread_total` exact with zero unattributed gaps, and adds ~13,800 group reads across 1,724 blocks (<1% overhead).

2. **10 threads (`10t_direct` and `10t_stream`, unpinned):**
   Both public 10-thread routes of shipped `v0.5.33` run unpinned so the library takes its real i9 dispatch:
   - **`10t_direct` (`mibz2::decode_parallel(&data, 10)`):** takes the shipped direct contiguous Qbase deferred-tour route (`placed::contiguous::budget::attempt_budget`, 10 workers including the calling thread). Every worker opens its own per-thread PMU group(s) (`pid=0, cpu=-1`), attributing `magic_scan`, `huffman_scan`, `mtf_rle2`, `pass1`, `induction`, `wiring`, `rle1`, `chase_or_walk`, `fallback_bwt`, `spelling`, `crc`, and `other_overhead`, summed per stage across all threads.
   - **`10t_stream` (`mibz2::StreamDecoder::new(10, ...)`):** takes the shipped streaming parallel route (1 dedicated **scanner** thread + 8 **worker** threads on the i9, plus feeder and reader roles). Per-thread counters keep `role=scanner` strictly separate from `role=worker`, `role=feeder`, and `role=reader`, reporting scanner and worker totals both separately and summed. Because `OpenCells::try_run_with_settle` fuses 8 KiB RLE1+CRC settlement (`try_update_clean_rle1_with`) inside `spell_direct_settle`, `10t_stream` brackets that fused pass at block granularity (`spell_settle`) to avoid ~180k syscalls disturbing L1 locality, while `1t` and `10t_direct` report `spelling`, `rle1`, and `crc` separately.

3. **Whole-process unmodified `perf stat` accounting check:**
   A separate throwaway worktree of `3271d52f660922c0d5d08856b407fa67e069f665` with **zero changes to `src/`** builds `stage_whole` in both `default` and `jcc32`. Each mode (`1t`, `10t_direct`, `10t_stream`, plus a `read_only` startup+file-read control) runs 7 repetitions under whole-process `perf stat -x,`. The scorer reports `whole_process_perf_stat`, `decode_only_perf_stat` (`whole - read_only`), `stage_sum`, `stage_sum / decode_only`, measured `empty_bracket_cost` (64 consecutive reads per thread), and any multiplexed windows (`running < enabled`) side by side.

### Exact Stage-to-Code Mapping (`v0.5.33`, `3271d52f660922c0d5d08856b407fa67e069f665`)

Aligns with `examples/phases.rs` and Neon round 2's Cachegrind split (`docs/journal/2026-12-18-neon-projected-ideas-round2.md`):

| Stage | Covered code in `v0.5.33` |
|---|---|
| `magic_scan` | `placed::contiguous::candidates` (`pooled::find_blocks`, 48-bit block magic search in `10t_direct`) |
| `huffman_scan` | `stream::Scanner::next_compact` (`1t`, `10t_stream` scanner thread); `block::read_item_compact_with_scratch` (`10t_direct` `Decoder::plan`) — covers `decode_runs_bmi2`, `fill_lut`, `read_item` |
| `mtf_rle2` | `runs::front_compact` (`runs::front_avx2` on `takes_runs_compact` blocks) and `mtf::mtf_compact` (fallback blocks) |
| `pass1` | `open::Kernel::construct_capped` from entry up to `induced_shipped`: `out.resize`, `construct_first_slot8` (`process_chunk_slot8_avx2` / `process_chunk_slot8`, `take_thick`), `OutQ16` strip packing |
| `induction` | `open::Kernel::induced_shipped` (`induced_out_scratch_flat` / `induced_out_scratch_flat_with::<Narrow\|Wide>`) |
| `wiring` | `wire_fwd_edges` and `wire_xor_edges` (and `edges`/`extra` sizing in `construct_capped`) |
| `chase_or_walk` | Open chase: `out_tail_tour::Arena::phase1_setup` (`1t`, `10t_stream`) and `Program::record` -> `Arena::chase_pages` (`10t_direct`), both executing `run_out_u16_v2_fast` + anchor setup/restore |
| `fallback_bwt` | Non-Open blocks (`Cells` / `Segmented`): `invert_runs`, `invert_in_place`, `invert` (separated from Open `chase_or_walk` so Open vs fallback BWT costs are never conflated; combined walk/BWT subtotal also reported) |
| `spelling` | `spell_direct_no_settle` + `evacuate_to_edges_u16` (`1t`), `Program::emit` excluding `crc::update_with` (`10t_direct`), `Open::walk` if `NotApplied` |
| `spell_settle` | `spell_direct_settle` (`10t_stream` fused 8 KiB spell + `evac` + `PageSettlement::settle` RLE1/CRC) |
| `rle1` | `rle::unrle` (`1t`), `interval_rle::edited_length` + `rle::plan` + fallback RLE1 expansion in `Buffer::finish` (`10t_direct`), `rle::unrle_in_place` on fallback blocks (`10t_stream`) |
| `crc` | `crc::crc32` (`1t`), `crc::update_with` in `Program::emit` (32 KiB tiles) and `Buffer::finish` (`10t_direct`), fallback CRC (`10t_stream`) |
| `other_overhead` | Everything outside the stages above within the decode window: contiguous output allocation/zeroing (`demand_zero::try_zeroed`), literal `copy_from_slice`, thread synchronisation/channels, stream `valid()` check |

## 3. Runtime PMU Discovery, Hybrid Handling, and Top-Down Formulas

**No CPU model-name checks.** `discover_pmu.py` inspects the running machine at run time:

1. **Core PMUs:** enumerates `/sys/bus/event_source/devices/` for `cpu_core` and `cpu_atom` (hybrid); if neither exists, uses `cpu` (homogeneous). For each discovered PMU, records `type`, `cpus` list, `format/*` bitfields, `events/*` (plus `.scale`), and `rdpmc`.
2. **Core-type attribution:** on every stage transition, `stage_perf.rs` records `sched_getcpu()` mapped against each PMU's `cpus` mask, reporting which core type (`cpu_core`, `cpu_atom`, or `cpu`) executed each stage's work and opening separate `perf_event_open` groups per advertised core PMU.
3. **Event passes (zero-multiplexing groups, probed at runtime via `perf stat` pinned to a CPU of that PMU):**
   - `core`: `cycles`, `instructions`, `branches`, `branch-misses`.
   - **Top-Down Level 1** (selected strictly by which events the PMU advertises):
     - *`perf_metrics` mode* (when `<pmu>/events/slots` and `topdown-retiring` exist): single group `td_l1` with `slots` as leader + `topdown-retiring`, `topdown-bad-spec`, `topdown-fe-bound`, `topdown-be-bound`.
     - *`sysfs_skl` mode* (when `<pmu>/events/topdown-total-slots` and `topdown-slots-retired` exist): two 3-event non-multiplexed groups (`td_l1a`: `topdown-total-slots`, `topdown-slots-retired`, `topdown-fetch-bubbles`; `td_l1b`: `topdown-total-slots`, `topdown-slots-issued`, `topdown-recovery-bubbles`), applying each event's sysfs `.scale` file:
       - `retiring = slots_retired / total_slots`
       - `frontend_bound = fetch_bubbles / total_slots`
       - `bad_speculation = (slots_issued - slots_retired + recovery_bubbles) / total_slots`
       - `backend_bound = 1 - retiring - frontend_bound - bad_speculation`
   - **Top-Down Level 2** (where the PMU offers it, probed at runtime via sysfs and `perf list -j` / `--details`):
     - *`perf_metrics` L2* (`slots` leader + `topdown-heavy-ops`, `topdown-br-mispredict`, `topdown-fetch-lat`, `topdown-mem-bound`).
     - *Programmable L2* (split into small non-multiplexed groups):
       - `td_l2_be`: `cycles`, `cycle_activity.stalls_total`, `cycle_activity.stalls_mem_any`, `cycle_activity.stalls_l3_miss`
       - `td_l2_fe_bs`: `cycles`, `idq_uops_not_delivered.cycles_0_uops_deliv.core`, `br_misp_retired.all_branches`, `machine_clears.count`
4. **Graceful degradation, never silent:** if `perf`, `perf_event_paranoid`, a PMU, or any individual event is unavailable, `discover_pmu.py` and `stage_perf.rs` record the exact missing counter and reason in `pmu_plan.json` and `report.md` and continue with all available counters (and wall-time stage attribution).

## 4. Stop Rule and Outputs

- One recipe (`just bench-stage-counters-i9` / `just submit bench-stage-counters-i9`), run once on the i9 workstation (`expect=20m`, appended at the end of `bench/workstation-queue.txt`, moving no existing row).
- No candidate is built and nothing is accepted into `src/` from this run.
- Output bundle under `target/stage-counters-i9/run-<UTC>/` (packed by `bench/bundle.sh`): provenance (`commit.txt`, `toolchain.txt`, `lscpu.txt`, `lscpu-e.txt`, `cpus-allowed.txt`, `governor.txt`, `perf_event_paranoid.txt`, `perf_version.txt`, `pmu_plan.json`, `corpus.sha256`, `binaries.sha256`), raw per-rep `stage_counters/*.jsonl`, raw `perf_stat/*.csv` + `*.json`, `report.md`, `summary.tsv`, `score.txt`, and `outcome.txt`.
- Done when the i9 bundle is read back and recorded in this README and a delta, or when the run fails twice for a cause the recipe cannot fix (recording the failure and missing counters).


## 5. Read-back: run-20261219T092751Z (19 December 2026)

**Bundle.** `origin/evidence` `a036f02d`, `stage-counters-i9/run-20261219T092751Z.tar.gz`, SHA-256 `4577168d1fb0ba427a527c4dd491bf61e6a1be7771332537c1bdc1f4fef92333` (recomputed; it matches the `.sha256` file and the commit message). Recipe commit `3c8918fa`, decoder `3271d52f` (`v0.5.33`), i9-10900K (10 cores, SMT on, 20 CPUs, one homogeneous `cpu` PMU, so there is no core-type split), governor `powersave`, `perf_event_paranoid` 0, perf 6.8.12. Every cell decoded 838,800,784 B with the reference SHA-256. Outcome: `RECORDED: cells=6 passes=3 pmus=cpu hybrid=False unavailable=6 errors=0`. The frozen `score.py` re-run on the unpacked bundle reproduces `report.md` and `summary.tsv` byte for byte.

**Unavailable, as recorded.** Level 2 is absent on this PMU: `cycle_activity.stalls_{total,mem_any,l3_miss}`, `idq_uops_not_delivered.cycles_0_uops_deliv.core`, `br_misp_retired.all_branches` and `machine_clears.count` are not advertised by `perf list` here. Level 1 came from the sysfs `topdown-*` events (`sysfs_skl`).

**Accounting check passes.** At 1 thread the stage sums match the unmodified whole-process `perf stat`, minus the `read_only` control, to within 0.5–1.6% for instructions, cycles, branches and branch misses (default and `jcc32`). At 10 threads the direct route is within 3.2% and the streaming route within 0.9%. Bracket overhead is 0.2–2.4%.

### The Level 1 fractions in `report.md` are wrong on this machine; corrected here

`report.md` prints retiring above 100% (e.g. `mtf_rle2` 149.7%, `magic_scan` 123.4%) and backend bound near 0. The cause is the event encoding, not the frozen formula. With SMT on, the kernel exposes `topdown-total-slots` as `CPU_CLK_UNHALTED.THREAD_ANY` (`any=1`, config `0x20003c`) with `.scale` 2, and `topdown-recovery-bubbles` as `INT_MISC.RECOVERY_CYCLES_ANY` with scale 2. That encoding is right only when both hyperthreads of a core are counted and summed (perf's per-core mode). The harness counts one thread at a time, and its sibling was idle: `THREAD_ANY` divided by the same stage's thread cycles (core pass) is 0.95–1.06 in every stage, role and cell ([`readback/any-ratio.txt`](readback/any-ratio.txt); one 1.14 on 10T direct `other_overhead`). For a single active thread, Intel's TMA SMT formula gives `CORE_CLKS` ≈ thread cycles, so slots = 4 × `THREAD_ANY`, not 2 ×.

The correction is therefore:

- retiring, frontend bound, and the `(issued − retired)` term of bad speculation halve;
- the recovery term (`REC_ANY / ANY`) is unchanged;
- backend bound becomes the true remainder rather than a remainder clamped at zero.

[`readback/rescore_smt.py`](readback/rescore_smt.py) runs the frozen scorer with only that branch of `compute_topdown_l1` replaced. Its output is [`readback/report-smt.md`](readback/report-smt.md) and [`readback/summary-smt.tsv`](readback/summary-smt.tsv). Instructions, cycles, branches, misses and wall times are identical to `report.md`; only the four L1 columns differ. The corrected fractions sum to 100%, with `crc`'s bad speculation at −0.1/−0.7%, which is noise about zero. Read the L1 columns from `report-smt.md`, not `report.md`. The frozen report stays in the bundle as returned. Kernel time is counted (`exclude_kernel` is not set), so page faults land in whichever stage touched the page.

### 1 thread (`mibz2::decode`, default build; median of 7; 1,134.8 ms, 0.74 GB/s)

Sorted by cycles. Ret/BadSpec/FE/BE are the corrected Level 1 percentages.

| Stage | Insns/B | Cycles/B | Cycle share | IPC | BrMiss/kB | Ret | BadSpec | FE | BE |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `rle1` | 1.53 | 1.209 | 16.9% | 1.26 | 0.38 | 37.3 | 5.8 | 16.1 | 40.9 |
| `induction` | 2.86 | 1.072 | 15.0% | 2.67 | 14.43 | 56.7 | 27.9 | 3.4 | 12.0 |
| `spelling` | 2.09 | 0.954 | 13.3% | 2.19 | 15.63 | 50.8 | 35.0 | 4.0 | 10.2 |
| `chase_or_walk` | 1.09 | 0.905 | 12.6% | 1.21 | 1.94 | 40.1 | 3.8 | 1.0 | 55.1 |
| `huffman_scan` | 1.60 | 0.801 | 11.2% | 2.00 | 5.61 | 48.0 | 14.9 | 4.9 | 32.2 |
| `pass1` | 2.02 | 0.759 | 10.6% | 2.66 | 6.44 | 64.4 | 17.6 | 2.7 | 15.3 |
| `mtf_rle2` | 2.03 | 0.693 | 9.7% | 2.92 | 5.16 | 80.3 | 12.2 | 2.4 | 5.1 |
| `wiring` | 0.43 | 0.263 | 3.7% | 1.65 | 6.50 | 39.7 | 42.0 | 5.6 | 12.7 |
| `crc` | 0.49 | 0.259 | 3.6% | 1.90 | 0.04 | 47.2 | -0.1 | 1.1 | 51.7 |
| `other_overhead` | 0.47 | 0.244 | 3.4% | 1.91 | 0.25 | 48.7 | 0.0 | 11.9 | 39.3 |
| total | 14.61 | 7.165 | | | | | | | |

`jcc32` agrees within noise in every stage except `chase_or_walk`: 7.2% fewer cycles there (704.6 M vs 759.2 M, IPC 1.33 vs 1.21) and 1.5% faster overall (1,118.0 vs 1,134.8 ms median), for 1.5% more instructions overall (the padding).

What binds where:

- **`rle1` + `crc` are the largest single-thread cost: 20.5% of cycles** (1.47 cycles/B). `rle1` alone is the costliest stage, at IPC 1.26 and 41% backend bound. This is the calling-thread path: `decode_block_compact` (`decode`, `decode_with`, `decode_blocks`, sequential `BzReader`) runs `invert_runs` and then `finish` (`rle::unrle`, `crc::crc32`) as separate passes over the block. The streaming workers take `invert_and_unrle_runs` instead. Their fused `spell_settle` costs 1.14 G cycles at 10 threads for spell + RLE1 + CRC together, against 2.03 G for the same three stages here (`spelling` 0.80 G + `rle1` 1.01 G + `crc` 0.22 G), and that is even with ten workers sharing L3. Current master still routes the calling thread this way (`src/lib.rs`, `decode_block_compact`).
- **`induction` and `spelling` lose 28% and 35% of slots to bad speculation**, at 14.4 and 15.6 branch misses per kB of output (5.7% of `spelling`'s branches mispredict). They are retiring-capable stages (IPC 2.7 and 2.2), held back by prediction rather than by memory.
- **`chase_or_walk` is memory-bound**: 55% backend bound, IPC 1.21, almost no misprediction. `huffman_scan` is 32% backend bound.
- **`mtf_rle2` is already retiring-bound** (80%, IPC 2.92). Fewer instructions is the only lever left there, which suits the instruction-count ideation's question.

### 10 threads: direct route vs streaming route (default build)

`decode_parallel` (shipped direct contiguous route): 155.4 ms min, **193.8 ms median** (4.33 GB/s). `StreamDecoder` (1 scanner + 8 workers): 148.3 ms min, **150.0 ms median** (5.59 GB/s). `jcc32`: 154.1/186.9 ms and 148.8/149.4 ms. Stage cycles summed over all threads (G = 10^9):

| Stage | direct Gcyc | stream Gcyc | direct Ginsn | stream Ginsn | direct IPC / BE | stream IPC / BE |
|---|---:|---:|---:|---:|---:|---:|
| `magic_scan` | 0.117 | 0.000 | 0.322 | 0.000 | 2.75 / 10.9% | - |
| `huffman_scan` | 0.698 | 0.708 | 1.343 | 1.356 | 1.93 / 34.5% | 1.92 / 36.0% |
| `mtf_rle2` | 0.640 | 0.606 | 1.713 | 1.699 | 2.68 / 11.1% | 2.81 / 7.2% |
| `pass1` | 0.678 | 0.608 | 1.722 | 1.697 | 2.54 / 19.9% | 2.79 / 12.0% |
| `induction` | 1.042 | 0.927 | 2.569 | 2.397 | 2.46 / 18.9% | 2.59 / 14.2% |
| `wiring` | 0.399 | 0.236 | 0.407 | 0.365 | 1.02 / 48.2% | 1.55 / 18.3% |
| `chase_or_walk` | 0.832 | 0.724 | 0.935 | 0.917 | 1.12 / 60.2% | 1.27 / 56.2% |
| `spelling` | 2.174 | 0.000 | 2.312 | 0.000 | 1.06 / 40.5% | - |
| `spell_settle` | 0.000 | 1.139 | 0.000 | 2.498 | - | 2.19 / 18.0% |
| `rle1` | 0.071 | 0.003 | 0.076 | 0.003 | 1.08 / 23.3% | 1.12 / 12.4% |
| `crc` | 0.254 | 0.000 | 0.504 | 0.001 | 1.98 / 37.6% | 1.38 / 15.2% |
| `other_overhead` | 0.339 | 0.140 | 0.550 | 0.162 | 1.62 / 50.5% | 1.16 / 39.8% |
| sum | 7.244 | 5.090 | | | | |

Summed over stages, the direct route spends 2.15 G more cycles (+42%) for 1.36 G more instructions (+12%). Of that cycle excess, 1.36 G is spelling, RLE1 and CRC (2.50 G vs 1.14 G). Direct `spelling` runs at IPC 1.06 and 40% backend bound, where the streaming route's fused pass runs at IPC 2.19 and 18%. Direct spelling writes straight into the 838.8 MB demand-zero destination, and kernel first-touch faults are charged to it. The excess is therefore where `decoder-composition--whole-output-page-provisioning` and the `whole-output-provisioning` claim are looking. This run cannot split user from kernel time, and it does not price huge pages; the queued `bench-direct-output-hugetlb-i9` does. The other direct-route excesses (`wiring` +0.16 G at 48% BE, `induction` +0.12 G, `chase_or_walk` +0.11 G, `magic_scan` 0.12 G) are smaller and point the same way: more backend stall, the same instructions. The direct route's min-to-median spread (155 → 194 ms; `other_overhead` 28 → 67 ms) also points to allocation and zeroing.

### For instruction-count ideation (the question this run supplies)

Instructions per output byte at 1 thread: induction 2.86, spelling 2.09, mtf_rle2 2.03, pass1 2.02, huffman_scan 1.60, rle1 1.53, chase_or_walk 1.09, crc 0.49, wiring 0.43; total 14.61. Where cutting instructions should pay roughly in proportion:

- **Pays roughly in proportion:** `mtf_rle2` and `pass1` (retiring 80% and 64%).
- **Needs fewer mispredicting branches as much as fewer instructions:** `induction` and `spelling`.
- **Little payoff unless memory traffic falls too:** `chase_or_walk`, `rle1` and `crc`, which are backend-bound.

The calling-thread settlement gap (≈0.9 G cycles, about 12% of single-thread decode, if `decode_block_compact` took the fused settle the workers already use) is a construction-avoidance lead, not an instruction-count one. It is recorded here and not pursued under this claim (its stop rule builds no candidate).
