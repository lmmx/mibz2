# Frozen Pre-Data Protocol: 1-Byte Fused `pshufb` Coarse Scout & Shared-L1d Intra-Block Multi-Lane Entropy Acquisition

- **Investigation:** `decoder-composition--fused-tile-scout-multilane-entropy`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `fused-1byte-pshufb-coarse-scout`, `shared-l1d-intrablock-multilane-huff`
- **Base pin (`origin/master`):** `4d9f74d853f74d615e726b0786c077e164c7d7c2` (post-#3399 production compact `u8` `SymBuf` handover)
- **Draws on:**
  - `research/foundations/tile/clock_tiles.hpp` (Persistent II 7-bit fixed-address `pshufb` boundary scanner)
  - `research/composition-probes/tile-mask-through-worker/README.md` (#3167 boundary-mask recovery loss analysis)
  - `research/composition-probes/budgeted-multilane-entropy/INVESTIGATION.md` (#3196 zero-spill BMI2 2-lane leaf and 48 KiB L1d two-regime law)
  - `src/huff.rs`, `src/block.rs`, `src/runs.rs` (production post-#3399 `B=10, K<=3` Huffman -> `u8` `SymBuf` -> compact `runs::front_avx2`)
- **Scope & Budget:** Zero edits to repository production `src/`, `Cargo.toml`, `tests/`, or `bench/workstation-queue.txt`. All timings are local 2-vCPU Xeon VM diagnostics (`rustc 1.100.0`, AVX2/BMI1/BMI2/SSSE3) + deterministic Valgrind Callgrind (`D1=32 KiB`) + `objdump -dC` disassembly audits; no physical i9-10900K claims or workstation queue spend.

---

## 1. Research Question & Novel Mechanism

### 1.1 Why Prior Attempts Stalled
1. **Persistent II (`clock_tiles.hpp`, #3167):** Broke the serial Huffman address dependency via 7-bit fixed-address `pshufb`, cutting scanner time to `0.517x`, **but** stored `32 B/row` (`8 KiB/book` -> `48 KiB > 32 KiB L1d` on 6-table blocks), executed `2` `pshufb`s + `7` Port-5 unpacks + `pext`/`popcnt`/`pdep` per 56 bits, emitted `14.2 MB` of boundary masks per copy, and lost `+7.4%` end-to-end when recovering symbols from masks.
2. **Cross-block 2-lane interleaving (#3196, #3198):** Overlapped two serial 5-cycle `Huff::decode_run` lookup chains (`0.880x` on Wikidata, `0.822x` on `records`, `0.750x` on `random`), **but** interleaving two *different* blocks required `2 × 6 × 4 KiB = 48 KiB > 32 KiB L1d`, causing `3.4x–4.3x` L1d read misses (`D1mr`) and neutralizing 2-lane on 6-table `text.bz2` (`0.985–1.017x`), while preventing `K=3` or `K=4` lanes.

### 1.2 Our Construction
1. **1-Byte Fused `(esc:1 | cnt:3 | next:4)` Single-`pshufb` Transducer (`4 KiB/book`, `<= 24 KiB` L1d-resident):**
   - On x86-64 SSSE3/AVX2, `_mm_shuffle_epi8(row, state)` reads only bits `0..3` of `state` (ignoring bits `4..6`) and zeros on bit `7`.
   - Packing `next_state` (`0..15`, bits `0..3`), `sym_count` (`0..7`, bits `4..6`), and `escape` (bit `7`) into **one byte** cuts every book from `8 KiB` to **`4 KiB`** (`<= 24 KiB` for all 6 active books — strictly L1d-resident), eliminates the `mask` table and `mask` build completely, runs **one `pshufb` per 7 raw bits** (`1.0` cycle Port-5 serial latency), extracts bytes via `movd` (Port 0, zero Port-5 unpack contention), sums all 8 counts via 2-instruction SWAR `imul`, and tracks exact root anchors (`next_state == 0`) branchlessly.
   - On rare escapes (`0.16%`) or selector cuts, exact bit position is recovered from the last root anchor (`~3` tiles back on average) via the block's stock `Huff` decoder — **zero boundary mask table, zero `pext`/`popcnt`/`pdep`, zero receipt buffer.**
2. **Two Paid Consumption Modes (Zero Per-Word Mask Recovery):**
   - **Mode A — Single-Core Intra-Block Shared-L1d Multi-Lane `Huff::decode_run` (`K = 2, 3, 4` lanes):** On large blocks (`n_sel >= MIN_SCOUT_SEL`), the 1-byte fused scout scans only the first `(K-1)/K` of the block (e.g., 50% for `K=2`, 67% for `K=3`, 75% for `K=4`) to emit `K-1` exact `(bit_pos, run_idx, rem_syms, sym_offset)` coarse checkpoints. Then `K` interleaved zero-call BMI2 `Huff::decode_run` lanes decode the **same block** simultaneously, **sharing its single `<= 24 KiB` L1d table set** (zero 48 KiB L1d thrash, zero extra `Huff::build_into`, zero block-magic discovery) and writing directly into disjoint slices of the single compact `u8` `SymBuf`.
   - **Mode B — Multi-Core Coarse-Packet Entropy & Streaming Scanner Offload:** The 1-byte fused scout splits large blocks into `K` coarse exact packets (`~128 B/block` metadata instead of `14.2 MB` receipts), allowing `W` worker threads to run stock multi-symbol `Huff::decode_run` directly into `SymBuf` in parallel — both unlocking intra-block scaling on few-block workloads (`runs.bz2`, `text.bz2`) and slashing the serial scanner's critical path on streaming `BzReader::parallel`.

---

## 2. Corpora & Verification Suite

- **Primary corpus:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196` raw B) and `wikidata_x4.bz2` (1,724 blocks, `838,800,784` raw B).
  - Dev split: `blocks[0..215]`; Held-out split: `blocks[215..431]` (reserved for confirmation).
- **Contrasting guard corpora (`ab gen --scale 4`):** `text.bz2` (6 active tables, skewed `multi`), `records.bz2` (6 active tables, uniform `!multi`), `random.bz2` (6 active tables, uniform `!multi`), `runs.bz2` (single large block, skewed `multi`), `pattern.bz2` (1 active table), `onebyte.bz2` (tiny runt).
- **Universal fallback & malformed-input suite:**
  - Exact `mibz2::Error { kind, block, bit }` parity on truncated stream, bad magic, randomised bit, bad `orig_ptr`, bad selector, bad code length, oversubscribed/incomplete Huffman tree, selector overrun, bad block/stream CRC, trailing garbage.
  - Synthetic deep/high-state codebooks (including the known 88-symbol 307-token control from Persistent I) verifying adaptive ceiling reduction and exact fallback to stock `decode_runs` without panic or wrong bytes.

---

## 3. Arms (All Charging Full Table Builds, Acquisition, Reconciliation, and Exact `u8` `SymBuf` Output)

### Axis A — Scout Microbenchmark (Full Block 100% & Partial `(K-1)/K` Boundary Scouting)
- `S0_u8`: Matched production single-lane `B=10, K<=3` `Huff::decode_run` into `u8` `SymBuf` (`#![forbid(unsafe_code)]` core + BMI2 leaf).
- `T0_pii_2b`: Matched Rust/SSSE3 implementation of Persistent II's `clock_tiles.hpp` (`32 B/row = 8 KiB/book`, `2` `pshufb`s + unpacks + `pext`/`popcnt`/`pdep`), 100% block scan (no symbol recovery).
- `T1_fused_1b`: Our 1-byte fused `(esc:1|cnt:3|next:4)` single-`pshufb` scout (`16 B/row = 4 KiB/book`, `movd` + SWAR count + root anchor), 100% block scan.
- `T1_fused_50` / `T1_fused_67` / `T1_fused_75`: Our 1-byte fused scout stopping immediately after emitting `1` (50%), `2` (67%), or `3` (75%) coarse checkpoints (actual paid scout cost for `K=2, 3, 4`).

### Axis B — Single-Core Paid Entropy Acquisition (`SymBuf` Output, Exact `bytes` + `pos256` Parity)
- `S0_u8`: Production matched 1-lane `Huff::decode_run` -> `SymBuf`.
- `O2_intra_2l`, `O3_intra_3l`, `O4_intra_4l`: **Oracle-checkpoint diagnostic** (shared-L1d `K=2, 3, 4` intra-block lanes with supplied exact checkpoints — isolates pure multi-lane L1d-shared decode ceiling; NEVER claimed as a paid speedup).
- `P2_intra_2l`, `P3_intra_3l`, `P4_intra_4l`: **Fully paid** `T1_fused` scout (build + partial scan + checkpoint recovery) + shared-L1d `K=2, 3, 4` intra-block `Huff::decode_run` -> single contiguous `u8` `SymBuf`.
- `X2_cross_2l`: Cross-block 2-lane `B=10` comparator (reproducing #3196's 48 KiB L1d comparator on the same `u8` `SymBuf` contract).

### Axis C — Multi-Core Coarse-Packet Parallelism & End-to-End Whole Decode
- Full end-to-end byte-exact decode (`Entropy -> runs::front_avx2_compact / mtf -> OpenCells -> RLE1+CRC`, matching `mibz2::decode` SHA-256) on `wikidata`, `text`, `runs`, `records`, `random`:
  - `E0_1t`: Stock single-thread end-to-end.
  - `E1_intra_paid_1t`: Best paid single-core intra-block multi-lane arm end-to-end.
  - `E2_par_2t_coarse`: 2-thread paid coarse-packet parallel entropy (`T1_fused` scout -> 2 workers running stock `Huff::decode_run` on coarse packets) vs `E0_1t` and 2-thread block-parallel on `runs.bz2` (1 block), `text.bz2` (15 blocks), and `wikidata.bz2` (431 blocks).
  - Scanner-only critical-path comparison: `T1_fused_1b` (100% block boundary discovery + coarse packet emission) vs `S0_u8` serial scanner wall time.

---

## 4. Frozen Decision Rules

- **Rule 0 (Exactness, Universal Safety & Codegen):**
  - `0` symbol mismatches (`SymBuf.bytes` and `SymBuf.pos256` identical to `S0_u8`), `0` byte/CRC mismatches end-to-end across all 7 corpora + `wikidata_x4`, `100%` malformed-input `Error { kind, block, bit }` parity, synthetic counterexample pass, and `0` `vzeroupper` in hot loops (`objdump -dC`).
- **Rule 1 (1-Byte Fused Scout Gate):**
  - `T1_fused_1b` (paid build + 100% scan) achieves `<= 0.70x` of `T0_pii_2b` AND `<= 0.35x` of `S0_u8` on `wikidata` (`n >= 9` paired alternating rounds, `CLOCK_THREAD_CPUTIME_ID`), and `T1_fused_50` costs `<= 0.20x` of `S0_u8`.
- **Rule 2 (Paid Single-Core Intra-Block Multi-Lane Gate):**
  - On held-out `wikidata` (`blocks[215..431]`) AND 6-table `text.bz2`, the best fully paid `P*_intra` arm must achieve `<= 0.880x` vs `S0_u8` on `wikidata` AND `<= 0.920x` on `text` (strictly beating `X2_cross_2l` on `text` with lower Callgrind `D1mr`), with no guard corpus regressing `> 1.020x`.
  - If `O*_intra` clears `<= 0.80x` while `P*_intra` misses due to an identifiable scout/build/codegen cost, **one** append-only rescue attacking that exact cost is permitted before final verdict.
- **Rule 3 (Multi-Core Coarse-Packet & Scanner Offload Gate):**
  - Record exact paid wall, process CPU (`CLOCK_PROCESS_CPUTIME_ID` post-join), peak RSS (`VmHWM`), and single-block (`runs.bz2`) / few-block (`text.bz2`) parallel scaling honestly.
- **Honest Termination:**
  - Any gate miss yields a clean **PARTIAL** or **SCOPED STOP** with full Callgrind attribution, `objdump` counts, and raw paired TSVs — no cherry-picking, no hidden retries, no workstation spend unless a clear double-digit paid win justifies future review.

---

## 5. Append-Only Rescue Attempt 2 Addendum (Frozen Prior to Held-Out Confirmation)

Dev-split (`wikidata.bz2` `blocks[0..215]`) diagnosis of Attempt 1 identified four concrete, fixable bottlenecks without touching `wikidata [heldout]`:

1. **`T1_fused_1b` selector-cut replay bottleneck:** Replaying from the last root-state anchor via `huff.decode_one` at every coalesced selector cut (~132 syms on `wikidata`) cost `1.033x` of `S0_u8` and required building `Huff` tables. **Fix:** `BookLazyMask` (`T2_lazy_100` / `_50` / `_67` / `_75`) runs the 1-`pshufb` `4 KiB` `fused[256]` hot loop on 100% of non-breaking 56-bit groups and isolates the single breaking-group `mask[256]` `_pdep_u64` cut / escape into `#[inline(never)] resolve_lazy_group_ssse3` (zero `Huff` tables needed), packed via an XMM unpack tree (`7` SIMD unpacks + `1 movq`).
2. **`BookPii2B` comparator fairness & codegen:** `RowPii2B` was accidentally `align(64)` (`16 KiB/book` instead of `8 KiB/book`) and `popcnt` was omitted from `#[target_feature]` (compiling `count_ones()` to 24 SWAR instructions per 56-bit group). **Fix:** `align(32)` (`8 KiB/book` exact), enable hardware `popcnt`, and add partial-target `scout_pii_2b_targets` (`T0_pii_2b_50`) for apples-to-apples comparison against `T2_lazy_50`.
3. **Table-build stack zeroing & high-escape guard corpora:** `Tree::try_build` zeroed `~15 KiB` per candidate ceiling, and `records.bz2` / `runs.bz2` suffered `17.4–18.3%` escape rates when low fitting ceilings `h` left large open-node mass `rem[h]`. **Fix:** Precompute `rem`/`split` once per book, shrink `Tree::branch` to `33` entries, update `buf` in-place, and add an exact header-only Kraft escape-mass gate `(rem[h] * 1024) >> h <= 16` (`<= 1.56%` escaped mass) before SIMD table composition.
4. **Axis C architectural execution:** Add zero-wait overlapped 2-thread intra-block decoding (`P2_overlap_2t`: Thread 1 starts Lane 0 at `t = 0` while Thread 0 concurrently builds `BookPii2B` + scouts to 65%/70% + decodes Lane 1, reporting exact per-thread `CLOCK_THREAD_CPUTIME_ID` and critical path `hdr + max(t0, t1)`) and a streaming 2-thread scanner-offload pipeline (`bench-stream`: serial `T0_pii_2b` / `T2_lazy_100` vs `S0_u8` emitting `16 B` block descriptors with zero boundary masks to a stock `S0_u8` worker).

All original frozen decision rules (Rules 0–3 above) remain unchanged and binding for held-out confirmation.

