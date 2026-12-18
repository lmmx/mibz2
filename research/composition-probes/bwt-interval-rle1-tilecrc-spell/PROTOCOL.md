# Frozen Experimental Protocol: `bwt-interval-rle1-tilecrc-spell`

- **Investigation:** `decoder-composition--bwt-interval-rle1-tilecrc-spell`
- **Mechanism:** `bwt-rank-interval-rle1-tilecrc-bitmask-spell`
- **Base commit (`origin/master`):** `4d9f74d8508caa282f78a20bf35868e036936a99` (shipped default `out-scratch-flat` OSF)
- **Safety:** `#![forbid(unsafe_code)]` across all new and overlay modules; zero edits to repository `src/`. All timed arms compiled as separate zero-dispatch binaries in an isolated scratch build directory (`/tmp/bwt-rle1-peer1/build/`).

## 1. Research Question & Mathematical Mechanisms

Persistent II (`research/foundations/checkpoint-20261215/record/249-budget.md`) measured current OSF worker time on Wikidata x4 as **18.9% spelling + evacuation** (`349.0 ms`), **3.6% `find_runs`** (`66.3 ms`), and **4.5% RLE1 apply + CRC** (`82.7 ms`) — together **27.0% of all worker time** spent delivering already-determined words and undoing sparse RLE1 runs. Persistent III (`2026-12-15-1159-inverse-local.md`, `sparse.rs`) demonstrated that supplying the 12,026 RLE1 edits before the tour (eliminating post-spell `find_runs` and 236 MB of `copy_within`) cuts whole-reader wall time (`0.930x [0.865, 0.999]` supplied), but earning those edits cost `+6.2%` (`0.987x` earned) due to `593,176` multi-hop random `edges[]` chases and `11,226,735` bytes of post-seal `rle::find_runs` calls across all `827,858` bands.

We invent and test two complementary, zero-RSS mathematical/architectural transformations inside OSF's existing lifetime budget:

1. **Interval-Certified Pre-Tour RLE1 Discovery + Fused L2-Hot Tile-CRC:**
   - **Theorem 1 (Free $J(a, 1)$ from Side-0 Strip Scan):** During `FlatSliceElim` side-0 node formation (`out_scratch_flat.rs`), tracking cumulative retained gap width across `first[0..256]` yields the exact retained-rank interval $J(a, 1) = [\text{ret\_start}[a], \text{ret\_start}[a+1])$ for all 256 bytes in $O(\text{ns} + 256)$ with zero extra memory reads.
   - **Theorem 2 (Universal LF/FL Monotonicity):** For *every* byte array $L \in \{0..255\}^n$ (valid BWT or arbitrary corrupted column), $FL$ is strictly increasing on each $F$-bucket, so the infinite forward string $S(r)$ is lexicographically non-decreasing in retained rank $r \in [0, m)$. Thus $J(a, 1) \supseteq J(a, 2) \supseteq J(a, 3)$ are always exact contiguous intervals.
   - **Theorem 3 (Single-Hop $J$-Chain):** Given $J(a, 1) = [\text{lo}_1, \text{hi}_1)$, testing $S(r) \lessgtr aa$ inside $J(a, 1)$ takes **at most one `edges[r]` load** (for literals `code < 256`, compare `y = edges[r] & mask` against `[lo1, hi1)` with zero second chase). Given $J(a, 2) = [\text{lo}_2, \text{hi}_2)$, testing $S(r) \lessgtr aaa$ inside $J(a, 2)$ likewise takes **at most one `edges[r]` load** (`code < 256` compares `y` against `[lo2, hi2)`; `len == 2` compares `y` against `[lo1, hi1)`). Once $[\text{lo}_2, \text{hi}_2)$ and $[\text{lo}_3, \text{hi}_3)$ are obtained per active byte $a$, every band crossing test reduces to an integer range overlap on `edges[dst..dst+span]` with zero chases to `edges[y]`.
   - **Mechanism 1a (Seal-Time In-Register SWAR-`u128` Word Certificate):** At seal time in `out_scratch_flat.rs`, each short word (`2..=16` bytes) is already in a `u128` register; `d = u ^ (u >> 8); q = d | (d >> 8) | (d >> 16)` certifies `no_interior_quartet` and `suffix_run == 1` in register, while deduplicated `LONG` words cache `(has_interior, suffix_run)` in the free upper 16 bits of `long_table[idx]`.
   - **Mechanism 1b (Wire-Time L1-Hot $J(a, 1)$ Exclusion):** During `wire_fwd_edges`, comparing the just-written L1-hot endpoints `(edges[dst] & mask, edges[dst+span-1] & mask)` against `[lo1, hi1)` excludes ~97% of bands and all inactive bytes before any $J(a, 2)/J(a, 3)$ search runs.
   - **Mechanism 1c (Fused L2-Hot Tile-CRC):** Once dictionary edits make `spell_out_u16_v2` / `spell_evac_u32` emit final decoded bytes directly, `find_runs` and `unrle_in_place` disappear completely, and `crate::crc::update_with` runs every 32 KiB tile while the freshly written output is still L1d/L2-hot, eliminating the entire post-walk full-buffer memory pass over `out`.

