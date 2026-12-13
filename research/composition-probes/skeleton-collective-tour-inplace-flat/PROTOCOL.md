# Frozen Experimental Protocol: Two-Level Skeleton Collective Touring & Linear-Ownership In-Place Flat Spelling

**Investigation:** `decoder-composition--skeleton-collective-tour-inplace-flat`  
**Mechanisms:** `two-level-skeleton-collective-tour`, `linear-ownership-inplace-flat-spelling`, `residency-hybrid-skeleton-flat-router`  
**Base commit:** `origin/master` `e78dad843053b7cc7f9e03add59fc19fc8e70cb2`  
**Constraint:** `#![forbid(unsafe_code)]`; zero modifications to repository `src/`, `Cargo.toml`, or defaults. Every arm compiles in an isolated scratch directory (`target/skel-tour/`) with identical compiler flags (`rustc`, `--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat --cfg feature="pooled-division"`).

## 1. Research Questions

1. **H1 — Linear-ownership in-place tail-extending Flat elimination (`IPF_Bare`, `IPF_LongComp`, `IPF_ActionShare`):**
   - In `FlatElim`, every elimination step `put(word(x), word(y))` overwrites a uniquely owned operand (`x` when `aw <= bw`, `y` when `aw > bw`) or deletes `x == y`. Does in-place tail extension (`a + m == tape.stop`) plus dead-tail reclamation materially cut `Flat`'s live spelling footprint (`313 KiB` -> target `<= 0.70x`) and byte-copy volume with zero hashing and zero DAG?
   - Does compacting only surviving `LONG` bands (`>= 16 B`, ~459/block) via a `4 KiB` L1d generation-tagged `LONG`-only table (`IPF_LongComp`, zero short-word dedup) restore L2 spelling residency (~`43.5 KiB`) and rescue standalone `Flat` inside stock 4-lane `lanes.rs`, or does un-deduplicated `inline16` L1d overflow still defeat standalone `Flat` on `lanes.rs`?
   - Does sharing the `LONG` spelling action across bands with the same `node_word` and distinct terminal bytes `a` (`IPF_ActionShare`) improve over `IPF_LongComp` inside decoupled touring (contrasting with PR #3073's `L2` negative result inside `lanes.rs`)?
2. **H2 — Zero-tape two-level exact-offset skeleton & collective bounded-region touring (`SK_Direct`, `SK_Window`):**
   - Pass 1 runs an 8-lane absorbing-sentinel census (`N = 96` anchors, `Q = 32` stack batch) writing **zero tape bytes (`0 B`)**, accumulating only `(follower[f], step_count[f], out_bytes[f])` via a `~2 KiB` L1d `word_bytes` table to produce a `1.5 KiB` exact cycle skeleton `(start_row[r], step_count[r], out_offset[r])`.
   - Pass 2 evaluates `8` independent skeleton regions **collectively** using counted, sentinel-free loops (`steps = min_rem.min(Q)`):
     - `SK_Direct`: emits directly into each region's exact final disjoint `out[out_offset[r]..]` via a `512 B` L1d stack batch (`0 B` heap tour tape, zero slabs, zero chunk permute, zero tail shift).
     - `SK_Window`: processes waves of `8` regions through a fixed `32 KiB` L1/L2 wave buffer (decoupling `edges` chase from `inline16 + spelling` inside each wave; `-98.5%` tour RSS vs `2,168 KiB/worker`).
   - What is the exact physical price of the second `edges` chase as a function of per-block `edges` residency (`<= 256 KiB` L2-fit vs `> 256 KiB` L3-fit), and does a cache-resident hybrid router (`HYB`) outperform every pure arm?
3. **H3 — Public `BzReader` vs `decode_pooled` transfer:**
   - Do the winning constructions retain their CPU and RSS advantages end-to-end inside unmodified-API `seq`, public `BzReader::parallel` (`w1, w2, w3, w8`, plus `slots = 2*W`), and `decode_pooled` (`w1, w2, w3, w8`), with full steal-immune process CPU (`rusage` + timed ticks + per-thread `schedstat`), wall, `VmHWM` peak RSS, and `minflt` accounting?

## 2. Corpus & Exactness Gate (Pre-Timing, Mandatory)

- **Primary corpus:** Pinned `wikidata.bz2` (11,854,933 B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 raw bytes). Timed workload: `×4` concatenated in memory (47,419,732 B compressed, 1,724 blocks, 838,800,784 decoded bytes, ordered little-endian `u64` fold `2207528678264994632`).
- **Pre-timing exactness gate (100% required before any timing):**
  - Byte-for-byte parity on `wikidata.bz2` ×1 and ×4 against independent Python `bz2.decompress` (raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`) across every arm and route (`seq`, `bz_w2`, `pool_w2`).
  - Edge/synthetic parity (empty, 1-byte, single-run, alternating, Fibonacci 500k, periodic level 1 & 9 crossing slabs, doubling 880k, random 300k, all-256-byte, multi-stream) and `>= 45` damaged/truncated/corrupt-CRC streams with exact Ok/Err parity across `seq`, `BzReader`, and `decode_pooled`.

## 3. Experimental Stages & Budget

- **Stage 0 (Structural Census & Exactness):** Measure exact `IPF_Bare` tail-extension/reclamation rates, live tape bytes, `LONG`-compacted `spelling` bytes, `inline16` counts, and per-block `edges` L2-fit vs L3-fit distribution across all 233 Wikidata Open blocks. Verify 100% exactness & malformed parity on all arms.
- **Stage 1 (Compile-Time Isolated Arms Screen — `seq`, 5 balanced randomized rounds, ×4 Wikidata):**
  Each arm is compiled as its own zero-dispatch-overhead binary (no shared runtime-flag layout tax!) and paired directly against unmodified stock `S` and reference `FT`:
  - `S`: unmodified stock (`lanes.rs` + `endpoint.rs`)
  - `FT`: reference `Flat` (512 KiB) + `Tour` (96×8 `Vec<Vec<u16>>`, 2.22 MB/worker)
  - `F_IPF_Lanes`: `IPF_LongComp` + stock `lanes.rs` (standalone `Flat` rescue test)
  - `SKD_Stock`: `SK_Direct` (`0 B` tape) + stock `endpoint.rs`
  - `SKW_Stock`: `SK_Window` (`32 KiB` wave) + stock `endpoint.rs`
  - `SKD_IPF`: `SK_Direct` (`0 B` tape) + `IPF_LongComp`
  - `SKW_IPF`: `SK_Window` (`32 KiB` wave) + `IPF_LongComp`
  - `T_IPF`: `Tour` (reference) + `IPF_LongComp` (isolates `IPF_LongComp` vs naive `Flat` inside `Tour`)
  - `T_IPF_Act`: `Tour` + `IPF_ActionShare` (isolates shared-action `LONG` suffix inside `Tour`)
  - `HYB`: Residency-adaptive hybrid router informed by Stage 0/1 L2-vs-L3 per-block measurements (frozen before Stage 2).
- **Stage 2 (Multi-Route Confirmation — `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `bz_w8`, `bz_w8_2w` (`slots=2*W`), `pool_w1`, `pool_w2`, `pool_w3`, `pool_w8`, 5 balanced randomized rounds):**
  Top arms from Stage 1 vs unmodified stock `S` and `FT`, plus quiet 3-rep stage dissection & per-thread `/proc/thread-self/schedstat` attribution.

## 4. Frozen Decision Rules

- **Primary VM discriminator:** Paired steal-immune process CPU (`rusage` `utime + stime` and timed-pass `/proc/self/stat` ticks) against unmodified stock `S`, paired with `VmHWM` peak RSS and `minflt` (wall time reported alongside with `[min, max]` / order statistics and `schedstat` runqueue wait).
- **PASS (worthy of i9 candidate consideration):** Median paired CPU `<= 0.950x S` on `seq` and `pool_w3`/`bz_w3`, winning `>= 4/5` rounds, AND `8W` peak RSS `<= 1.030x S` (`<= 1.020x` on `BzReader`), AND `100%` exactness + malformed parity.
- **PARTIAL / RESCUE:** Clear CPU or RSS separation that validates one mechanism while identifying an explicit physical obstruction (e.g. 2nd `edges` chase L3 miss cost exceeding tape traffic savings above L2 fit).
- **SCOPED STOP:** Arm fails to beat `S` on CPU (`>= 0.985x S`) or exceeds `1.08x S` RSS at 8W; recorded cleanly with exact mechanism explanation and zero `src/` edits.
