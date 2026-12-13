# Protocol: Priority-Follower Regenerable Ring Tour & Shared-Workspace Dual-Domain SplitFlat

**Investigation:** `decoder-composition--priority-ring-tour-split-flat`  
**Mechanisms:** `priority-follower-regenerable-ring-tour`, `dual-domain-split-flat-shared-workspace`  
**Repository `src/`:** Unmodified. All experimental arms compile into an isolated scratch tree under `target/priority-ring/` with `#![forbid(unsafe_code)]`, `-Copt-level=3 -Ccodegen-units=1 -Clto=fat`, and `--cfg feature="pooled-division"`.

## Research Question

PRs #3070 and #3072 proved that `Flat × Tour` (`FT`) delivers a super-additive `-7%..-10%` process-CPU reduction over unmodified stock `S` across `seq`, public `BzReader`, and `decode_pooled`, by decoupling Phase-1 dependent edge chasing from Phase-2 sequential emission. However, `FT` fails physical adoption on two concrete costs (PR #3070/#3072 and Seat D's `2026-12-12-1607-physical-issue.md`):
1. `Tour`'s `96 × Vec<u16>` allocates **`2.22 MiB/worker`** (`17.8 MiB` at 8 workers, pushing 8W RSS to `1.09×–1.20×` and spilling `+430 MB/pass` of tour tape to DRAM).
2. `Flat` retains **`512 KiB/worker`** (`313 KiB` live, overflowing 256 KiB L2) because dead intermediate strings and undeduplicated `LONG` words remain in `spelling`, and expands `inline16` `1.74×` (`16.5 -> 28.7 KiB` avg, `60.8 KiB` max).

Can two materially different, mutually-exclusive workspace-sharing mechanisms preserve `FT`'s `-7%..-10%` CPU reduction while collapsing per-worker memory growth by `>= 85%`?

1. **Priority-Follower Incremental-Retirement Ring Tour (`PriorityRingTour`):**
   - Stores tour codes in a **strictly bounded L2-resident page ring** (`512 B` pages = `256 u16` codes, or `384 B` pages = `256` branchless `12-bit` packed codes; exact `8 × 32`-code quantum alignment, LIFO hot-page free-list, zero `out` chunk-permute/shift, zero `96 × Vec<u16>`).
   - Tracks `head_seg` (starting at `root = anchor 0`) and immediately assigns the true cycle frontier (`prefix_tip`) to the next free lane, spelling contiguous completed prefixes linearly into `out[d..]` in clean bursts (`>= 16` pages) and recycling their pages onto the LIFO free-list.
   - **Theoretical buffering bound:** Under $L$ full-MLP lanes with 1 prefix frontier, peak unretired fraction obeys the ODE $B_{\max}(L) = (1 - 1/L) - (\ln L)/L$ ($40.3\%$ at $L=4$, $53.5\%$ at $L=6$, $61.5\%$ at $L=8$, i.e. $\approx 140\text{ KiB}$ avg on Wikidata in `u16` and $\approx 105\text{ KiB}$ in `12-bit`).
   - **Strict memory ceiling policies** (zero allocation above `CAP`):
     - `EvictRegen`: evict the largest completed non-head segment down to an 8-byte checkpoint `(follower, steps)` and regenerate evicted chains in parallel 8-lane bursts when `head_seg` arrives; if `head_seg` itself ever fills the entire ring, stream-spell `head_seg`'s accumulated pages directly into `out[d..]` mid-segment.
     - `AdaptiveThrottle`: when free pages drop below a reserve, temporarily park non-frontier lanes at the absorbing sentinel so `head_seg` drains a prefix burst (zero edge re-chases).