2. **Register-Packed 16-Code Wide-Bitmask Collective Spelling (Zero Phase-1 Cost, Zero Extra Scratch):**
   - `out_tail_tour.rs` already writes `u16` codes into dead `out` tail pages at zero Phase-1 packing cost.
   - In `spell_out_u16_v2` and `spell_evac_u32`, each 16-code chunk is packed into `low32: [u8; 32]` + `wide_mask: u32` (`bit i = code >= 256`) in registers. Pure-literal chunks (`wide_mask == 0`) commit 16 bytes in one store (`d += 16`), while mixed chunks iterate only over set bits of `wide_mask` (18.4% of steps), copying each literal run via one branch-free 16-byte store from `&low32[prev..prev+16]`. This eliminates 81.6% of `widths[w]` / `slots[w]` lookups and overlapping 1-byte-stride stores without `#3201`'s mispredicted 60/40 SWAR-4 branch or `#3204`'s Phase-1 packing / 512 KiB pool.

## 2. Arms (Matched Zero-Dispatch Separate Binaries)

All arms use Rust 1.99.1 (`RUSTUP_AUTO_INSTALL=0`), `-C opt-level=3 -C codegen-units=1 -C lto=fat`, default features (`out-scratch-flat`) + `pooled-division`:

| Arm | Description |
|---|---|
| `S` | Unpatched stock OSF (`origin/master` `4d9f74d85`) |
| `G_CRC` | Ideal supplied certified hits (pinned-input-only oracle) + dictionary edit + OSF tour + L2-hot Tile-CRC |
| `E_SEP` | Earned Interval-Certified Pre-Tour RLE1 (`J`-chain + Seal-SWAR-`u128` + Wire-$J_1$ filter) + separate contiguous CRC |
| `E_TILE` | Earned Interval-Certified Pre-Tour RLE1 + Fused L2-Hot Tile-CRC inside OSF spelling |
| `W_SPELL` | 16-Code Register-Packed Wide-Bitmask Collective Spelling alone on stock OSF (stock `unrle_in_place`) |
| `EW_FULL` | Full Composition: Earned Interval-Certified Pre-Tour RLE1 + Fused L2-Hot Tile-CRC + 16-Code Wide-Bitmask Spelling |

*(If Stage 1 reveals a recoverable microarchitectural cost in `E_TILE` or `W_SPELL`, one clearly named refinement variant may be added and logged append-only before Stage 2.)*

## 3. Exactness & Safety Verification Gates (Mandatory Pre-Timing)

