# Investigation plan: `decoder-composition--front-half-0535-stages`

Base commit: `0164e72d0a7fc7e0924d649e4dd2917b80239f30` (0.5.35 default features:
`atlas-elim-bm8`, `atlas-magic-avx2`, `atlas-settle-v6`, `out-scratch-flat`, `par-fused`,
`retained-ranks`, `worker-kernel-stack`).

Scope: front half of the actual 0.5.35 decoder (`Huffman`, `MTF/RLE2`, pre-checks, `Pass 1`,
`elim_construct` / strip & gap setup, `elimination`, `elim_seal` / `assign_bottom`, `wiring`,
`Program` capture `rle_meta` / `edited_length`). Explicit non-overlap: no output-buffer,
`madvise`, huge-page, first-touch, or `decode_parallel_into` edits.

## Why look here (cost-map & 0.5.35 audit)

- `docs/journal/2026-12-22-long-visit-residual.md` showed all LONG-word visit control flow is only
  1.8–2.0% of fresh `decode_parallel` wall (all visit work including bytes is 4.1–4.2%).
- `docs/journal/2026-12-22-huffman-mtf-handoff.md` stopped Huffman→MTF pair handoff at ≤1.7% 1T
  (≤0.65% of `decode_parallel`).
- `frontier/dead-ends.tsv:238` (`long-visit-residual--strip-without-arena-node`) bound-killed
  virtual strips without arena nodes.
- Reading 0.5.35 `src/` directly exposed **concrete unfixed front-half gaps in `decode_parallel`**
  (the north-star fresh call) that `par_fused` does NOT pay:
  1. `src/open.rs:3602`: `try_program` calls `records_injective(recs)` unconditionally (scanning
     16.32M `u16`s = 32.6 MB per Wikidata ×1) instead of `runs.is_injective() || records_injective(recs)`
     as `invert_runs` (`:2644`) and `invert_and_unrle_runs` (`:2708`) already do.
  2. `src/open.rs:938` (`RankSkipProgram`): `rle_meta.enabled` disables `retained-ranks` (`R`),
     forcing `decode_parallel` onto:
     - an extra `thick_seen` recomputation + random `image_order` scatter (`src/open.rs:1060-1082`);
     - the old 3-pass `induced_out_scratch_flat_with` with repeated `Strip::unpack` and random
       `image_order` gather (`src/open/endpoint/out_scratch_flat.rs:550-630`).
     Meanwhile `rank_nodes_from_edges` (`retained.rs:68-84`) already traverses the exact same
     L-order strip list and can compute `rle_meta.ret_start` in that single pass.
  3. `src/open.rs:1873-1892`: `collect_aa` sends `decode_parallel` into `wire_fwd_edges_aa`,
     which calls scalar `queue.wire` instead of the Rank 7a `wire_band_avx2` (`VPMASKMOVD`) path.
  4. Shared across both `decode_parallel` and `par_fused`: `elim_construct`
     (`rank_nodes_from_edges`), `assign_bottom`, `elim_seal` (`long_table.fill(0)` + `for a in 0..256`),
     and `Pass 1` (`construct_first_slot8` / `take_thick`). Also `rle_meta` + `interval_rle::edited_length`
     on `decode_parallel` only.

## Frozen predictions (recorded BEFORE any timing)

1. **P1 (stage breakdown, VM 0.5.35)**: On real Wikidata Open blocks (233 blocks, ×1) inside
   `decode_parallel`'s `try_program` front half (Pass 1 + pre-checks + induction + seal + wiring +
   `Program::capture`), the three `decode_parallel`-specific gaps (M1–M3) together account for
   **4–12% of front-half CPU** (roughly **3–10 ms CPU ×1** on this 4-vCPU VM), and a larger
   fraction on distinct blocks (`c00`, `c07`) where `m` and `mtf_runs` are ~1.6–1.8× larger.
2. **P2 (M1: `retained-ranks` + `rle_meta` fused for `decode_parallel`)**: Cuts `elim_construct`
   (including `finish_with`'s `thick_seen`/`image_order` pass) by **25–45%** on `decode_parallel`,
   with identical `RleMeta`, `edges`, `bands`, `Program`, and decoded bytes on 233/233 Open Wikidata
   blocks and distinct samples.
3. **P3 (M2: `runs.is_injective()` guard in `try_program`)**: Eliminates the redundant `records_injective`
   scan on all normal blocks; saves **0.5–2.5 ms CPU ×1** on Wikidata (more on distinct blocks).
4. **P4 (M3: `wire_fwd_edges_aa` using `wire_band_avx2`)**: Cuts `wiring` on `decode_parallel` by
   **15–35%** with identical `edges` and `aa_bands`.
5. **P5 (M4: shared `elim_seal` / `assign_bottom` / `long_table.fill(0)` / `rank_nodes_from_edges`
   check)**: `elim_seal` + `assign_bottom` is **12–22%** of induction time on 0.5.35; `long_table.fill(0)`
   (4 KiB/block) is ≤1% of induction (small). Removing redundant work in `rank_nodes_from_edges`
   (e.g., fused/unchecked/no-stale-`a`) saves **<3 ms CPU ×1** unless an algorithmic pass disappears.
6. **P6 (M5: `rle_meta` + `edited_length` cost in `decode_parallel`)**: Quantify exact cost of
   `collect_meta` (`suffix_bands`, `interior_bands`, `scan_long_word_flags`) + `edited_length`
   against `par_fused`'s zero-meta path; expected **2–8 ms CPU ×1** on Wikidata.
7. **Transfer / north-star rule**: Any surviving candidate or stack must be exact (byte-identical
   output + error behavior on Wikidata, distinct `c00`/`c07`, malformed mutants, unit/integration
   tests) and show a paired improvement (default **and** `-C llvm-args=-x86-branches-within-32B-boundaries`,
   ≥15 interleaved rotated rounds on complete `decode_parallel` **plus** single-thread stage timing
   for mechanism verification) on this VM before preparing a clean `src/` PR or i9 recipe.

## Budget & datasets

- Corpora: `wikidata.bz2` (all 12 windows of `bench/wikidata.json`, exact SHA-256 verified),
  distinct slice from `origin/bench-data:prefix/wikidata-20261214/c00.bin` (250 blocks), and
  distinct slice from `c07.bin` (via `examples/windows`).
- Build modes: `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`).
- VM only (no i9 queue dispatch under this claim).
- Note: `llvm-mca` is not installed on this VM; microarchitectural checks use `objdump` +
  `valgrind --tool=callgrind` (when useful) + paired interleaved timing.
