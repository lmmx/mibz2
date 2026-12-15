# Independent B5 review of #3399 (u8 symbol handover)

*Hold `decoder-composition--review-3399-u8-handover`, reviewer instance `c54e648b6cec6573`,
15 December 2026. Requested by the owner's direction of the same day (`docs/journal/decisions.md`,
#3420). I did not write or previously review any of this code.*

**Head reviewed:** `189c8c3b9f7496a4ab940c86a06f40e121552053`. Since its merge base, master has
changed only frontier and journal files (#3419, #3420), so nothing under `src/` has drifted.
Exact-head CI: 33 jobs passed, 5 skipped (release, publish and mirror jobs), and 1 cancelled
(`no-ai-attribution`, a superseded run).

**Verdict: B5 PASS, no binding objection.** I found no memory-safety defect in any new or changed
`unsafe` site. The author's written argument ([`B5.md`](https://github.com/lmmx/mibz2/blob/189c8c3b9f7496a4ab940c86a06f40e121552053/research/composition-probes/u8-handover-production/B5.md))
is accurate, and I checked each of its bounds independently. One finding is not a safety defect
and does not block the merge (F1 below), and one point concerns sequencing (F2).

## What I checked, site by site

- **`mtf::mtf_avx2_compact`.** `ll.clear(); ll.reserve(max)` gives `capacity >= max`.
  - A literal is stored only after `n >= max` has errored, so the store is at `n < max`.
  - A run is checked with `n + run > max` before `counts` or the buffer is touched. Runs of at
    most 64 rows use the 64-byte broadcast store only when `n + 64 <= max`; longer runs use
    `write_bytes` of `run` bytes. Every error path calls `set_len(n)` on bytes already written,
    and `u8` elements have no `Drop`, so a panic leaves the length at the post-`clear` 0.
  - `pos256` is validated as it is consumed (`pi >= bytes.len() || pi < cur` errors), so the
    slices `bytes[cur..pi]` are safe slices and placeholders never enter `run_slice!`.
  - `STEPS[nn]` is read only for `1 <= nn < 32`. `second(tail, i)` is called with `i <= 222`
    for bytes and `i = 223` for symbol 256, inside the 224-byte, 64-aligned `Rows` (the `u16`
    twin already reaches 223 the same way).
- **`runs::front_avx2_u8`.** Pass 1 writes words `0..n64`, the tail word `n64` and the slack
  words `n64+1` and `n64+2`, then calls `set_len(n64+3) = words`, so every word in the length is
  initialised. Pass 2 reads:
  - `lit[wi]` for `wi <= m/64` only;
  - the 8-byte unaligned `one` read at byte `(q+1)>>3 <= m>>3 <= 8*n64+7`, which ends at most
    at `8*n64+15 < 8*(n64+3)`;
  - a literal at a set `lit` bit, all below `m`, because the tail sets only bits `t < rem`.

  The value `count!` returns is the bijective run value plus the closing literal, with the
  implicit end-of-block bit at `one[n64]` bit `rem` closing the last run, as the explicit EOB did
  in the twin. `second(tail, s-33)` stays at or below 222. Records stay within `m + slack + 2`
  through the twin's slack accounting. The `pos256.is_empty()` gates at both call sites are what
  keep the `255` placeholder out of the bitmap kernels.
- **`runs::fold::{build_bitmaps_avx2_u8, front_avx2_compact, fill_batch_avx2::<T>}`.** These
  are research-only (`mtf-fold`, in no default build). The bitmap builder has Pass 1's bounds.
  `SymElem` is a private trait implemented only for `u8` and `u16`, so the generic `*const T`
  offsets are element offsets with the twin's bounds. `max_sym` excludes the end-of-block
  symbol in both twins, so the `injective` hint matches. It only feeds `open.rs`'s safe first
  pass in any case.
- **Scanner and pool.** There is no new `unsafe`. `SymBuf::append_chunk`'s placeholder store is
  bounds-checked. Within a chunk, patch positions are unique and ascending (one per slow-path
  symbol), and the chunk base is added, so `pos256` comes out strictly ascending. `huff.rs`
  keeps `forbid(unsafe_code)`. In `pooled.rs`, `pooled_inc.rs`, `stream.rs` and `read.rs`, the
  diff changes only the types of buffers that are handed back.

## Independent evidence (this container, x86-64 with AVX2, BMI1/2, LZCNT and POPCNT)

| check | result |
|---|---|
| `cargo test --release --lib` at the exact head | 248 passed, 0 failed, 6 ignored |
| Miri with `+avx2,+bmi1,+bmi2,+lzcnt,+popcnt,+sse4.2,+pclmulqdq`, the author's set (`miri_compact*`, `miri_runs_avx2_kernels_selected`, `miri_runs_front_word_boundaries_and_edges`, `miri_decode_runs_scalar_exact`) | 6 passed, reproduced |
| Same flags, `--features mtf-fold -- miri_fold` | 3 passed, reproduced |
| **Reviewer Miri probe** `miri_review_wide_store_bounds`: a literal, a run of 1, 2, 63, 64, 65 or 66 rows, then a literal or the end, at `max_len` 1, 2, 64–68, 129 and 130, against the `u16` MTF on both kernel sets | passed under Miri. The native version, with all `max_len` 1..=140 and runs 1..=66, also passed |
| **Reviewer differential** `review_compact_front_random_differential` (new seed): 40,000 random blocks, `n_in_use` from 2 to 256, lengths at every residue mod 64 up to 20,000, runs of up to 23 symbols, and short bounds. Compact front vs `u16` front on scalar and AVX2, plus direct `front_avx2_u8` calls checked to complete Pass 2 | 26,242 kernel-case results identical. Pass 2 completed on 12,875 blocks |
| Author's `compact_mtf_random_parity` rerun with a different seed and 200,000 cases instead of 600 | passed |

The probe code is in [`reviewer-probes.patch`](reviewer-probes.patch), applied to the reviewed
head. It is not proposed for merge.

## Findings

**F1 (not B5; adversarial memory, disclose or follow up).** A valid level-9 block whose every
literal is symbol 256 grows `pos256` to one `u32` per symbol. On the reviewed head I built a
899,000-symbol block of this kind with the test encoder (`review_probe_all_256_capacity`). The
compact buffer then held **5,094,404 bytes** (`bytes` 900,100 plus `pos256` 1,048,576 × 4),
against **1,800,200 bytes** for the `u16` buffer: **2.83× as large.** Recycled `SymBuf`s keep
that capacity, so after such input the scanner and pool can hold up to about 5 MB of symbols per
buffer in flight, compared with 1.8 MB before. This remains bounded (by `MAX_SYMS`) and does
not affect safety. Real data does not come near it: the i9 panels and CI benches show a lower
peak RSS. Still, it is a worst case that has moved, and nothing records it. Recommendation, at
the integrator's choice:
- (a) disclose it in the 0.5.29 notes and the investigation record; or
- (b) make it a follow-up to bound `pos256`. Options include falling back to the `u16` sink
  once `pos256.len()` exceeds `bytes.len() / 2`, or storing chunk-relative `u16` offsets.

Neither needs to block integration.

**F2 (sequencing with #3397).** The aarch64 `mtf_neon` and `front_neon` kernels in #3397 read
`u16` symbols. Whichever of the two PRs merges second has to re-port those two kernels to the
compact symbols, or keep them on the `u16` path. The width-independent CRC and RLE1 kernels are
unaffected. This is already noted in `frontier/deltas/2026-12-15-aarch64-neon-pmull-kernels-admit.md`.
I record it here so that the integrator of #3399 does not miss it.

## Disposition

B5's three requirements for this PR are now met: the written argument (the author's), Miri,
differential, fuzz and mutation testing (the author's, reproduced and extended here), and an
adversarial review by a different agent (this one). The PR's C6 adoption verdict is ADOPT
(#3418). Integration follows the 0.5.28 publication, while candidate validation defers
performance-input merges, and targets 0.5.29 under the ordinary exact-head gates.
