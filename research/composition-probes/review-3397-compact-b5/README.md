# Independent B5 review of #3397 at `15eba6fb0f63`: compact-symbol aarch64 dispatch, MTF and runs fronts

**Question.** Is the changed aarch64 code in #3397 (dispatch, `mtf_neon`/`second_neon`, `front_neon`,
`front_neon_compact`, `finish_neon`, the compact MTF adapter) sound against master `d5957d1a`, including its new
unsafe boundaries? Scope as asked in the PR: the part changed since review 6348124162 (the u16 version). The CRC
(PMULL) and RLE1 kernels are unchanged since that review and are **not** re-reviewed here.

**Reviewer's involvement.** I did not write or change the candidate. I read the diff against master in full for
`src/lib.rs`, `src/mtf.rs`, `src/runs.rs`, and the test/doc-only changes in `src/parallel.rs`, `src/bwt.rs`,
`src/trace.rs` and `tests/kernels.rs`. I ran the tests myself on the candidate (below). I did not review the
workflow, the measurement records or the performance claims.

## Verdict

**Sound to integrate on the safety question, for this scope. No finding blocks merge.** Three non-blocking
observations are listed at the end. This is B5 for the changed unsafe code only. It does not accept the
performance claim, which stays under its frozen stop test.

## Proof scope and arguments checked

1. **Dispatch.** `Kernels::detect` sets `neon` only if little-endian and NEON detected, and `pmull` only if `neon`
   plus `aes` and `pmull`. `restrict` only clears. `new_unchecked` sets neither flag, so a caller's claim cannot
   reach a NEON/PMULL call. Every NEON call site checks `k.neon` (or `k.pmull`).
2. **`mtf_neon` writes.** `ll` is cleared and `reserve(max)`d, so capacity >= `max`. A run is accepted only when
   `n + run <= max`. The 64-byte store needs `n + 64 <= max`, otherwise `write_bytes` of exactly `run` bytes. The
   literal store needs `n < max`. `set_len(n)` follows writes of `0..n`.
3. **Move tables.** I re-derived `NEON_STEPS` row by row (nn < 16, nn >= 16): `i0`/`i1` are permutations of
   `0..32` with the moved byte at lane 0, so `vqtbl2q_u8` never sees an out-of-range index (which would yield
   zero rather than UB, but would corrupt the list). `second_neon` indices: `t < 224`, rows `16*j + 16 <= 224`,
   `idx + 16*j <= 223` fits in `u8`, and the carried byte `f1[15]` enters row 0 only. The list update
   `f1 = ext(f0,f1); f0 = ext(dup(v),f0)` after it is the correct shift.
4. **`front_neon` pass 1.** `reserve(m/64 + 3)` after `clear`. Writes reach at most word `m/64 + 2`
   (EOB-in-vector-word: `wi <= n64`, so `wi + 1`; tail word: `wi = n64 + 1`, so `wi + 1 = n64 + 2`). `set_len` covers
   only written words. The pack is correct: three levels of `addp` give one byte per mask, in source order on
   little endian. EOB handling: `keep` removes the EOB's lit bit and keeps its one bit. If `eob <= 1` no EOB is
   found and the function returns `None`.
5. **`finish_neon`.** The unaligned 8-byte read in `count!` is at byte offset `from >> 3 <= end >> 3` and ends at most at
   byte `8*(end/64) + 15 < 8*(end/64 + 3)`: inside the two slack words in both the public and compact builders.
   Record slots: one per literal (`<= m`), the open run and long-run extras from `slack = max_len/CAP + 1`, and `+2`.
   `n` counts are u32 safe (`2^24 * CAP=127 < 2^32`) and `n > max_len` returns `None`. The run formula
   (`bits + 2^k` rows) matches the scalar front.
6. **`front_neon_compact`.** Only used when `pos256` is empty, so no byte stands for 256. Complete groups are
   `chunks_exact(64)`, so each of the four 16-byte loads is in bounds. `1 << tail.len()` has `tail.len() <= 63`.
   `lit` and `one` end with the tail word plus two zero words, `end/64 + 3` long, even when `m % 64 == 0`.
7. **Compact MTF adapter.** The 255 placeholder maps to 256 only when `pos256.peek() == i`. Any left-over
   (duplicate, out of order, out of range) entry is refused after the pass. Early errors return before that check.
   `END = 257` can't be a byte, and is chained so a final run flushes. The adapter uses safe iteration only.

## Checks I ran

- **Native-equivalent tests, aarch64 under qemu (`-cpu max`, so NEON, AES and PMULL present):**
  `--lib mtf` 4/4, `runs` 35/35, `crc` 5/5, `rle` 9/9, `kernels` 1/1 at `15eba6fb0f63`.
- **Miri, aarch64 target, `+aes`, my own run:** `mtf::compact_tests::miri_compact_mtf` 2/2. The PR's Miri job
  (run 49515971036) also passes at this head.
- **Mutation 1 (the 64-byte short-run guard weakened to `n + 1 <= max`):** Miri reports Undefined Behavior in
  `miri_compact_mtf_fresh_run_store` (a 16-byte store past the allocation). The target is covered.
- **Mutation 2 (one of the two zero slack words removed from the compact `lit`/`one`):** both
  `miri_compact_runs_front_parity` and `miri_runs_front_fresh_bitmaps` fail, at the builders' `debug_assert_eq!`
  on the bitmap length (`runs.rs:1585`). Caught, though by the assertion rather than by an out-of-bounds read.

## Non-blocking observations

1. Mutation 2 is caught by a `debug_assert`, so a release build without assertions relies on the Miri/debug test
   having run. Acceptable: the invariant is also stated in the `# Safety` text.
2. `mtf_neon` takes `impl Iterator`, so the compact adapter's closure runs outside the `target_feature` region
   and may not inline. This costs speed, never soundness.
3. Compact MTF with a bad `pos256` returns `ErrorKind::Internal`, as the AVX2 compact kernel does; a corrupt
   file cannot reach it (the scanner constructs `pos256`).

## Not done

No physical aarch64 CPU, only qemu and Miri. No fuzzing or additional mutation beyond the two above.
No review of CRC/RLE1 (unchanged since review 6348124162) or of the timing evidence.
