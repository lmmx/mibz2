# Protocol: Co-Located 64-Bit Direct-Payload Transitions (`Edge64`) & Unified `u64`-Backed `u128` Inline-15 Compact-`LONG` Flat Induction

**Investigation:** `decoder-composition--edge64-co-located-flat-walk`  
**Mechanisms:** `colocated-edge64-direct-payload-walk`, `unified-u64-inline15-compact-long-flat`  
**Base pin:** `origin/master` `cfcee379725c8af1d0a185522785f54496b1ec8e`  
**Safety & Scope:** `#![forbid(unsafe_code)]` across all new and overlay code; zero edits to repository `src/`, public APIs, or shipping defaults. All binaries build in an isolated scratch workspace under `target/edge64-flat/`.

## Research Question

Can co-located 64-bit direct-payload transitions (`Edge64`: `next_j` + `1..=5 B` direct inline bytes + `6..=16 B` `(code, len)` + direct `LONG` `(start, wlen)`, eliminating `lens[]` lookups on 100% of visits and `inline16[]` lookups on all `1..=5 B` and `LONG` visits) unified with a single-buffer `u64`-backed `u128` inline-15 compact-`LONG` Flat elimination (`CompactLongFlat`: zero `512 KiB` flat tape, zero `1.75 MiB` `Fixed64kSoa`, preserved `43.5 KiB` L2-resident `LONG` deduplication, zero `2.22 MB` tour tape):

1. Rescue standalone `Flat` on bounded-slab walks (where raw `Flat` failed in PR #3072 F1 due to `inline16` and `spelling` L1d/L2 bloat)?
2. Break PR #3073's quantum-decoupled (`QD`) L1d dictionary-contention barrier by carrying direct payload bytes in a `512 B`–`1 KiB` stack micro-batch?
3. Preserve a substantial fraction of `Flat × Tour` (`FT`)'s worker CPU reduction (`-6%..-10%`) inside sequential `OpenCells`, the actual public `BzReader::parallel`, and archived `decode_pooled`, while cutting `FT`'s `+2.58 MiB/worker` memory overhead by `~3×` (staying well within the physical `<= 1.08×` RSS gate at 8 workers)?

## Pinned Inputs & Exactness Gates (Pre-Timing, Mandatory)

- **Primary real corpus:** Pinned Wikidata (`bench/wikidata.json`), `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` blocks, `233` Open-admitted), reference `wikidata.raw` SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf` (`209,700,196` B; `×4` = `838,800,784` B, `1,724` blocks, ordered `u64` fold `2207528678264994632`).
- **Pre-timing exactness requirements (100% pass before any timing counts):**
  1. Synthetic edge, periodic, slab-crossing, long-word, multi-stream, and malformed/corrupt/truncated stream parity suite (`test_edge`: 11 valid + 45 damaged streams across every arm and `seq`, `bz_w2`, `pool_w2`).
  2. Full byte-for-byte parity on Wikidata `×4` against `wikidata.raw` across every arm and every tested route (`seq`, `bz_w1`, `bz_w2`, `bz_w3`, `pool_w1`, `pool_w2`, `pool_w3`).
  3. Isolated `cargo test --lib open::` passing 100% on the overlay crate.
  4. Exact engagement invariants: `932/932` Open admissions on Wikidata `×4`, `0` unexpected fallbacks.

## Arms (All Fully Paid End-to-End)

- `U`: Unpatched stock `master` binary (independent layout/overlay control).
- `C`: Same-binary stock control (`endpoint.rs` DAG + `Dictionary` + 4-lane `lanes.rs`, `u32` edges).
- `FT`: PR #3072 reference `Flat` (`512 KiB` tape) + 96-anchor 8-lane absorbing-sentinel `Tour` (`2.22 MB` `Vec<Vec<u16>>` tape).
- `CF`: `CompactLongFlat` (unified `u64`-backed `u128` inline-15 + `LONG`-only deduped Flat, no short-word dedup) on stock 4-lane `u32` `lanes.rs`.
- `CF_SD`: `CompactLongFlat` + 1-probe `u128` short-word direct-mapped dedup (`4 KiB` L1 table) on stock 4-lane `u32` `lanes.rs`.
- `E64_4`: `CompactLongFlat` + co-located `Edge64` 4-lane bounded-slab walk (`16` anchors, `4 KiB` slabs, zero `lens[]`, zero `inline16[]` on `1..=5 B` & `LONG`).
- `E64_QD4`: `CompactLongFlat` + `Edge64` 4-lane absorbing-sentinel micro-batched walk (`Q=16`, `512 B` `u64` stack batch, `32` anchors, `4 KiB` slabs).
- `E64_QD8`: `CompactLongFlat` + `Edge64` 8-lane absorbing-sentinel micro-batched walk (`Q=16`, `1 KiB` `u64` stack batch, `64` anchors, `2 KiB` L1-fitting slabs = `16 KiB` total slabs).
- Optional Stage 2 rescue arm(s) (e.g. `E64_HYB` `m`-adaptive cache-resident hybrid or refined `Edge64` variant) frozen and added to this record only if Stage 1 dissection identifies a distinct bottleneck.

## Staged Budget & Frozen Decision Rules

- **Stage 1 (Census + 5-round balanced `seq` screen + 3-rep `diag` stage split):**
  - Exact 233-block structural census of `1..=5 B`, `6..=16 B`, and `>= 17 B` visits/codes/bytes and `Edge64` vs `Edge32` capacity.
  - 5 balanced randomized rounds on `seq` (Wikidata `×4`, fresh process per observation, measuring `os.wait4` process CPU, `/proc/self/stat` ticks, `schedstat` ns, wall ms, `VmHWM` RSS, `minflt`) + quiet 3-rep stage dissection (`Pass1+OutQ`, `Induce`, `Wire`, `Walk`, `Other/RLE1+CRC`).
- **Stage 2 (Targeted architectural rescue, at most 1 bounded round of 5 reps on `seq`):**
  - Only if Stage 1 reveals an actionable, distinct physical bottleneck (e.g. `m`-threshold L2/L3 crossover, `SLAB` size, `Q` batch size, or `6..=16 B` short dedup).
- **Stage 3 (7-round balanced multi-route confirmation across all 7 routes + quiet 3-rep per-thread `schedstat`):**
  - Selected winning arm(s) vs `U`, `C`, and `FT` across `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `pool_w1`, `pool_w2`, `pool_w3` (Wikidata `×4`), plus `bz_w8` (`slots = 16` vs `32`) RSS & CPU check.