2. **Dual-Domain `SplitFlat` Sharing the Same Bounded Workspace (`SharedWS`):**
   - Short words (`len < 16`) stay as packed `u128` shift-OR payloads in the dead `edges` arena (never touching `workspace` or `spelling`).
   - Long words (`len >= 16`) concatenate directly into the **mutually-exclusive shared workspace** (used by `SplitFlat` in Phase B, then recycled as `PriorityRingTour`'s page ring in Phase D) with zero binary DAG and zero DFS stack.
   - At seal time: only `LONG` bands (`25%` of bands, `81.3%` of output bytes) run `Dictionary::contents` dedup and compact contiguously into `self.spelling` (`~43.5 KiB` live, L2-resident, eliminating `FLAT_LONG` extra-byte handling in Phase 2); short bands (`75%` of bands) skip full `spelling_hash` (testing `NoShortDedup` vs fast 1-probe `len <= 4` short dedup).

## Exactness & Safety Gate (Pre-Timing)

Before any timed benchmark:
1. `#![forbid(unsafe_code)]` on all new/overlay modules; `git diff src/` empty.
2. `cargo test --lib open::` passes 100% on the overlay tree (including exhaustive arrow checks and B5 arbitrary-column tests).
3. `test_edge` passes 100% byte-exact on valid/edge streams (including a forced ring-eviction & single-segment mid-stream flush test) and 100% Ok/Err parity on 45+ damaged/truncated/corrupt streams across `seq`, `bz_w2`, `pool_w2`.
4. Full Wikidata `×4` (`838,800,784` B, `1,724` blocks, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, fold `2207528678264994632`) verified byte-for-byte against independent Python `bz2.decompress` for every arm across `seq`, `bz_w3`, `pool_w3`, with exact `932/932` Open admissions and `0` fallbacks.

## Arms & Routes

- **Reference binaries:**
  - `S`: Unmodified stock `origin/master` binary (zero overlay code).
  - `FT`: Reference PR #3070/#3072 `Flat (512 KiB)` + `96-Vec Tour (2.22 MiB)` compiled directly (no runtime-switch penalty).
- **Candidate arms (compiled cleanly without runtime-branch overhead where needed, plus unified census/diag binary):**
  - `PR128`: `PriorityRingTour` (`L=8, N=96, u16, CAP=128 KiB, EvictRegen`) + `SplitFlat` (`NoShortDedup`).
  - `PR192`: `PriorityRingTour` (`L=8, N=96, u16, CAP=192 KiB, EvictRegen`) + `SplitFlat` (`NoShortDedup`).
  - `PR128_P12`: `PriorityRingTour` (`L=8, N=96, 12-bit packed, CAP=128 KiB, EvictRegen`) + `SplitFlat` (`NoShortDedup`).
  - `PR128_TH`: `PriorityRingTour` (`L=8, N=96, u16, CAP=128 KiB, AdaptiveThrottle`) + `SplitFlat` (`NoShortDedup`).
  - `PR192_SF4`: `PriorityRingTour` (`L=8, N=96, u16, CAP=192 KiB, EvictRegen`) + `SplitFlat` (`FastShort4Dedup`).
  - `SF4_LANES`: Standalone `SplitFlat` (`FastShort4Dedup`) on stock 4-lane `lanes.rs` (tests standalone rescue without Tour).
- **Routes:** `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `bz_w8`, `bz_w8_s16` (`slots=2*W`), `pool_w1`, `pool_w2`, `pool_w3`, `pool_w8`.
- **Metrics:** Balanced randomized paired rounds (`5` rounds primary screen + `7` rounds confirmation on top candidates vs `S` and `FT`); steal-immune process CPU (`ru_utime + ru_stime` and timed ticks), wall time, peak RSS (`VmHWM` / `ru_maxrss`), minor page faults, retained per-worker capacities, eviction/regeneration counts, and quiet stage + per-thread `/proc/thread-self/schedstat` dissection.

## Frozen Decision Rules

- **R1 (Speed retention):** Candidate PASSES if paired process CPU beats unmodified stock `S` by `>= 5.0%` (`<= 0.950× S`, winning `>= 5/5` or `>= 6/7` rounds) on `seq`, `bz_w3`, and `pool_w3`, retaining `>= 70%` of `FT`'s CPU reduction over `S`.
- **R2 (Physical memory collapse):** Candidate PASSES if retained per-worker tour+spelling+workspace capacity drops `>= 85%` vs `FT` (`<= +256 KiB/worker` net over `S`) AND peak RSS stays `<= 1.04× S` on `bz_w8` and `<= 1.06× S` on `pool_w8`.
- **R3 (Standalone `SplitFlat` rescue on `lanes.rs`):** `SF4_LANES` PASSES only if it beats unmodified stock `S` (`<= 0.985× S` CPU, `>= 4/5` wins) across `seq`, `bz_w3`, `pool_w3` with `<= 1.02× S` RSS.
- **R4 (Public `BzReader` honesty):** Report exact `BzReader` scanner saturation and `slots=2*W` interaction; make zero physical i9 throughput claims from VM timings.
