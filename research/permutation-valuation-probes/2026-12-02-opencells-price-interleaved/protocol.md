# Frozen pre-data protocol: interleaved-binary correction cell for the production `OpenCells` price of `top_3gram_flat_c32_1lane`

- **Claim:** `permutation-atlas-valuation` (hold session `fc6e8ead189d`).
- **Status:** frozen before any timing or memory data. Committed and pushed before `run.py` executes; the data commit is a child of this one.
- **Corrects:** `eeb0fa4e:frontier/atlas/valuations/2026-12-02-batch-audit-and-opencells-price.md`, whose independent review (`frontier/atlas/valuations/2026-12-02-opencells-price-review.md`) found that protocol §3's instrumented-versus-uninstrumented comparison ran each binary in its own seven-repeat loop, with no cross-binary interleaving or order record, and that tracked scratch is not a full memory boundary. That receipt, its raw files and its verdicts stay unchanged. This is a fresh cell, not a rerun to reverse anything: the `v2_back_trie_mlp4` guard failure (`bab8ae27`) remains binding and no constructor is changed.
- **Default source pin:** the `mibz2` checkout this directory is committed in (recorded as `mibz2_head` in `data/environment.txt`, with `src/`, `Cargo.toml` and `Cargo.lock` clean). Performance-input fingerprint at freeze: `a3608a9babf26a8bebe07d3f11048afc05b7ae1665c9303965333878dfdeac4e` (origin/master `7234284b`, unchanged since `#1943`). A different fingerprint at data time voids comparability with that fingerprint; the receipt then records the fingerprint it actually measured.
- **Scope:** valuation diagnostic only. Zero edits to `src/`, root `Cargo.toml`, `bench/workstation-queue.txt` or any acceptance/release gate. Does not set `reviewed: true` in `frontier/atlas/catalog.json`; an independent review of the merged receipt does that or declines it.

## 1. Corpus, population, arms

Unchanged from `eeb0fa4e`'s protocol §1–§2: `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` (SHA-256 `82f65ace…c29915`, 431 blocks); the 233 `Open`-admitted primary blocks; the held-out last 116 (104,398,845 BWT rows; the stream decodes to 104,396,034 bytes). The four timing arms (`prod_stream_open`, `prod_block_open`, `prebuilt_top3gram_flat_c32_1lane`, `online_top3gram_flat_c32_v2`), their in-process order-reversed interleaving, `WARM` warm-up, `EVICT64` 64 MiB flush, counter invariants and poison-prefilled per-block exactness assertions are byte-for-byte the immutable harness code (`src/main.rs` here is that file plus two new subcommands, `export` and `mem`, that the timing path does not call).

## 2. Binaries and the alternating schedule (the correction)

- Four binaries from this source with `--locked`, `rustc` as recorded: `baseline_uninst`, `baseline_inst` (`--features ideal-construction`), `native_uninst`, `native_inst` (`RUSTFLAGS=-C target-cpu=native`). SHA-256 of each in `data/binaries.sha256`.
- **Rounds R = 8, in-process repeats = 3 per regime** (finite budget fixed here: 32 processes, 24 samples per arm per binary per regime). Round r runs, in fresh processes, the sequence `baseline_inst, baseline_uninst, native_uninst, native_inst` when r is even and its reverse when r is odd, so within each build the instrumented binary runs first in exactly 4 of 8 rounds. Every process is pinned with `taskset -c 2`; no other workload is started by this session during the run.
- `data/schedule.tsv` persists round, position, build, instrumentation, UTC start/end, load average before/after and exit status for every process; `data/raw/r{round}_{build}_{inst}.tsv` holds every raw repeat.

## 3. Exactness gate (before any timing)

`export` (baseline instrumented binary) re-runs the harness's stream and 116 poison-prefilled block assertions, writes the repacked held-out stream and `OpenCells`'s decode of it. `run.py` then requires the decode to equal `bzip2 -dc` of the same stream byte-for-byte and records both SHA-256 digests and lengths (`data/exactness/exactness.txt`). Any mismatch stops before timing. Every timed repeat additionally asserts `construct_admitted = 116`, `construct_refused = 0`, `walk_lanes + walk_fallback = 116` (instrumented binaries).

## 4. Validity, quantities and frozen formulas

- **Cell** = (build, regime) for `baseline`/`native` × `WARM`/`EVICT64`. A cell is **VALID** iff, for both binaries, `max/min <= 1.25` over all 24 samples on `prod_stream_open` wall and on `prod_block_open` C+E (phase `C+E` for the instrumented binary, outer wall for the uninstrumented one), with all counter invariants and zero non-zero exits. Otherwise **VOID**, preserved verbatim, no price drawn from it.
- Medians over all 24 samples: `T_total` (uninstrumented `prod_stream_open` wall); `C0`, `E0` (instrumented `prod_block_open` phase medians), with stream-phase medians as cross-check; `E_pre` (uninstrumented `prebuilt` wall; the instrumented binary's value reported beside it); `v2` `C`, `E_hot` and outer `C+E` wall (uninstrumented).
- **Instrumentation overhead, paired:** per round, `rho_r = median(inst block wall) / median(uninst block wall)` from the two processes of the same build in that round; `rho = median_r rho_r`, reported with min, max and the count of rounds above 1. The same for `T_total`. Disclosed if `|rho - 1| > 3%`.
- **Charged phases (always applied):** `C0* = C0 / rho`, `E0* = E0 / rho`.
- **Required saving:** `g = 0.02 × T_total` (5% sensitivity also tabulated).
- **Primary conditional additive room:** `Cmax = C0* + E0* − E_pre − g`; also `Cmax_hot = C0* + E0* − E_hot − g` and the uncharged `C0 + E0 − E_pre − g`. Speedup needed by `v2` = `v2 C / Cmax`. Single-thread, this host only; never a parallel wall prediction or adoption bar.

## 5. Full memory boundary

After timing, `mem` runs once per arm per build (uninstrumented binaries, fresh process, same CPU pin) with glibc fixed to `MALLOC_MMAP_THRESHOLD_=65536 MALLOC_TRIM_THRESHOLD_=0 MALLOC_TOP_PAD_=0 MALLOC_ARENA_MAX=1`, so allocations of 64 KiB or more are fresh mappings and are not satisfied from memory the loader freed. After loading, it resets the kernel watermark (`/proc/self/clear_refs` ← `5`), allocates every arm structure inside the window, processes all 116 blocks once and records `VmHWM − reset watermark` (KiB): the arm's full resident peak including maps, scratch, output buffer and allocator capacity actually touched. `prod_stream_open` includes its 104 MB output; `prebuilt` reports the consumption window with all 116 maps resident (and the maps' resident size as `rss_before` of that window minus the post-load RSS). Online `peak_bytes` for any later record is the `online_top3gram_flat_c32_v2` increment, compared with `prod_block_open`'s increment from the same build. Memory runs are untimed and use the fixed allocator settings only for measurement.

## 6. Disposition rules

- **PRICE CANDIDATE** for a cell: exactness PASS, cell VALID. The receipt reports all four cells and their `Cmax`; `catalog.json` is not edited for prices or records in this PR.
- If fewer than four cells are VALID, the VALID ones are reported as candidates and the VOID ones preserved; no repeat run is added after seeing data.
- Every raw file, the schedule, environment (`lscpu`, THP, glibc, `rustc -Vv`, load averages) and binary digests go under `data/` with `MANIFEST.sha256`.
