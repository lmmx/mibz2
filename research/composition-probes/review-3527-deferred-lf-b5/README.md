# Independent B5 review of #3527 at `1dff1ff3f9e8`: direct LF emission and its three overlay controls

**Question.** Is the new unsafe code in the deferred-LF research overlay sound, and does malformed
input stay on the stock error paths, for the three overlay readers the registered i9 comparison
would build (`fused`, `group-lf`, `dated16`)? Scope as asked in the PR and in
[SAFETY.md](../deferred-lf-origin/SAFETY.md). The fourth arm, `stock`, is unmodified 0.5.30.

**Reviewer's involvement.** I did not write or change the candidate. I staged each overlay with the
PR's own `validate.py --arm`, read the generated `src/bwt/pages.rs` (fused, dated16) and
`src/mtf/dates.rs` (group-lf) in full rather than the transforms alone, and ran every check below
myself on an x86-64 VM with AVX2 and BMI2. My one commit on the branch (`773ffef1ce04`) moves the
`validate-bench-deferred-lf-origin-i9` recipe within `.just/bench.just` to clear a merge conflict;
it touches no reader, harness or probe path, and `physical.py --carry` gives the same carried-input
digest (`1ce572b1…`) before and after. I did not review the timing claims, the VM screen's
statistics or the i9 decision rule beyond the queue-fitness notes at the end.

## Verdict

**Sound for this scope. No finding blocks integration of the research record.** This is B5 for the
overlay code only. It confers no production route, adoption or performance acceptance; SAFETY.md's
own limits stand (nonportable module, hidden trait method, call-site feature guard).

## Proof scope and arguments checked

1. **What is actually unsafe.** In all three arms the `unsafe` blocks are: AVX2 compare/subtract/
   movemask and BMI2 `pdep` on registers; two `transmute`s between `__m256i` and `[u8; 32]` (equal
   size, every bit pattern valid in both); calls of `#[target_feature(enable = "avx2,bmi2")]`
   functions; and one `Vec::set_len` per column fill. Every array and slice access in the queue,
   directory, spill, pack, close and paged walk is a checked index. So apart from `set_len`, a broken
   queue or link invariant can produce a wrong link or a panic, never UB. The paged walk
   (`paged_walk`, `step`, `join`) contains no `unsafe`.
2. **Feature preconditions.** `Pages::direct` asserts runtime AVX2 and BMI2 before calling `emit`
   and, on the duplicate-name path, `column`. The dated16 arm calls `pages::column` only under
   `bwt::eligible`, which requires `k.avx2` (sound under `Kernels::new_unchecked`'s documented
   contract) and runtime BMI2. `group`, `shift` and `fill` are reached only from functions that
   already carry both features. As SAFETY.md says, the dated16 guard is a call-site invariant; it
   holds at both insertion sites (`decode_block_compact`, `decode_owned`), which are the only
   callers of `prepare_late`.
3. **`set_len` in the column fills** (dated `fill` used by fused/dated16, grouped `fill` in
   group-lf). `clear` then `reserve(max)` makes `spare_capacity_mut()[..max]` valid. `n <= max` is
   kept by `run > max - n`, `n >= max` checks and, in the grouped version, `len <= max - n`. Runs
   write `out[n..next]` before `n = next`; literals and patches write `out[n]` before `n += 1`.
   `group` writes `dst` before `i += 1` and breaks *before* writing on a digit, so the returned count
   is exactly the written prefix. `set_len(n)` runs after the closure on every return, including
   errors; a panic inside leaves length 0. No allocation can occur while `out` is borrowed.
4. **Spill and directory bounds (fused).** Each tile reopens every owner at offset 0 of a private
   page (`open`, `close`), at most `TILE = 32768` links are emitted per tile (`end`), and a spill
   happens on an owner's 128th use, so a tile takes at most 256 spills and `free <= 512 = PAGES`; the
   largest tag written is 511 and `(511 << 7)` fits `u16`. `dirs.next().unwrap()` is reached at most
   `ceil(900000 / 32768) = 28` times against `BASES / PAGES = 32` chunks (`direct` asserts
   `max_len <= 900000`). `WORDS = 2^20 >= 900000`. These are panics, not UB, if wrong.
5. **Queue indices.** `src = (group << 6) + (tz & 63) < 2048`, writes use `next & 2047`, `pack`
   moves to `at <= src`, `collect` indexes `end >> 6 <= 31`, `close` indexes `dir[v >> 7]` with
   `v >> 7 <= 511`. A `group` call stays inside one 64-move group (`len <= 64 - (next & 63)`) and
   tile (`len <= end - n`); `len >= 1` because `change!` errors when `n == max_len`, so the call
   never returns 0 and the outer loop always advances.
