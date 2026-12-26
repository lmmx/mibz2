# Orthogonal Active Ten-Worker Scratch-Footprint Investigation (PLAN — frozen before census)

Date: 2026-12-26
Base: `d870a2a50` (`origin/master`, v0.5.38 + queue updates)
References read:
- `claude/loving-goodall-dg1hv3` at `54b17ed5` (2 KiB shared frame pool, `LEDGER.md`, `BOUNDS.md`, `TRAFFIC.md`, `replay/README.md`, `data/stage-pools-v2.txt`, `data/arena-replay.txt`, `data/scratch-pages.txt`)
- PR #4114 (`daae1146a`): A2 separate page tape i9 readback (**STOP**, x4 `1.0044 [1.0019, 1.0069]`, jcc32 `1.0042 [1.0011, 1.0073]`, traffic `+151 MB [+127, +175]`, reads `+172 MB [+154, +190]`, writes `-21 MB`, 0.5.38 baseline `3.269 GB` = `1.421 GB R + 1.842 GB W`)
- PR #4106 (`c57a5706`): `b2v9` cheap strip constructor (3-pass `Split-F-Merge`, fixed `[u32; 65536]` / `[[u32; 4]; 16384]` views, zero new `unsafe`, `max_nodes/most` 0.851 wiki / 0.874 h06)
- Prior STOPs in `frontier/dead-ends.tsv` (incl. `packed-word16`, `compact-flat`, `narrow-links`, `fill-free-construction`, `program-retained-ranks B`/bucketq, `wired-link-encoding`, `nested-strip-composition`, `revisit-copy-tour`, `settle-then-install`, `owned-huge-first-touch`)

## Explicit exclusions (will NOT build or propose)
- Rebuilding the 2 KiB shared frame pool (`54b17ed5`)
- Reopening A2 (separate page tape / dropping `rep stosb` fill)
- Filling dead scratch (`claim/`)
- `clflush` / flush-behind / streaming stores
- Huge pages (`2 MiB`)
- SMT / worker lifecycle changes
- Short-block separate-buffer sizing (parked `#3987`)
- Production edits, merges, heavy CI, or i9 dispatch

## Research question
Where does an active `Plan` → `Finish` pipeline in `0.5.38` unnecessarily materialize full-width or full-size intermediate data before its last use, **orthogonally** to the 2 KiB shared frame pool and A2's `rep stosb` fill? Which exact smaller representations, bounded transient views, consumer-side rematerializations, or eliminations of genuinely redundant state across `Plan`/`Finish` actually reduce the **active working set** (not just allocation capacity) and clear a constructor-first price ceiling calibrated to the ten-worker L3 cliff and physical traffic ledger?

