# Protocol: Action-Partitioned SWAR Spelling, Exact-Offset Collective Evaluation, Disjoint-Lifetime Shared-Arena / Regenerable Zero-Tape Touring, and `LONG`-Compacted `Reclaim-Flat`

**Investigation:** `decoder-composition--action-collective-regen-tour`
**Mechanism:** `action-partitioned-swar-collective-regen-tour`
**Base pin:** `origin/master` `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`
**Branch:** `research/action-collective-regen-tour`
**Draws on:**
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/flat-spelling-tour-factorial` (PR #3072)
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/pool-vs-reader-regime` (PR #3070)
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md` (Seat D physical intervention)
- PR #3073 (`research/open-four-lane-shared-actions`) census and negative results on standalone bounded-slab `QD_8` and `L2`/`L6`.

## 1. Bounded Research Question

Can executable mathematical and architectural inventions that directly attack the physical costs of `Flat × Tour` — specifically:
1. **Prefix-Shared `LONG`-Compacted `Reclaim-Flat` (`SL-Flat`)**: zero-DAG, zero-DFS `FlatElim` into a transient scratch arena, followed at `seal()` by **459-probe `LONG`-prefix-only direct-mapped deduplication** into a compact L2-resident `spelling` buffer (`<= 43.5 KiB`) while discarding all dead intermediate and short bytes,
2. **Disjoint-Lifetime Time-Multiplexed Shared-Arena Paged Tour (`TM-Pool`)**: replacing `Tour`'s `2.22 MB/worker` `96 × Vec<u16>` tape with ONE flat fixed-page (`512 B` = `256` `u16` codes) arena that **shares the exact same `Vec<u8>` worker scratch buffer** as `FlatElim` (disjoint lifetimes: induce writes scratch, walk writes pages),
3. **Action-Partitioned Code Space & 4-Code SWAR Literal-Run Bypass (`SWAR-Lit`)**: segregating codes monotonically into `[0..256)` self-executing literals (eliminating `inline16[0..256]` = 4 KiB L1d), `[256..long_base)` inline shorts (eliminating `len == LONG` branches), and `[long_base..)` prefix-shared `LONG` spans (eliminating `LONG` `inline16` slots = 4.4 KiB L1d), plus 4-code `u64` SWAR literal-run emission (`(q & 0xFF00_FF00_FF00_FF00) == 0`),
4. **Exact-Offset Collective `K`-Region Direct-to-`out` Evaluation (`Col-4`)**: accumulating exact fragment byte lengths during Phase 1 drain (`~3.6 KiB` L1d table), verifying `total_bytes == n` up front, and evaluating 4 independent contiguous regions of the tour collectively in lockstep directly into disjoint `split_at_mut` slices of `out`,
5. **Implicit Zero-Tape Regenerable Collective 8-Lane Tour (`Regen-Tour`)**: storing ZERO tour code tape (`96 × 8 = 768 B` for `(follower, frag_bytes)` only) and regenerating codes on-the-fly in `Q=32` L1d mini-batches across 8 independent fragments directly into pre-computed disjoint `out` slices, and
6. **No-Short-Dedup Stock `Elim` DAG (`NSD-Open`)**: ablating short-word deduplication removal vs DAG elimination,

preserve or exceed `Flat × Tour`'s `-6%..-10%` process CPU win over unmodified stock `S` inside `seq`, public `BzReader` (`w1, w2, w3, w8` + `slots=2*W`), and `decode_pooled` (`w1, w2, w3, w8`), while slashing per-worker scratch from `2.68 MiB` (`FT_Ref`) to `<= 0.55 MiB` (keeping 8-worker `BzReader` RSS `<= 1.03× S` and `decode_pooled` RSS `<= 1.05× S`)?

## 2. Exact Invariants & Scope

- **Repository `src/` untouched.** All overlay code compiles in an isolated scratch directory under `target/acrt/build/` with `#![forbid(unsafe_code)]`, `rustc 1.99.1`, `--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat --cfg feature="pooled-division"`.
- **Zero runtime switch tax:** every arm compiles as its own standalone static binary with compile-time specialization (`--cfg arm="..."`), matching unmodified stock `S` identically.
- **No production `src/` edit and no physical i9 dispatch** from this investigation (VM diagnostic & architectural discovery only).

## 3. Experimental Arms (7 Compile-Time Specialized Binaries)

| Arm | Induction | Spelling Residency | Tour Storage | Phase 2 Evaluation |
|---|---|---|---|---|
| `S` | Unmodified stock `Open::induced` | `~43.5 KiB` (`96 KiB` cap) | `80 KiB` (`4×4K` slabs + tails) | Stock 4-lane `lanes::walk` |
| `FT_Ref` | PR #3072 `Flat` (`512 KiB` bump, no dedup) | `~313 KiB` (`512 KiB` cap) | `~2,220 KiB` (`96 × Vec<u16>`) | 1-stream `Tour` |
| `SLF_Pool` | `Reclaim-Flat` (459-probe `LONG`-prefix dedup) | `<= 43.5 KiB` (L2-resident) | Shared `~480 KiB` (`TM-Pool` reuses `Flat` scratch) | 1-stream `Tour` |
| `SLF_Action` | `Reclaim-Flat` + Action-Partitioned codes | `<= 43.5 KiB` | Shared `~480 KiB` (`TM-Pool`) | 4-code SWAR Literal-Bypass + Action Dispatch |
| `SLF_Col4` | `Reclaim-Flat` + Action-Partitioned codes | `<= 43.5 KiB` | Shared `~480 KiB` (`TM-Pool`) | Exact-Offset Collective 4-Region Direct-to-`out` + SWAR-Lit |
| `SLF_Regen` | `Reclaim-Flat` + Action-Partitioned codes | `<= 43.5 KiB` | **`768 B`** (ZERO code tape!) | Implicit Regenerable Collective 8-Lane Direct-to-`out` + SWAR-Lit |
| `NSD_Action` | Stock `Elim` DAG + **No-Short-Dedup** (`LONG`-only dedup) | `~43.5 KiB` | `~480 KiB` (`SlabPool`) | 4-code SWAR Literal-Bypass + Action Dispatch |

## 4. Pinned Corpus & Exactness Gate (Pre-Timing Gate)

- **Primary corpus:** pinned `wikidata.bz2` (`11,854,933` B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), concatenated `×4` in memory (`47,419,732` B compressed, `838,800,784` B decoded, `1,724` blocks, ordered little-endian `u64` fold `2207528678264994632`). Independent single-copy raw reference `wikidata.raw` (`209,700,196` B, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`) produced by Python `bz2.decompress`.
- **Mandatory pre-timing exactness gate (must pass 100% before any timing run):**
  1. Full byte-for-byte parity against `wikidata.raw` on `×4` (`838,800,784` B) across `seq`, `bz_w2`, and `pool_w2` for all 7 arms.
  2. Edge-case & malformed-stream suite (`test_edge` across all arms): empty, 1-byte, single-run, alternating, Fibonacci 500k, long periodic mixed (levels 1 & 9), doubling 880k, random 300k, all-256-byte, multi-stream, plus >= 45 truncated/corrupt/bit-flipped streams verifying identical `Ok`/`Err` parity with stock `S` across `seq`, `bz_w2`, and `pool_w2`.
  3. Exact engagement parity: all 233 Open blocks per copy (`932` per `×4`) admitted into the experimental path with `0` unexpected fallbacks and exact visit counts (`106,270,324` on `×4`).

## 5. Measurement Plan & Finite Budget

Because the 2-vCPU Xeon VM may experience concurrent peer load, **paired process CPU** (`os.wait4` `ru_utime + ru_stime` in ms AND timed-pass `/proc/self/stat` ticks) plus **exact per-thread `/proc/thread-self/schedstat` run ns** are the steal-immune primary work metrics, paired alongside **wall ms**, **peak RSS (`VmHWM`)**, **`minflt`**, and **exact worker scratch capacities**.

- **Stage 0 (Exact Structural & Action Census on `×1`):** Measure exact literal (`< 256`) visit share, 4-literal SWAR run hit rate, `Reclaim-Flat` compacted `spelling` bytes vs stock `43.5 KiB` vs `Flat` `313 KiB`, `TM-Pool` peak arena bytes vs `FT_Ref` `2,220 KiB`, and per-stage (`Pass1+OutQ`, `Induce`, `Wire`, `Phase1 Route`, `Phase2 Spell`) ns dissection across all 7 arms.
- **Stage 1 (7-Arm `seq` Screen, 5 balanced randomized rounds = 35 fresh-process trials, `×4`):** Every trial runs 1 untimed warmup + 1 timed pass (`1.68 GB` decoded/process).
- **Stage 2 (Multi-Route Public `BzReader` & `decode_pooled` Confirmation, 5 balanced randomized rounds):** Top candidates + `S` + `FT_Ref` across `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `bz_w8`, `bz_w8_s16` (`slots = 2*W`), `pool_w1`, `pool_w2`, `pool_w3`, `pool_w8`.
- **Finite budget:** <= 350 timed trials total; stop cleanly and report frozen verdicts upon completing Stage 0–2.

## 6. Frozen Decision Rules

- **D1 (`Reclaim-Flat` + `TM-Pool` Footprint & CPU Preservation):** PASS if `SLF_Pool` or `SLF_Action` preserves `>= 85%` of `FT_Ref`'s process CPU saving vs `S` (i.e. `CPU/S <= 0.945` when `FT_Ref/S ~ 0.92`) while cutting combined worker scratch (`spelling + tour`) by `>= 4×` vs `FT_Ref` and holding `bz_w8` peak RSS `<= 1.04× S` (and `<= 1.00× S` at `bz_w8_s16`).
- **D2 (Shared-Action `SWAR-Lit` Value):** PASS if `SLF_Action` beats `SLF_Pool` on `seq` process CPU by `>= 1.0%` (`SLF_Action/SLF_Pool <= 0.990`, `>= 4/5` rounds) AND reduces `inline16` L1d footprint by `>= 25%`.
- **D3 (Collective `K=4` Region Evaluation):** PASS if `SLF_Col4` beats `SLF_Action` on `seq` Phase-2 `spell` ns AND total process CPU (`<= 0.990`, `>= 4/5` rounds); otherwise record the exact cache/overhead price of collective multi-region spelling.
- **D4 (Implicit Zero-Tape Regenerable Tour):** PASS if `SLF_Regen` (`768 B` tour state) beats unmodified stock `S` on process CPU (`<= 0.970`) with `<= 1.01× S` RSS; otherwise record the exact fully paid cost of regenerating `edges` vs `TM-Pool`.
- **D5 (`NSD_Action` vs `SLF_Action` Induction Attribution):** Quantify exact split of `Flat`'s induction gain between eliminating short-word dedup (`NSD_Action`) vs eliminating the `Elim` DAG (`SLF_Action`).
- **D6 (Public `BzReader` vs `decode_pooled` Retention):** Confirm whether the winning compact construction retains its worker CPU win and low RSS inside public `BzReader` (`bz_w1..w3`, `bz_w8`, `bz_w8_s16`) and `decode_pooled` (`pool_w1..w3`, `pool_w8`), explicitly accounting for `BzReader`'s serial scanner floor (Seat D).
