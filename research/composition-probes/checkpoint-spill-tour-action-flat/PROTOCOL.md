# Protocol: Bounded Checkpoint-Spill Collective Tour (`CheckTour`) and Action-Split Selective-LONG Flat (`SplitFlat` / `SplitDAG`)

- **Investigation:** `decoder-composition--checkpoint-spill-tour-action-flat`
- **Mechanisms:** `checkpoint-spill-collective-tour`, `action-split-excursion-flat`
- **Base pin:** `origin/master` (`ece864ec` / `cfcee379`)
- **Safety & Scope:** `#![forbid(unsafe_code)]`; zero edits to repository `src/`, public APIs, defaults, or workstation queue. All overlays compile into an isolated scratch tree under `target/checktour/build/` with Rust `1.99.1`, `-Copt-level=3 -Ccodegen-units=1 -Clto=fat`, `--cfg feature="pooled-division"`.

## Research Questions

1. **Q1 (Action-Split Excursion Factorization on `lanes::walk`):** Does separating the trailing retained byte `c` into `inline16[w][8]` (`FLAT_LONG`) and deduplicating `LONG` excursions *before* `c` into a compact L2-resident `self.spelling` (`<= 48 KiB`), combined with zero-hash `pairs`-only short dedup (`SplitFlat` and zero-tape `SplitDAG`), eliminate standalone `Flat`'s `+16.2%` walk penalty on stock 4-lane `lanes::walk`?
2. **Q2 (Continuous `CheckTour` Memory-vs-CPU Pareto Frontier):** Does a strictly capped L2-resident paged absorbing-sentinel tour (`CAP ∈ {0, 64, 128, 256} KiB`, `512`-code = `1 KiB` pages) with lazy-pressure frontier-chain page recycling and 8-byte regenerable anchor-checkpoint spill (re-evaluated collectively by 8 counted sentinel-free lanes writing directly into exact non-overlapping slices of `out`) preserve `Flat × Tour`'s `-6%..-10%` CPU reduction while eliminating `Tour`'s `2.22 MB/worker` tape bloat and cutting tape read/write traffic by `>= 4×`?
3. **Q3 (Public Decoder Transfer & Physical Cost):** Do the surviving `CheckTour × SplitFlat / SplitDAG` compositions retain their paid CPU wins and `<= 1.03×` stock RSS inside actual public `BzReader` (`W ∈ {1, 2, 3, 8}`, `slots ∈ {4*W, 2*W}`), `seq`, and `decode_pooled` (`W ∈ {1, 3, 8}`), while respecting the serial-scanner saturation boundary identified in PRs #3070/#3072 and `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md`?

## Arms

### Controls & Baselines
- `U`: Unpatched stock `mibz2` binary (zero overlay code).
- `C`: Same-binary control (`Stock Induce` + stock 4-lane `lanes::walk`).
- `F`: Naive `Flat` (`512 KiB` flat tape, no dedup) + stock 4-lane `lanes::walk`.
- `T`: `Stock Induce` + `Tour96` (`96 × Vec<u16>`, `2.22 MB/worker` tape).
- `FT`: Naive `Flat` + `Tour96`.

### Action-Split Dictionary Builders (tested on `lanes::walk` and `CheckTour`)
- `SplitDAG` (`SD`): Stock `edges`-resident DAG (`0 B` extra tape RSS), suffix-separated `LONG` excursion sharing via `rule[3]` memo + excursion-byte hash dedup in dead `edges`, `pairs`-only short dedup (no short `spelling_hash`).
- `SplitFlat` (`SF`): Immediate flat elimination into dynamically-grown `flat_scratch` (no expression DAG, no DFS stack), suffix-separated `LONG` excursion dedup compacted into L2-resident `self.spelling` (`<= 48 KiB`), `pairs`-only short dedup in dead `edges`.
- `SplitFlat-NoPairs` (`SF0`): Same as `SF` with `pairs` disabled on short words (isolates the causal value of 3-instruction `pairs` dedup on short words).

