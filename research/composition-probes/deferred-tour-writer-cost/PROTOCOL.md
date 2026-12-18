# Protocol: Deferred-Tour Writer Cost (`decoder-composition--deferred-tour-writer-cost`)

**Status:** Frozen before any timing run.  
**Base pin:** `origin/master` @ `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b` (#3612 Qbase production port).  
**Scope:** VM diagnostic and working prototype only. Zero edits to `src/`, `Cargo.*`, queue, or 0.5.33 release files. Zero i9 spend.

## 1. Question

#3622 (`research/composition-probes/qbase-wall-budget`) showed that on Wikidata ×4 (838,800,784 B) total work — not scheduler idle — sets the wall after the deferred interval tour (`Qbase`), and priced the destination write path on a VM worker at:
- spelling into the destination: **0.35 ns/B (17%)** — ~3× the `memcpy` store floor (`0.12–0.14 ns/B`);
- first-touch 4 KiB page faults: **0.33 ns/B (16%)** (relocating faults does not remove zeroing cost);
- CRC tiles: **0.05 ns/B (2.5%)** — reads back each 32 KiB tile from `dst`.

Can we make the deferred-tour writer (`src/open/out_tail_tour/program.rs`) do substantially less work on Wikidata ×4 through the full-buffer Rust `decode_parallel` direct call (`attempt_budget`, fallback charged) by:
1. **Reducing instruction-translation work in `Program::spell`:** replacing the 16-code `low[32]`/bitmask/variable-trip loop and GLIBC `memcpy` calls on `LONG` words (which produce ~81% of decoded bytes on Wikidata) with a hoisted-bounds 2×-unrolled spelling loop and inline 32B/16B `LONG` copy (tested in both safe Rust and with the B5-audited `spell_codes_until_long` + `copy_long_slice` primitives); and/or
2. **Avoiding reading back newly written output for CRC:** spelling into an L1-hot 8 KiB staging tile and flushing 64-byte-aligned chunks to `dst` in one single-pass fused PCLMULQDQ CRC + regular (`_mm_store_si128`) or non-temporal (`_mm_stream_si128`) store loop so `dst` is strictly write-only?

## 2. Control and Candidate Arms

All arms are staged from `git archive c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b` into isolated temporary directories by `stage.py`, using identical compiler flags, identical destination allocation (`demand_zero::try_zeroed(shape.capacity)` — no huge-page hints or prefaulting in headline comparisons), and the identical benchmark driver (`dtwc.rs`).

| Arm | Name | Description | Safety |
| --- | --- | --- | --- |
| `Q` | Control (unchanged Qbase) | Unchanged `c85b6d2c5c5f` `Program::emit` + `Program::spell` + 32 KiB tile `crc::update_with`. | Unchanged |
| `A` | `direct-safe-inline-long` | Safe Rust (`#![forbid(unsafe_code)]`) replacement of `Program::spell`: 2×-unrolled `((l0 \| l1) & 0x80) == 0` direct lookup + inline 32B/16B `LONG` copy straight to `dst`; unchanged 32 KiB tile `crc::update_with`. | `#![forbid(unsafe_code)]` |
| `B` | `direct-hoisted-inline-long` | Uses B5-audited `spell_codes_until_long` (hoisted bounds, 2×-unrolled, zero-check short-word inner loop) + `copy_long_slice` (inline 32B/16B `LONG` copy) writing straight to `dst`; unchanged 32 KiB tile `crc::update_with`. | B5-documented `unsafe` |
| `C` | `tile-fused-crc-reg` | Spells via `spell_codes_until_long` + `copy_long_slice` into an L1-hot 64B-aligned 8 KiB staging tile (`TILE_FLUSH = 8192`, `TILE_CAP = 12352`), then flushes 64B multiples to 16B-aligned `dst` in one fused PCLMULQDQ CRC + `_mm_store_si128` loop (zero reads from `dst`; exact fallback on non-CLMUL and huge `LONG` words). | B5-documented `unsafe` |
| `D` | `tile-fused-crc-nt` | Identical to `C`, except the fused flush uses non-temporal `_mm_stream_si128` to 16B-aligned `dst` + `_mm_sfence()` at block end (zero reads from `dst` and zero cache allocation/writeback pollution from `dst`). | B5-documented `unsafe` |

At most one post-screen refinement arm (`R`) may be tested within the finite budget if the 5-arm screen isolates a specific remaining bottleneck (e.g., inlining `LONG` inside the hoisted loop without `ChunkHit` return/re-entry, or adjusting tile/store width). Any refinement arm is recorded separately and never overwrites the frozen 5-arm comparison.

## 3. Exactness and Safety Gates (Mandatory Before Timing)

Every arm must pass all of:
1. **Byte-exact full-corpus decode:** `attempt_budget` on Wikidata ×4 (`838,800,784 B`, x1 corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) matches `mibz2::decode` byte-for-byte across all 4 copies at `W = 1` and `W = 4`, with **932/932** deferred-tour programs accepted (zero silent fallbacks).
2. **Full unit and edge-case suite:** `cargo test --release --lib` passes all tests in every staged arm, plus targeted differential tests added in the staged test harness covering:
   - unaligned destination pointers (`dst` start offsets `0..=31`);
   - short/boundary block lengths (`0..=256`, `4095..=4128`, `8191..=8256`, `32767..=32800`);
   - count-only zero-length edited codes (`widths[w] == 0`);
   - huge `LONG` words exceeding `TILE_CAP`;
   - malformed inputs (truncated streams, single-bit flips in payload and CRC) refusing identically to `Q`.
3. **B5 memory safety:** Every `unsafe` block states its exact pointer, length, alignment, disjointness, and dictionary-index preconditions and how `Program::capture` / `Program::emit` enforce them.

## 4. Measurement Design

- **Host-local lock:** Every heavy VM build and every complete matched benchmark sweep holds `/tmp/mibz2-antigravity-1001-heavy.lock` via `flock`.
- **Builds:** Both `default` (`cargo build --release`) and `JCC-32B` (`RUSTFLAGS="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp" cargo build --release`) to guard against x86 branch-alignment traps.
- **Primary paired benchmark:** `n = 9` interleaved rounds across all 5 arms (cyclic rotation of arm order per round: round `r` runs arms shifted by `r mod 5`), running uninstrumented binaries on fresh destinations (`demand_zero::try_zeroed`, NO prefaulting, NO huge-page hints):
  - **Primary cell:** `W = 4` workers on Wikidata ×4 (full VM concurrency), both `default` and `JCC-32B`.
  - **Work-per-byte cell:** `W = 1` worker on Wikidata ×4, both `default` and `JCC-32B`.
  - **Metrics per sample:** complete-call `api_ms` (around `attempt_budget` with fallback charged), `user_s`, `sys_s`, `cpu_s = user_s + sys_s`, `minflt`, and per-arm peak RSS (`VmHWM` in fresh single-arm process).
- **Diagnostic decomposition (separate instrumented pass, never used as headline):**
  - Exact census of the 932 Wikidata ×4 deferred-tour programs: code counts (`< 256`, short `>= 256`, `LONG`), byte shares, `i == prev` redundant `low` copies, `mask == 0` groups.
  - Isolated `finish` (`Program::emit`) time at `W = 1` (fresh and `PREFAULT=1` diagnostic only, to separate spelling/CRC compute from 4 KiB page faults without counting prefaulting as a speedup).
  - Disassembly (`objdump -d`) verification of the hot loops in `Q` and candidate arms.

## 5. Frozen Decision Rule

Compute paired log-ratios `ln(arm / Q)` across the `n = 9` interleaved rounds, reporting geometric mean ratio and 95% t-interval (`df = 8`).

- **PROTOTYPE-WIN:** Passes all exactness/safety gates AND achieves on `W = 4` (fresh destination):
  - `api_ms` geometric mean ratio **`<= 0.960`** (`>= 4.0%` faster full call) with upper 95% CI `< 0.985` in **BOTH** `default` and `JCC-32B`;
  - `cpu_s` geometric mean ratio **`< 0.970`** in **BOTH** `default` and `JCC-32B` (real work removed);
  - `minflt` within `±1%` of `Q` and peak RSS (`VmHWM`) `<= 1.010×` `Q`.
- **MARGINAL-WIN:** Passes all exactness/safety gates AND upper 95% CI `< 1.000` on `W = 4` `api_ms` and `cpu_s` in **BOTH** `default` and `JCC-32B`, with `api_ms` geometric mean ratio in `(0.960, 0.990]`, `minflt` within `±1%`, peak RSS `<= 1.010×` `Q`.
- **DECISIVE-STOP:** Any arm whose 95% CI on `W = 4` `api_ms` or `cpu_s` straddles `1.000` or exceeds `1.000` in either `default` or `JCC-32B`, or fails exactness/RSS/fault invariants.

## 6. Finite Budget

- Elapsed wall budget: 90 minutes.
- Heavy VM CPU budget: 15 CPU minutes across builds and paired runs.
- Zero i9 workstation spend, zero production or 0.5.33 release edits.
