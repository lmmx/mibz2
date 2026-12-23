claim: decoder-composition--bwt-interval-rle1-tilecrc-spell
by: gemini
outcome: done
evidence: research/composition-probes/bwt-interval-rle1-tilecrc-spell/README.md; research/composition-probes/bwt-interval-rle1-tilecrc-spell/findings.tsv; research/composition-probes/bwt-interval-rle1-tilecrc-spell/results/stage2_final_poolw2.tsv; research/composition-probes/bwt-interval-rle1-tilecrc-spell/results/stage2_final_seq.tsv; research/composition-probes/bwt-interval-rle1-tilecrc-spell/results/stage2_final_bzw2.tsv; research/composition-probes/bwt-interval-rle1-tilecrc-spell/results/finite_check.txt

**Two composable, 100% safe-Rust (`#![forbid(unsafe_code)]`), zero-RSS mechanisms over shipped `out-scratch-flat` OSF (`4d9f74d8`):**

1. **Zero-Copy 16-Code Register-Packed Wide-Bitmask Collective Spelling with Packed-`u16` Evacuation (`W_SPELL_V4`, `tour_ext.rs`):**
   - Vectorizes directly over OSF's existing `u16` out-tail pages via `out.split_at_mut(safe_top)` and `4 × u64::from_le_bytes -> [u16; 16]` (13 SSE2 instructions verified via `objdump`: `pmovmskb=68`, `packuswb=6`), bypassing `81.55%` of literal dispatch (`29.31%` of 16-code chunks are 100% pure literals) and halving evacuation traffic from `4 B/code` to `2 B/code`.
   - **VM confirmation (Wikidata ×4, fat-LTO release):** `pool_w2` **`0.9435 [0.9130, 0.9751]`** (7/7 wins, med `5026.3` vs `5379.2 ms`, wall `0.8779`, ticks `0.9381`, RSS `0.9995`); `seq` **`0.9435 [0.9373, 0.9497]`** (5/5 wins, med `4865.4` vs `5157.8 ms`, wall `0.9189`, ticks `0.9395`, RSS `1.0005`).

2. **Interval-Certified Pre-Tour RLE1 + `#[cold]` L2-Hot 32 KiB Tile-CRC + Wide-Bitmask Spelling (`EW_V4`, `interval_rle.rs` + `tour_ext.rs`):**
   - Establishes all RLE1 edits pre-tour in Open's BWT rank intervals via single-hop $J(a,1) \to J(a,2) \to J(a,3)$ + Seal SWAR-`u128` + deduplicated 13-byte-stride LONG cache (`6.85 MB` scanned vs `sparse.rs`'s `11.23 MB`) + Wire $J_1$ filter (`827,858 -> 41,886` `aa_bands`, `-94.9%`), discharging CRC-32 on 32 KiB L2-hot tiles during spelling.
   - Exhaustive finite proof check passed (`2,046` binary columns, `677,022` tuples, `0` mismatches); `233/233` Wikidata Open blocks accepted (`0` declines, exact `12,026` edits / `11,465` commands); 100% byte/CRC/error parity on Wikidata ×1, 14 valid edge streams × 3 routes, 48 malformed streams × 3 routes, and 4 guard corpora (`text`, `runs`, `records`, `random`).
   - **VM confirmation (Wikidata ×4, fat-LTO release):** `pool_w2` **`0.9140 [0.8963, 0.9322]`** (7/7 wins vs `S`, 6/7 vs `W_SPELL_V4`, med `4925.9` vs `5379.2 ms`, `-453.3 ms`, wall `0.8675`, ticks `0.9219`, RSS `0.9997`); `bz_w2` **`0.9651 [0.9466, 0.9839]`** (5/5 wins, med `7175.6` vs `7411.8 ms`, RSS `0.9724`); `seq` `0.9731 [0.9428, 1.0044]` (4/5 wins); guard corpora `pool_w2`: `text` `0.9784` (3/3), `runs` `0.9872` (3/3), `records` `0.9995`, `random` `1.0148` (RSS `0.9781`).
   - Preserves three instructive negative ablations (`EW_FULL` inlined CRC register spill, `E_TILE_V2` galloping regression `+12.5%` edge reads, `W_SPELL_V3` scalar `from_le_bytes` breaking SSE2 vectorization).

**Qualification & Next Step:** All measurements are 2-vCPU Linux VM diagnostic evidence; target-machine i9 confirmation is required before production adoption. Both standalone `W_SPELL_V4` (~150 safe lines in `out_tail_tour.rs`) and composed `EW_V4` (adding compact-mode direct spelling into empty `out`) are strong i9 candidates.

Utility: 3 | Discovers and proves two composable 100% safe-Rust, zero-RSS mechanisms delivering -5.6% (`W_SPELL_V4`, 12/12 wins across `seq`+`pool_w2`) and -8.6% (`EW_V4`, 7/7 `pool_w2`, 5/5 `bz_w2`) whole-decoder CPU over shipped OSF on VM with exact finite proof, edge/malformed parity, and guard-corpus clearance.
