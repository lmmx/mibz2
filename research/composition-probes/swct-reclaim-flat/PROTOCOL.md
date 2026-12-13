# Frozen Experimental Protocol: Sparse-Word Bitmask-Split Tour (`SWCT`) + Unique-Ownership Reclaiming-Compacting Flat (`RC-Flat`)

**Investigation:** `decoder-composition--swct-reclaim-flat`  
**Mechanisms:** `bitmask-split-sparse-word-tour`, `unique-owner-reclaiming-compact-flat`  
**Base pin:** `origin/master` `cfcee379725c8af1d0a185522785f54496b1ec8e`  
**Safety & isolation:** `#![forbid(unsafe_code)]` on all new/modified overlay code; zero edits to repository `src/`, public APIs, or defaults. All binaries compile into `target/swct-reclaim-flat/` with `-Copt-level=3 -Ccodegen-units=1 -Clto=fat` and `--cfg feature="pooled-division"`.

---

## 1. Research Question & Hypotheses

PRs #3070 and #3072 established that Immediate Flat Spelling (`Flat`) and 96-anchor Absorbing-Sentinel Touring (`Tour`) have super-additive CPU complementarity (`FT/S = 0.899–0.931`, 45/45 paired wins over unmodified stock `S`), while PR #3073 proved that `Dictionary::contents` on `LONG` words (`>= 17 B`) is cache-load-bearing (deduplicating 39.2% of `LONG` bands and keeping `self.spelling` L2-resident at 43.5 KiB/block) and that bounded-slab quantum decoupling (`QD_8_4K_A64_Q128`) fails (`1.010x` CPU). Meanwhile, Seat D's physical intervention (`2026-12-12-1607-physical-issue.md`) showed that `Tour` increased DRAM traffic in all 6 paired i9 comparisons and that `BzReader`'s single serial scanner caps 8-worker wall savings when worker CPU drops below the scanner floor.

Two physical barriers block adopting `FT`:
1. `Tour`'s `96 × Vec<u16>` tape retains **`2,168–2,220 KiB/worker`** (`+17.4 MiB` at 8W) and reads/writes `2.00 B/step` (`228 KiB/block` avg), while Phase 2 executes a `widths[w]` load, `len == LONG` branch, and `16 B` `inline16[w]` lookup/store for every step even though **~82% of all steps are 1-byte literals (`w < 256`)**.
2. `Flat` retains a **`512 KiB/worker`** append-only tape (`313 KiB` live, `6.5×` stock) filled mostly with dead intermediate concatenations, expands `inline16` `1.74×` (`16.5 -> 28.7 KiB` avg, `60.8 KiB` max, overflowing 32 KiB L1d), and loses `-30%` induction gains when paired with `lanes::walk`.

This investigation tests two genuinely distinct, composable mechanisms:

- **Mechanism A — `SWCT` (Sparse-Word Bitmask-Split Tour):**
  - Replaces `96 × Vec<u16>` with **one hard-capped flat paged pool** (`PAGE_STRIDE = 2048 B`, `PAGE_USABLE = 2032 B` with `16 B` safe trailing slack, capped at `MAX_PAGES = 192` = **`384 KiB/worker`**, falling back cleanly to `lanes::walk` if exceeded).
  - Encodes each `Q`-step lane quantum (`Q in {32, 64}`) in **branchless, escape-free bitmask-split form**: `[n_steps: u8][mask: u32/u64][contiguous literal u8s][contiguous non-literal u16s (w - 256)]`.
  - Phase 1 encoding is 100% branchless (`is_word = usize::from(w >= 256)`), eliminating branch mispredictions on the random 82%/18% literal/word stream while shrinking tape traffic from `2.00 B/step` to `~1.32 B/step` (`~150 KiB/block` avg, L2-resident).
  - Phase 2 iterates **only over the ~18% set bits of `mask`** via `trailing_zeros()`, bulk-copying runs of consecutive literals via a single 16-byte copy (`<= 16 B`) or slice copy (`> 16 B`) with **zero `widths[]` or `inline16[0..256]` lookups**.
  - **Action-Class Split Table (`SWCT-Act`):** Because `SWCT` handles literals directly from the literal byte stream, non-literal words (`len >= 2`) are partitioned by computational action into three contiguous code ranges assigned in one `O(bands)` pass:
    1. `short7` (`2..=7 B`): packed `u64`/`[u8; 8]` (`7 payload bytes + len` in byte 7, **half the L1d footprint of `[u8; 16]`** and 8-byte stores, zero `widths[]` lookup).
    2. `mid15` (`8..=15 B`): packed `[u8; 16]` (`15 payload bytes + len` in byte 15, zero `widths[]` lookup).
    3. `LONG` (`>= 16 B`): `(start: u32, len: u32)` (`8 B` descriptor pointing into L2-resident `self.spelling`, terminal byte already included or direct).
    - Eliminates `inline16[0..256]` (`-4 KiB` L1d) and eliminates the `widths[]` dependent load chain completely.