- **Frozen Decision Rules (VM diagnostic only; no i9 dispatch or `src/` production change):**
  - **E1 (`CompactLongFlat` rescue of standalone `Flat` on `lanes.rs`):** PASS if `CF/C` or `CF_SD/C` process CPU `<= 0.960` (`>= 4/5` rounds) AND `CF/U <= 0.980` with `spelling` cap `<= 96 KiB` (eliminating `Flat`'s `512 KiB` tape).
  - **E2 (`Edge64` co-located walk vs stock `lanes.rs`):** PASS if best `E64_*` beats `C` on `Open Walk` AND total process CPU `<= 0.950` (`>= 5/7` rounds on `seq` and `>= 5/7` on `bz_w2`/`pool_w2`) with `VmHWM` ratio `<= 1.050` at `bz_w3` (well below `FT`'s `1.0772` at `bz_w3` and `1.1256` at `pool_w3`).
  - **E3 (`Edge64` preservation of `FT` gain at bounded memory):** PASS if best `E64_*` achieves `>= 70%` of `FT`'s worker-CPU saving over `C` while reducing per-worker retained scratch overhead by `>= 60%` relative to `FT` (`+2.58 MiB/worker`).
  - **E4 (Public `BzReader` vs `decode_pooled` retention):** Quantify whether `E64_*` / `CF_*` retains worker-CPU gains across `bz_w1..3` and `pool_w1..3` without worsening scanner preemption or `minflt`.
  - If neither E1 nor E2 meets its gate on Stage 3 confirmation, record a clean **SCOPED STOP** with full exact stage attribution and elimination-vs-moving table.
