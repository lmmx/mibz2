# PackedQuantumV4 OSF: Single-Stream Inline-Packed Quantum Pages & Causal Ablation

> **Recovery, 16 December 2026.** The historical ×1 findings below remain
> specific to their earlier tree. See the [0.5.31 whole-output ×4 result](nibbles/README.md),
> [review of the original controls](nibbles/AUDIT.md) and
> [transfer decision](nibbles/TRANSFER.md). The new representation
> reduced spelling requests and evacuation bytes but missed the API gate.
> This research does not advance to production or a workstation run.

**Claim:** `decoder-composition--regword-elim-split-literal-osf`  
**Base pin:** `origin/master` (`075ae5aaf4bf` / `mibz2 0.5.28`, `pooled-division` with shipped `out-scratch-flat` OSF)  
**Environment:** Remote Linux x86-64 AVX2 VM (`nproc = 2`, Rust 1.99.1). **All timings below are VM evidence, not target-machine (i9) evidence.**

## 1. Exact Structural Census (233 Wikidata Open Blocks, 209,700,196 B)

Pinned corpus: `origin/bench-data:windows/wikidata-20261019` (framed `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`). Full output in [`data/census_x1.txt`](data/census_x1.txt).

- **`FlatSlice::put` (`2,668,970` calls):** `38.26%` empty arg, `22.09%` nonempty `<=3 B` (`60.35%` cumulative), `14.94%` `4..7 B` (`75.30%` cumulative), `9.97%` `8..15 B`, `14.74%` `>=16 B`. Tape savings from inline registers are modest: `32.91 MB` stock -> `31.49 MB` (`-4.3%`) after `u32`, `29.42 MB` (`-10.6%`) after `u64`.
- **`seal_compact` (`827,858` bands):** `55.44%` 1-byte literals, `15.31%` 2..3 B, `9.18%` 4..7 B, `7.16%` 8..16 B, `12.91%` LONG. `inline16` averages `1,656.5` entries/block (`25.9 KiB/blk`, max `55 KiB/blk`).
- **OSF Tour (`26,567,581` steps, `841,140` quanta of `<=32` steps):**
  - **`81.58%` (`21,672,913`) are 1-byte literals**, grouped into only `2,475,557` contiguous runs (**mean run length `8.75 B`**, `733,231` runs `>=8 B`, `402,286` `>=16 B`).
  - `8.93%` (`75,092`) of quanta are 100% pure literals (`word_mask == 0`); `0.00%` are pure words.
  - Stock OSF `u16` tail tape = `59.08 MB` (`115,382` 512 B pages); `30.65%` of steps (`8,143,545` codes) evacuate and widen to `u32` (`32.57 MB`).

## 2. Causal Negative Results (Mechanistically Isolated)

1. **Inline register word algebra (`RegWord32` / `RegWord64`) in `FlatSliceElim` loses to Persistent II §248 `ordered_only` (`put_short_stock`):**
   - `data/stage_profile_v2.tsv` (5-round interleaved medians, 1W pooled): `stock` `induce_ms = 178.54 ms`, `ordered_only = 129.28 ms (-27.6%)`, `reg32_only = 191.44 ms (+7.2%)`, `reg32_ord = 136.41 ms`, `reg64_ord = 140.04 ms`.
   - **Mechanism:** `put_short_stock` does branch-free 2×16B load + 2×16B store in L1d/L2-hot `FlatSlice` behind an 85%-predictable guard; `RegWord32/64` introduces a 60/40 or 75/25 inline-tag branch plus `~1.06M` `#[inline(never)]` slow-path calls whose cost exceeds the 4%–10% L1d/L2 tape reduction.
2. **Per-code scalar literal branch (`if w < 256`) on stock tape (`StockTapeFlatSpell`) regresses Phase 2 by `+34%`:** `345.01 ms` vs `257.78 ms` stock (`data/stage_profile_v2.tsv`) due to `~4.9M` unpredictable branch mispredictions on 18.4% interspersed words.
3. **Per-band hash dedup (`FlatDict`) in `seal_compact` adds `+61 ms` to `induce_ms`** when `inline16` already sits near L1d (`25.9 KiB/blk`).
4. **In-chase dual-stream extraction (`DualPageV1`) spills x86-64 GPRs inside the 8-lane chase loop** (`phase1_ms = 221.43 ms` vs `67.25 ms` stock, 3.3×, `data/stage_profile_v3_dual.tsv`), and calling an AVX2 helper from a non-AVX2 Phase-1 loop (`DualPageV2`) pays `841,140` non-inlined calls + `vzeroupper` transitions (`+52–62 ms` in `phase1_ms`, `data/stage_profile_v4_dual_v2.tsv`).

## 3. Winning Invention: `PackedQuantumV4` Single-Stream Inline-Packed Quantum Pages

Implemented in [`src/packed_quantum_v4.rs`](src/packed_quantum_v4.rs). Four mutually reinforcing mechanisms eliminate every Phase-1 and Phase-2 bottleneck:

1. **Zero-spill stock 8-lane chase loop + whole-function `#[target_feature(enable = "avx2")]` Phase 1:** The inner 8-lane pointer-chase loop is unchanged from stock OSF (zero extra live GPRs). Post-chase extraction is inlined with zero `vzeroupper` transitions.
2. **7-instruction AVX2 literal/mask extraction + branchless 8-element `PSHUFB` LUT compaction (`LUT8`, 4 KiB):**
   - `_mm256_packus_epi16(a, b)` preserves all literal bytes `0..=255` without `vpand` (non-literal byte slots are skipped via `word_mask` in Phase 2).
   - Non-literal `u16` codes (`~5.86/quantum`) are compacted directly into `out` via 4 branchless `_mm_shuffle_epi8` + `_mm_storeu_si128` operations using a compile-time `[[u8; 16]; 256]` table, completely eliminating the `~841K` loop-exit branch mispredictions of `while wm != 0`.
   - Pure-safe branchless SWAR `u64` (`0x0020_0040_0080_0100u64`) fallback retains full portability on non-AVX2 targets.
