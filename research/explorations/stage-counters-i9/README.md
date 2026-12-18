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