## Candidate mechanisms (invented before census)
- **M1 (Compact Page Tape, `Plan → Finish`):**
  - M1a: Byte-stream / escape coding (`< 248` or `< 255` in 1 B, wider in 2–3 B)
  - M1b: Per-quantum `(low_u8[G], mask, high_u8[popcnt])` bitmap-tagged stream written directly inside `chase_pages` (`G = 16` or `32`) — skips `Program::spell` unpacking and preserves SIMD literal fast-path
  - M1c: Direct `u12`/`u13`/bit-packed stream (if `W` fits)
  - M1d: Segment-tail packing (eliminate `N = 96` half-empty 512 B page tails = ~24 KiB/Program in stock, ~96 KiB/Program in 2 KiB frame pool!)
  - Also test **hybrid M1b+M1d** and note **rep stosb** hazard: MUST preserve existing `Buffer.pre` zero-fill or keep writes on already-claimed memory (never repeat A2's separate unzeroed allocation!).
- **M2 (Compact Word Dictionary, `Plan → Finish`):**
  - M2a: Drop dead literal slots `0..256` (`4 KiB`/Program)
  - M2b: Replace `slots: Vec<[u8; 16]> + widths: Vec<u8>` (`17 B/code`) with `desc: Vec<u32>` (`off: 24b | len: 8b`) + compact padded byte slab (`4 B/code + sum(short_len)`), preserving single 16 B unrolled overstore
  - M2c: Probe-based or larger `long_table` dedup (current `LONG_TABLE = 1024` is direct-mapped with no probing!) + reclaim/avoid dead bytes in `Program.long` (including `interval_rle` edit waste) + prefix/suffix/substring sharing audit
- **M3 (Bounded Transient `FlatSlice` Elimination Arena, `Plan` only):**
  - Measure `tape.stop` vs surviving word bytes vs true live peak bytes after each elimination step
  - Evaluate compacting/freelist/generation-bounded tape vs consumer-side rematerialization from compact DAG at `seal` (check overlap with `b2v9` and prior `schur-strip-complement` / `endpoint.rs` DAG)
- **M4 (Compact `RankQueues`, `Plan` only):**
  - Measure `CHUNK = 1008, STRIDE = 1024` (2 KiB/chunk!) partial-chunk waste across active bytes, `free_offset`, and `SPARE = 512 KiB`
  - Evaluate smaller `CHUNK` (`504/512`, `252/256`, `126/128`, `63/64`) and **delta-coded queues** (`r[i+1] - r[i]` distribution!) — keeping `program-retained-ranks B` (`bucketq`) STOP distinct (we measure active working-set lines, not allocator CPU alone)
- **M5 (Redundant State Across `Plan`/`Finish` & `Kernel`/`Buffer`):**
  - M5a: `r.strips` (`ranks.rs:348`, 635 KiB reserved, 149 pages touched) copied verbatim into `o.edges[..3*ns]` (`open.rs:767`) — swap/write directly
  - M5b: `Program.arena.next_page` + `Program.segments` (linked page IDs) elimination if tape is packed sequentially per segment/block
  - M5c: `edges` sizing `5*ns + 4*(3*ns+3)` vs actual peak nodes and header-reuse overlap (`b2v9` overlap accounted explicitly)
  - M5d: `Kernel::inline16/lens/spelling` vs `Program` pool (`W + live_queued` = 53 buffers!) — measure multi-epoch high-water ratchet/growth
- **M6 (Guard / Non-Open Fallback `mtf.rs:934` `Buffer.pre`):**
  - Measure actual `ll.len()` and `runs.len()` on the non-Open blocks of `wikidata.bz2`, distinct blocks, `text-x8.bz2`, `random.bz2`, `records.bz2`, `onebyte.bz2`
- **M7 (Tiled `ranks::bitmaps`, `Plan` only):**
  - Replace full-block `f.lit` + `f.one` (`m_syms / 4` B, 125 pages) with L1-resident window (e.g. 4 KiB = 512 B `lit` + 512 B `one`) during `ranks::front`

## Calibration and decision rules (frozen before measurement)
- **Price model:** Anchor to PR #4114 (`0.5.38` x4 10T fresh: `127.09 ms`, `1.421 GB R + 1.842 GB W = 3.269 GB`, `2.09 M` zeroed lines -> `+2.69 M` reads when unzeroed, `22 [12, 32]` load-stall cycles/line, `13 [6, 21]` net cycles/line, `4.89 GHz`).
- **L3 cliff exchange rate (`replay/README.md`):** ~`630` DRAM lines/block per `64 KiB` of active working set per worker (`~9.8` lines/block per KiB/worker) near the 10-worker cliff; report both **random-victim** (best match to #4114's levels) and **LRU/QLRU** brackets, and discount for #4114's `rep stosb` caveat!
- **Constructor-first price ceiling:** For each candidate, compute:
  1. `active_bytes_saved` (per block & 10-worker concurrent live set, distinguishing **active touched bytes** from **reserved capacity**)
  2. `dram_lines_saved` (range across random / QLRU / LRU from trace replay on real block mix)
  3. `gross_wall_ceiling_ms` at `10–33 cycles/line` (4.89 GHz, 10T)
  4. `added_cpu_cost_ms` (measured locally or tightly bounded for producer + consumer + extra memory/branches)
  5. `net_ms = gross_wall_ceiling_ms - added_cpu_cost_ms`
  6. **Stop rule:** Stop any mechanism whose `net_ms` upper bound is `<= 0` ms, whose added work exceeds its gross ceiling, that repeats a historical STOP without a new premise, or that regresses exact output, malformed/CRC parity, or peak memory.
- **Exactness parity:** Byte-identical output on `wikidata.bz2` (all 233 Open blocks + short blocks), `wikidata-distinct` (`c06.bin` + held-out `c03.bin`/`c07.bin`), and guard corpora (`random.bz2`, `records.bz2`, `text-x8.bz2`, `onebyte.bz2`), plus malformed-input / CRC parity and multi-epoch growth check.
- **Prototype rule:** Build prototype(s) **only** for viable survivors clearing the constructor-first price ceiling. Store as separate patch(es) and distinct origin branch(es); zero production edits to `master`.
