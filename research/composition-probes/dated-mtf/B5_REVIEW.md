# Independent B5 review: dated MTF selection (PR #3510)

- **Audited head:** `a1405d9c0828d858d85877c8ba040ed77d635ea8` (`research/dated-mtf`).
- **Scope:** [split.rs](split.rs) as staged by [build.py](build.py) into the
  AVX2 branch of `mtf_compact_with_syms` (arm `dates`, pins `ab466814`,
  `3949c3e2`, `6672431c`), its caller gate and [B5.md](B5.md). `dates.rs`
  and `separate.rs` are exploration listings that no reader compiles; they
  were not audited and must not be ported without their own review.
- **Reviewer:** a fresh session distinct from the implementer (frontier
  session `08e5d8915bc2`), on a 4-CPU x86-64 VM with AVX2 and BMI2.
  Frozen data, verdicts and the implementer's files are unchanged.

## Verdict

**No material objection. B5 is satisfied for this research scope.** The
STOP verdict on the combination stands; nothing here is a production or
adoption judgement. A production port would need its own B5 round.

## What I checked, and how

1. **Memory safety does not rest on the chronological invariant.** Every
   memory access in `shift` is a checked array index made in range by
   masking (`j & 31`, `group & 31`, `tz & 63`, `next & 2047`). If the
   induction in B5.md were false the result would be wrong bytes, not UB.
   `pack` uses checked indexing; its worst case is a panic. A panic inside
   `fill` unwinds before `set_len`, leaving `ll` cleared (length 0). The
   implementer's "no assumption about ranks … required for memory safety"
   holds.
2. **`unsafe` operations.** Two transmutes between `__m256i` and
   `[u8; 32]` (equal size, all bit patterns valid); register-only AVX2
   compare/sub/movemask and BMI2 `pdep`; one `set_len`. `fill` is
   `#[target_feature(enable = "avx2,bmi2")]`; the staged call site is
   inside `if k.avx2` and adds `is_x86_feature_detected!("bmi2")`
   (confirmed in the staged `src/mtf.rs`). B5.md correctly notes AVX2
   does not imply BMI2.
3. **`set_len(n)`.** `reserve(max)` precedes the `spare_capacity_mut()[..max]`
   borrow; `n <= max` is maintained (`n >= max` and `run > max - n` checks
   precede writes, so `max - n` cannot underflow); `n` advances only after
   the literal or full run is written, including on every error return;
   the borrow ends with the closure. Run accumulation is bounded by
   `MAX_RUN_WEIGHT = 2^21`, so `run: u32` cannot overflow.
4. **`pos256` handling.** Out-of-range or non-increasing patches return
   `Internal`; `cursor <= stop < bytes.len()` before slicing, and the final
   `cursor <= bytes.len()`.
5. **Invariant (correctness) argument.** Rechecked by hand: the reset ends
   `[0,64,128,192,255,…]` match groups 4..0 at `next = 256` (63 live in
   group 0); `trailing_ones` of the "end < rank" mask is the first lane
   with end ≥ rank, which is never past group 0 because its lane is
   saturated at 255; `end_j − rank` is the zero-based ordinal from the low
   (oldest) end, strictly below that group's live count, so `pdep` cannot
   select a future bit; only lanes below `j` gain one and they were < rank
   ≤ 255. Lane 31 dropped on a group shift is always a saturated duplicate.

## Reproduction (this session)

| check | result |
|---|---|
| `mtf::dates::checks` (release) | 3 pass; 659,184 checked moves, 35,906,545 symbols, outcome counts [3055, 2869, 775, 485], identical to B5.md |
| same, test profile (debug assertions on) | 3 pass |
| full library, `dates` arm (release) | 256 pass, 6 ignored |
| clippy `-D warnings` | clean |
| Miri `nightly-2026-12-15`, strict provenance, `small` | pass (crosses one pack boundary) |
| fuzz profile, classic / read-api / pipeline, 30 s each | 58,935 / 1,123 / 548 cases, 0 failures |
| `mutants.py` | clean passes; all 8 mutants detected |
| reviewer differential [review_checks.rs](review_checks.rs), debug assertions on | pass: 6 rank patterns (all 255, all 1, alternating 1/255, ascending, descending, xorshift) × 400,000 `shift` moves (223 packs each) against a naive rotate, plus 100,000-symbol `fill` per pattern |

## Advisory notes (non-blocking)

- B5.md's "261 tests" refers to the `dates-lf` arm; I ran the `dates` arm
  (256 + 6 ignored). I did not run the LF arm's extra tests.
- Whole-decoder fuzz rarely reaches `dates::fill`: `prefer` needs ≥ 8,192
  symbols with ≥ 128 of the first 256 at or above 33. The module-level
  differentials are the effective evidence; a port should add a fuzz
  target that routes there.
- `shift` uses AVX2 intrinsics from an `#[inline(always)]` function without
  `#[target_feature]`. Sound under its documented precondition, but a
  production port should put `#[target_feature(enable = "avx2,bmi2")]` on
  it so codegen never depends on inlining.
- `pdep` is microcoded on AMD Zen 1/2; any dispatch would need measurement
  there (B5.md already says so).
