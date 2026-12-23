# Frozen Contract: `hot-loop-chain-induction-setup`

Frozen **before** writing or timing any variant (commit timestamp precedes all variant runs).

## Question & Scope
Apply the compiled-loop critical-path audit of `docs/journal/2026-12-19-elimination-chain.md` to
induction **outside** the elimination step on `0.5.35` (`0164e72d`):
1. `retained::rank_nodes_from_edges` (0.5.35 default `in-memory` and `stream` routes)
2. Classic `induced_out_scratch_flat_with` `else` branch (0.5.35 `decode_parallel` `Program` route,
   and `induced_inline_short_with` / `induced_flat_with` fallback)
3. `FlatSliceElim::<Narrow>::assign_bottom`
4. `elim_seal` (`out_scratch_flat.rs:707-868`), both `COLLECT_META = false` and `COLLECT_META = true`

Research only: no production `src/` changes under this claim, no i9 spend, VM timing only.

## Pre-timing Predictions (from disassembly + `llvm-mca -mcpu=skylake`)
1. **`elim_seal` (53.5% of R / 48.6% of Program non-elim time):** Eliminating the `[rsp+0x80]`
   16B-over-1B partial STLF stack bounce on the 258,670 inline bands (`31.2%`), hoisting `Vec`
   capacity checks / reloads, and checking `long_table` before copying the 45,865 duplicate long
   words (`41.6%` of long bands) will cut `elim_seal` by **15–30%** in both builds (**KEEP**).
   Unsplit fast-path (`S6`, 98.6% of bands) alone will save **< 5%**.
2. **`rank_nodes_from_edges` (25.7% of R non-elim time):** Removing the 1,047,953 dead `bottom = 0`
   stores on gap nodes, reloading `a.len()`/`image.len()`/`image.as_ptr()`/`prev` from stack, and
   hoisting bounds checks (keeping malformed-input strip assertions!) will cut
   `rank_nodes_from_edges` by **12–25%** in both builds (**KEEP**).
3. **`assign_bottom` (20.8% of R L3-cold; ~4.5 ns/node on `c00`):** `llvm-mca` reports **90.07%**
   register-dependency pressure on the two pointer-chase chains (`next`/`prev`) with 0 B frame and
   no partial STLF. Prediction: removing bounds checks (`B1`) will be **0.93–1.02x** (**KILL**);
   single-ended walk (`B2`) will be **1.3–1.8x slower** (confirms 2x MLP); and L2-warm per-block
   time will be **~2x faster per node** than the 30 MiB L3-cold sweep.
4. **`construct_classic<T>` (0.5.35 `decode_parallel`):** Replacing `set_next`/`set_prev` RMW
   masking and dead zero-writes (`C1`) will cut classic construction by **15–30%** (**KEEP** as
   diagnostic; note `program-retained-ranks` already targets replacing classic with retained-ranks).

## Inputs & Exactness Gate
- All **233 Open blocks** of SHA-256 verified `wikidata.bz2` (`82f65ace…`, from `origin/bench-data`).
- Two **distinct Wikidata windows**: `c00` (**38 Open blocks**) and `c07` (**44 Open blocks**) from
  `origin/bench-data` `prefix/wikidata-20261214/`.
- `text-x8.bz2` and `records.bz2` contain **0 Open blocks** (same as `hot-loop-chain-pass1`).
- Every variant must match verbatim **bit-for-bit** on every block of all three corpora:
  - `construct`: `(nodes, widest)`, full `a[..4*nodes]`, and `rle_meta.ret_start[..257]` (`<true>`).
  - `assign_bottom`: full `a[..4*nodes]`.
  - `elim_seal`: `cursors[256]`, `bands`, `inline16`, `lens`, `spelling`, and (for `<true>`)
    `raw_mass`, `suffix_bands`, `interior_bands`, `valid`.
- Any mismatch voids the arm.

## Timing Protocol & Keep/Kill Rule
- **Builds:** default release (`opt-level=3`, `lto="fat"`, `codegen-units=1`) AND 32-byte-aligned
  (`RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries"`).
- **Rounds:** 1 warmup + **15 interleaved, rotated rounds**, pinned with `taskset -c 0`.
- **Two cache regimes:** (a) full-corpus sweep across all blocks; (b) L2-warm per-block sweep
  (reusing one working arena buffer per block so `assign_bottom` does not touch 30 MiB).
- **KEEP** (per sub-stage): paired median ratio `<= 0.900` vs verbatim in **both** default and
  JCC-32B builds on Wikidata (233 blocks) **and** `<= 0.930` in both builds on `c00` and `c07`,
  with no new hot-path stack bounce or increased hot-path `rsp` references.
- **KILL:** otherwise. Every measured kill gets a `frontier/dead-ends.tsv` row.