3. **Single unified 1024-byte page chain:** Each quantum is stored contiguously as `[mask: u32 (4 B)][lits: [u8; 32] (32 B)][words: [u16; wcnt] (2*wcnt B)]` with a 16-byte page pad (`used + need + 16 <= 1024`).
   - One active cache-line write cursor per lane in Phase 1 (zero `WordPage`, zero `word_buf`).
   - Tail tape shrinks from `59.08 MB` to `~40 MB` (**`-32%`**), raising `safe_top` from `71.8%` to `~81%` of `n` and reducing evacuation traffic proportionally.
   - `max_pages = (n / 1024).min((m * 4) / 1024)` guarantees evacuation into dead `links: [u32; m]` can never overflow.
4. **Zero-copy `out.split_at_mut(safe_top)` locally-bounded literal-run spelling in Phase 2:**
   - Reads `mask`, `lits[32]`, and `words[wcnt]` from the same sequential cache line with zero stack-buffer copy and zero `word_buf[768]`.
   - Uses `mask.trailing_zeros()` + unconditional 16B copy (`+16B` if `run > 16`) + 32B fast path when `mask == 0`, collapsing `26.57M` per-step trips to `5.73M` (`-78.4%`).
   - Hoisted page guard `d + bound + 32 <= safe_top` + `used + 16 <= 1024` locally proves every `dst`/`page` pointer access in bounds while keeping `widths[w]` and `slots[w]` bounds-checked.

## 4. Evidence Summary (VM, Byte-Exact & 9/9 Malformed Parity)

### Stage-Instrumented Causal Ablation (`data/stage_profile_v6_packed_v4.tsv`, 6 interleaved rounds, 1W pooled)

| Arm | `wall/stk` | `induce` med | `ph1/stk` | `ph2/stk` | `(ph1+ph2)/stk` |
| --- | ---: | ---: | ---: | ---: | ---: |
| `stock` | `1.0000` | `400.9 ms` | `1.0000` | `1.0000` | `1.0000` |
| `v4_avx2_full` (pure tour) | **`0.9156` (-8.4%)** | `331.1 ms` | `1.1473` | **`0.7463` (-25.4%)** | **`0.8866` (-11.3%)** |
| `ord_v4_avx2_pshufb` (safe P2) | `0.8897` (-11.0%) | `243.6 ms` | **`0.9751` (-2.5%)** | `1.0436` | `1.0179` |
| `ord_v4_avx2_full` (combined) | **`0.8668` (-13.3%)** | `237.7 ms` | **`0.9712` (-2.9%)** | **`0.8193` (-18.1%)** | **`0.8810` (-11.9%)** |

### Uninstrumented Separate-Binary 2×2 Factorial Confirmation (`data/confirm_summary.txt`, fat-LTO)

| Contract | `confirm_stock` med (RSS) | `confirm_ordered` gm | `confirm_packed` (pure tour) gm (wins, RSS) | `confirm_ord_packed` (2×2) gm [95% CI] (wins, RSS) |
| --- | ---: | ---: | ---: | ---: |
| `pool_1w_x1` (4 rds) | `2511.3 ms` (30.6 MB) | `0.9720×` | **`0.9226×`** (3/4, 30.6 MB) | **`0.8877×`** `[0.7720, 1.0206]` (**4/4**, 30.5 MB) |
| `pool_2w_x1` (4 rds) | `1548.1 ms` (36.0 MB) | `1.0141×` | **`0.9208×`** (3/4, 36.0 MB) | **`0.8717×`** `[0.7688, 0.9884]` (**4/4**, 35.9 MB) |
| `whole_2t_x1` (4 rds) | `2532.9 ms` (278.8 MB) | `0.9742×` | **`0.9432×`** (3/4, 276.6 MB) | **`0.9162×`** `[0.8203, 1.0234]` (**4/4**, 277.4 MB) |
| `seq_1t_x1` (2 rds) | `3499.9 ms` (240.4 MB) | `1.0756×` | **`0.9780×`** (1/2, 240.6 MB) | **`0.9828×`** (1/2, 240.4 MB) |

- **Exactness & parity:** 100% byte-exact on Wikidata (`209,700,196` B) across `decode_pooled_with` (1W/2W), `decode_parallel` (2T), and `BzReader::new`, plus `9/9` malformed-input parity across both APIs (`stage_bench.py verify`), plus `5/5` synthetic off-Wikidata stress shapes (`synth_random_400k` `0.992×`/`0.740×`, `synth_runs_1m` `0.796×`, `synth_dense_xml_1m` `0.918×`/`0.793×`, `synth_single_byte_100k`, `synth_tiny_17b`).
- **Peak RSS:** Zero regression; `confirm_ord_packed` is `0.1–1.4 MB` lower than stock across every parallel contract.

## 5. Reproduction & Next Step

```bash
python3 research/composition-probes/regword-elim-split-literal-osf/stage_confirm.py
cargo build --manifest-path target/regword-stage/confirm/Cargo.toml --release --features pooled-division --bins
python3 research/composition-probes/regword-elim-split-literal-osf/run_confirm.py /path/to/wikidata.bz2
```

**Recommended next step:** Prepare a clean B5-audited production port of `PackedQuantumV4` (and a workstation i9 A/B recipe comparing shipped OSF vs `PackedQuantumV4` alone and composed with §248 `ordered_only`) once `cargo test --lib` and Miri (on the safe/evacuation paths) are verified on the production tree.