6. **Frozen identity.** Re-staging with `transfer.py` reproduces the locked digests in
   [locked.sources](../deferred-lf-origin/locked.sources) for fused (`303fcf7b…`), group-lf
   (`7a26394e…`) and dated16 (`3cbc996a…`). The trees I reviewed and tested differ from those only by
   the `#[cfg(test)]` module line `validate.py` adds.

## Checks I ran

- **Release library suite, fused arm:** 256 passed, 6 ignored (matches the PR's
  [library.txt](../deferred-lf-origin/data/library.txt)); `late_checks` `small`, `seams`,
  `ownership` pass.
- **Miri** (nightly 2026-12-17, `-Zmiri-strict-provenance`, `-C target-feature=+avx2,+bmi2,+bmi1`):
  fused `late_checks::small` (the PR's case); group-lf `mtf::dates::checks::small`; and my
  [reviewer_group.rs](reviewer_group.rs) probe in both group-lf's grouped `fill` and fused's
  `dated::fill`. The probe puts repeat digits inside 64-move groups and caps at
  `{700, 699, 333, 100, 64, 63, 1}` so `BlockTooLong` cuts a group, then reads every exposed byte.
  All pass. The PR's own Miri `small` case never reaches the grouped digit break (every span there
  ends at a patch), so this probe is what covers that return count under Miri.
- **Mutation 1** (group-lf `group` counts the slot of the digit it breaks on): Miri reports UB,
  reading uninitialised memory at byte 5 of the exposed column. Release `check_all` also fails.
- **Mutation 2** (fused's `dated::fill` skips one literal write): Miri reports UB at byte 17.
- **Adversarial differential** ([reviewer_fused.rs](reviewer_fused.rs), release, run inside the
  fused `late_checks` module): 348 structured blocks through `Pages::direct` and `paged_walk` against
  the scalar oracle's LF table and `walk_back`: long and over-limit repeat runs, rank-1 alternation,
  four-owner blocks (many spills per owner), patches with non-255 bytes, non-injective alphabets,
  random original pointers, and caps at `n`, `n - 1`, `n - 64`. 47,728,990 links and 139,620,198 raw
  walk bytes matched; 220 rejections agreed in kind (`BlockTooLong` 85, `RunTooLong` 7 among the
  generous-cap cases).

## Observations (non-blocking)

1. **Unsorted `pos256` is stricter than the scalar oracle.** For 84 deliberately unsorted or
   duplicated patch lists, fused always returned `Internal("unsorted pos256")`; the test-only scalar
   oracle accepted 31 of them, and when a run also overflows it reports `RunTooLong` first. Neither
   is reachable from a stream: `SymBuf::append_chunk` builds `pos256` strictly increasing with 255
   at each index, and production `mtf_compact` rejects the same lists. Recorded so a later
   differential does not mistake it for a parity break.
2. **Debug-only invariants.** `debug_assert!(count > 0)`, `source < idx + i` and `pack`'s
   `at == 256` are not enforced in release. Items 4–5 show that breaking them is at worst a panic or
   wrong output, and the differential above found neither.
3. **Before any production port,** move the AVX2/BMI2 requirement into `column` itself (SAFETY.md
   says the same) and replace `is_x86_feature_detected!` in `eligible` with a `Kernels` flag so the
   module can compile on non-x86 targets.

## Queue fitness (informative; not the queue-row review)

The registration ([bench-deferred-lf-origin-i9.json](../../../bench/cooperative/bench-deferred-lf-origin-i9.json))
validates through `coop.validate` and `validate_measure` (via `physical.py --carry`), carries a
finite 4,800 s budget equal to `investigation_budget_seconds`, pins `child.sh` by digest, and binds
`baseline = a206616f` and `candidate = 942c8ac8`. `physical.py --carry` passes at both `1dff1ff3`
and `773ffef1`. Because carry requires `src`, the harness and both probe directories to be
unchanged from the candidate, **the ready pin must be this PR's own head** (or another commit that
does not contain master's later `src`), never a post-merge master commit. I hold the investigation
to integrate it, so my instance (`7a0f7ce83086af77`) is on its hold history and this review cannot
satisfy the queue-row independence check; the row needs a `Verdict: FIT TO QUEUE` review at the
final PR head from an instance that never held `decoder-composition--deferred-lf-origin`.

Reviewer instance: 7a0f7ce83086af77