### Bounded Checkpoint-Spill Collective Tour (`CheckTour`)
- `CT0`: `CAP = 0 KiB` (pure regenerable 8-byte/segment checkpoint skeleton; Pass 1 8-lane absorbing-sentinel chase computes `follower` and `seg_bytes`; Pass 2 collective 8-lane counted direct-to-`out` emission in `Q = 64` stack micro-batches).
- `CT64` / `CT128` / `CT256`: Strictly capped `64 / 128 / 256 KiB` flat paged pool (`64 / 128 / 256` `1 KiB` pages), zero `word_len` lookup on resident segments, lazy-pressure frontier-chain drain to `out` with page recycling, and non-stalling spill to 8-byte regenerable checkpoints + collective 8-lane direct-to-`out` re-evaluation for spilled segments only.

### Arm Matrix
- **Stage 1 (Exactness + Structural Census + Quiet `seq` Screen, 14 arms):**
  `U`, `C`, `F`, `T`, `FT`, `SD_L`, `SF_L`, `SF0_L`, `CT0`, `SF_CT0`, `SF_CT64`, `SF_CT128`, `SF_CT256`, `SD_CT128`, `SD_CT256`.
- **Stage 2 (Paired Multi-Route Public-Decoder Confirmation, up to 8 selected arms + controls):**
  Selected winners from Stage 1 plus `U`, `C`, `T`, `FT`, evaluated in balanced randomized rounds across `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `bz_w8` (`slots = 4*W` and `2*W`), and `pool_w1`, `pool_w3`, `pool_w8` on Wikidata `×4`.

## Frozen Exactness Gate (Must Pass 100% Before Timing)

1. **Edge & Malformed Suite (`test_edge`):** Every arm passes byte-exact parity on 12 valid synthetic streams (including empty, 1-byte, single-run, alternating, Fibonacci 500k, periodic mixed levels 1 & 9, doubling 880k, random 300k, all-256-byte, multi-stream, and forced-spill high-`m` blocks where `m > CAP` at 64/128/256 KiB) and exact `Ok`/`Err` parity on 45 damaged/truncated/corrupt-CRC streams across `seq`, `bz_w2`, `pool_w2`.
2. **Wikidata `×1` / `×4` Byte Parity:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196` B, raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`; `×4` = `1,724` blocks, `838,800,784` B, ordered little-endian `u64` fold `2207528678264994632`). Byte-for-byte check against independent Python `bz2.decompress` on every tested arm before timing.

## Frozen Decision Rules & Compute Budget

- **Primary host-invariant metric (shared 2-vCPU VM):** Steal-immune paired process CPU (`ru_utime + ru_stime` microseconds and `/proc/thread-self/schedstat` `run_ns`), paired peak RSS (`VmHWM`), exact per-worker retained capacities (`tour`, `spelling`, `flat_scratch`, `inline16`, `edges`), exact tape read/write traffic (bytes written + read per block), and spill rates (`spilled_segs`, `spilled_visits`). Wall times are reported alongside runqueue wait (`schedstat` `wait_ns`) and never cited without CPU attribution.
- **Success criteria:**
  - **D1 (`lanes::walk` rescue):** `SF_L` or `SD_L` beats unpatched stock `U` (`<= 0.985× U` process CPU, winning `>= 4/5` paired rounds) with `<= 1.03× U` RSS and zero walk regression (`walk <= 1.02× C`).
  - **D2 (`CheckTour` Pareto breakthrough):** A strictly capped `CheckTour` arm (`<= 256 KiB` tour cap) composed with `SplitFlat` or `SplitDAG` retains `>= 75%` of `FT`'s CPU saving over unmodified stock `U` (and beats `T` on CPU), cuts retained tour capacity by `>= 8×` (`<= 256 KiB` vs `2,220 KiB`), cuts tape R/W traffic by `>= 2×` vs `Tour96` (or keeps `<= 1.04× U` RSS at `bz_w8` and `pool_w8`), and passes all exactness/malformed gates.
  - **D3 (STOP / Scoped Obstruction):** If no bounded `CheckTour` or `SplitFlat`/`SplitDAG` variant clears D1/D2, record the exact physical cost accounting (regeneration CPU cost vs tape R/W traffic vs `SplitFlat` compaction cost) and emit a scoped obstruction verdict without modifying `src/` or queueing an i9 run.
- **Finite budget:** At most 5 balanced rounds for Stage 2 confirmation (`<= 25` min wall total on the shared 2-vCPU VM), zero edits to `src/`, zero physical i9 dispatches.