1. **Exhaustive finite proof check (`finite_check`):** All single-cycle binary columns through $n = 10$, every primary, every retained set containing the primary (`677,022` tuples): 100% agreement between our $J$-chain + SWAR discovery and dense reference hits, and 100% byte-exact substituted output on all accepted tuples.
2. **Pinned Wikidata `x1` & `x4` parity:** `wikidata.bz2` (`11,854,933` B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) decoded to `wikidata.raw` (`209,700,196` B, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`; `x4` = `838,800,784` B, ordered LE64 fold `2207528678264994632`): 100% byte-exact on every arm across `seq`, `bz_w2`, `pool_w2`.
3. **Synthetic edge & malformed-input parity (`test_edge`):** 14 valid edge streams (empty, 1B, single-run, alternating, periodic, off-cycle thick strip, clamped word, `count==0`, `count==255`, overlapping quartets `aaaa`+`a`, next-door `aaaa`+`b`+`bbb`, 900K random, all-256-bytes, multi-stream) + 48 truncated/bit-flipped damaged streams (including `RunUnfinished` and `BlockCrc`): 100% identical bytes, error kind, and partial output vs `S`.
4. **Open kernel unit suite:** `cargo test --release --lib open::` passes on the overlay scratch crate with zero contract failures.

## 4. Measurement Design & Frozen Decision Rules

- **Host:** 2-vCPU x86-64 AVX2 Linux VM (exploratory/diagnostic VM evidence only; never extrapolated as an i9 claim).
- **Routes:** `seq` (single-thread `decode_owned` loop exercising the exact worker path: `runs::front_compact` + `OpenCells::invert_runs` + RLE1/CRC), `pool_w1` (`BzReader::parallel_in_memory_as` 1 worker + caller), `pool_w2` (2 workers + caller), `bz_w2` (`BzReader::parallel` 2 workers).
- **Metrics:** Fresh child process per trial (`1` warmup + `1` timed pass = `1.68 GB` decoded/child). Primary steal-immune work metric: `os.wait4` `proc_cpu_ms` (`utime + stime`); also recorded: timed-pass `/proc/self/stat` ticks, wall `ms`, `VmHWM` peak RSS, `minflt`, and exact byte/fold verification on every trial.
- **Budget:** Stage 0 structural census (1 run/arm on `x1`) + Stage 1 paired screen (5 balanced randomized rounds × 6 arms × `{seq, pool_w2}` = 60 timed children) + Stage 2 paired confirmation (7 balanced rounds × up to 5 arms × `{seq, pool_w1, pool_w2, bz_w2}` = up to 140 timed children) + guard corpora check (`text`, `runs`, `records`, `random`) + stage dissection (`--cfg diag`). Total timed children `<= 250`.

### Decision Rules

- **D1 (Earning Gap Closure):** `E_SEP` must cut `edges[]` query accesses by `>= 5x` (target `< 120,000` vs `sparse.rs`'s `593,176`) and scanned dictionary bytes by `>= 3x` (target `< 3.7 MB` vs `11.23 MB`), closing `>= 70%` of the gap between `S` and `G_CRC` on `seq` / `pool_w2` CPU.
- **D2 (L2-Hot Tile-CRC Gain):** `E_TILE` beats `E_SEP` on paired CPU (`ratio < 1.00`, majority of rounds) and beats `S` across `seq` and `pool_w2` (`>= 5/7` wins) at `RSS <= 1.01x S`.
- **D3 (Wide-Bitmask Spelling Standalone):** `W_SPELL` beats `S` on paired CPU across `seq` and `pool_w2` (`>= 5/7` wins) with `RSS <= 1.005x S` and zero Phase-1 cost.
- **D4 (Full Composition):** `EW_FULL` beats `S` (`<= 0.96x S` paired CPU on `seq` and `pool_w2`, `>= 6/7` wins), improves over each standalone arm (`E_TILE`, `W_SPELL`), holds `RSS <= 1.01x S`, and shows no regression (`<= 1.02x S`) on guard corpora (`text`, `runs`, `records`, `random`).
- **D5 (Exactness & Contract):** Zero byte/CRC/error mismatches across all verification gates.