- **Mechanism B — `RC-Flat` (Unique-Ownership Reclaiming-Compacting L2-Resident Flat):**
  - Exploits the exact **Unique-Ownership Theorem** of `FlatElim::eliminate`: every live node in the side-0 doubly-linked list owns its dynamic tape slice exclusively (`refcount == 1`), and every `put(x, y)` immediately kills at least one operand (`x` when `aw < bw`, `y` when `aw > bw`, both when `aw == bw` or `x == y`).
  - Runs `Flat` inside a small **L2-resident `128 KiB` tape** (`4×` smaller than `Flat`'s `512 KiB`, fitting half of 256 KiB L2, 17-bit offset + 15-bit inline length up to 32,766 B) using:
    1. **O(1) LIFO in-place append & tail rewind**: when the dead left operand sits at the top of the tape, append the right operand directly in place with zero re-copy; when a dead operand ends at `stop`, rewind `stop`.
    2. **Zero-extra-allocation in-place live-list compaction**: if `stop + need > cap`, collect `(offset, node_id)` for live side-0 nodes into already-allocated empty `self.bands`, sort by ascending offset, and compact live words downward via `copy_within` (strictly non-overlapping because `write_pos <= old_pos`). Clean fallback to stock `induced` if genuinely live bytes exceed `cap`.
  - **Selective `LONG`-only dedup at `seal()`**: skips all short-word (`len < 16`) `pairs` and `contents` hashing, and deduplicates only the `~459` `LONG` bands/block using a `4 KiB` stack hash table (`[u32; 1024]`, zero heap allocation), preserving `LONG` deduplication (`-39.2%` `LONG` codes) and optionally compacting unique `LONG` words (with terminal byte appended) into `<= 70 KiB` L2-hot `self.spelling`.

---

## 2. Corpus & Exactness Contract (Pre-Timing Gate)

- **Primary corpus:** Pinned `wikidata.bz2` (`SHA-256 = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196` raw bytes) verified against `wikidata.raw` (`SHA-256 = 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
- **Timed workload:** Resident `×4` concatenation (`1,724` blocks, `838,800,784` decoded bytes, ordered little-endian `u64` fold `2207528678264994632`), 1 untimed warmup + 1 timed pass per fresh process (`1.68 GB` total decoded per observation).
- **Pre-timing exactness gate (100% required before any timed trial):**
  1. Synthetic edge suite (`test_edge`): empty, 1-byte, single-run, alternating, Fibonacci 500k, long periodic mixed (levels 1 & 9, triggering spirals & `RC-Flat` compaction), doubling 880k, random 300k, all-256-byte, multi-stream, plus forced tight-cap `RC-Flat` compaction stress test (`CAP = 16 KiB` / `32 KiB`) and forced tight-cap `SWCT` fallback stress test.
  2. Malformed-stream parity: 45 truncated, bit-flipped, and corrupted-CRC streams across `seq`, `bz_w2`, and `pool_w2` must match unmodified stock `U` identically on `Ok`/`Err`.
  3. Full Wikidata `×4` byte-for-byte parity against `wikidata.raw` across every arm and route (`seq`, `bz_w3`, `pool_w3`).

---

## 3. Experimental Design & Arms

### Stage 0: Structural Census & Parameter Screen (`x1` Wikidata, exact counters)
Measure exact structural invariants before timing:
- `SWCT` bytes/step, peak bytes/block, peak pages/block, literal-run length histogram (`run == 0`, `1..=16`, `> 16`, `mask == 0` full-literal quantums) for `Q = 32` vs `Q = 64`.
- `RC-Flat` peak live bytes during elimination, LIFO in-place hit rate, compaction count per block at `CAP in {64, 96, 128} KiB`, `LONG`-only dedup hit rate, and post-seal `spelling` live bytes.
- Action-class code histogram (`short7` `2..=7 B`, `mid15` `8..=15 B`, `LONG` `>= 16 B`) and exact L1d table size vs stock `C` and `Flat`.

### Stage 1: Fast Screen on `seq` (5 balanced rounds, Wikidata `×4`)
Arms (all zero-unsafe, isolated scratch builds):
- `U`: Unmodified stock binary (separate clean build, zero overlay hooks).
- `C`: Same-binary control (stock `ExprStore` + `lanes::walk`).
- `FT`: Reference `Flat` (`512 KiB`) + `Tour` (`96 × Vec<u16>`, `2.22 MB/worker`) from PR #3072.
- `R`: `RC-Flat` (`128 KiB` + `LONG`-only dedup) + stock `lanes::walk` (tests whether L2-resident `RC-Flat` + compact action table rescues standalone Flat on `lanes::walk`!).
- `S32`: Stock `ExprStore` + `SWCT` (`Q = 32`, `u32` mask, single capped paged pool).
- `S64`: Stock `ExprStore` + `SWCT` (`Q = 64`, `u64` mask, single capped paged pool).
- `RS`: `RC-Flat` + best `SWCT` (`Q = 32` or `64`, plain `NoLit-Inline16`).
- `RSA`: `RC-Flat` + best `SWCT` + `ActionSplit` (`short7` 8B / `mid15` 16B / `LONG` 8B, zero `widths[]` array!).

### Stage 2: Full Multi-Route Paired Confirmation (7 balanced randomized rounds, Wikidata `×4`)
Routes: `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `bz_w8` (default `4*W` slots + `bz_w8_s16` at `2*W` slots), `pool_w1`, `pool_w2`, `pool_w3`, `pool_w8`.
Arms: `U`, `C`, `FT` (reference), plus the best `SWCT` / `RC-Flat` / `RSA` winners from Stage 1.
Metrics per observation: `os.wait4` process CPU (`ru_utime + ru_stime` in ms, primary steal-immune metric on shared VM), timed-pass `/proc/self/stat` CPU ticks, `wall_ms`, `VmHWM` (peak RSS KiB), `minflt`, retained per-worker capacities (`tour_cap`, `spelling_cap`, `inline_cap`, `edges_cap`), and tour bytes written.

### Stage 3: Quiet Per-Stage & Per-Thread `schedstat` Dissection (3 reps)
Measure exact `Pass1+OutQ`, `Induce`, `Wire`, `Walk Phase 1` (chase + encode), `Walk Phase 2` (spell), `RLE1+CRC`, plus per-thread `schedstat` (`scanner`, `workers`, `main`, `magic`) on `seq`, `bz_w2`, `bz_w3`, `bz_w8`, `pool_w3`, `pool_w8`.

---

## 4. Frozen Decision Rules

- **D1 (Tour tape & RSS reduction):** Pass iff `SWCT` cuts retained per-worker tour capacity from `2,168 KiB` (`FT`) to **`<= 384 KiB`** (`>= 5.5×` reduction), cuts tour tape byte traffic by **`>= 25%`**, and keeps `8W` peak RSS **`<= 1.03× U`** on `bz_w8` (and **`<= 1.05× U`** on `pool_w8`), vs `FT`'s `1.11×`/`1.19×`.
- **D2 (Flat tape & L2 residency):** Pass iff `RC-Flat` cuts `Flat`'s retained `spelling` capacity from `512 KiB` to **`<= 128 KiB`** (`4×` reduction) with **`0` Wikidata fallbacks** and post-seal live `spelling <= 75 KiB` (matching stock L2 residency).
- **D3 (CPU preservation / improvement vs `FT` and stock `U`):**
  - Primary win over unmodified stock `U`: `RSA/U` (or `RS/U`) median process CPU **`<= 0.935`** across `seq`, `bz_w1..w3`, and `pool_w1..w3` (matching or beating `FT`'s `-6%..-10%` CPU gain) with `>= 6/7` paired wins.
  - Retention vs `FT`: `RSA/FT` (or `RS/FT`) median process CPU **`<= 1.005`** (preserves or improves upon `FT`'s CPU while slashing `> 2.1 MiB/worker` of retained memory and `> 30%` of tour tape traffic!).
- **D4 (Public `BzReader` vs `decode_pooled` truth):** Report exact crossover $W^* = T_{\text{work}}/T_{\text{scan}}$ and `bz_w8` vs `pool_w8` wall/CPU/RSS honestly without claiming unmeasured i9 wall gains.
- **No production `src/` edit or i9 queue submission** is part of this research probe; any candidate passing D1–D3 is reported with an exact physical-i9 follow-on specification.
