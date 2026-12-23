# Independent B5 review of #3397 (aarch64 NEON and PMULL kernels)

Investigation `decoder-composition--review-3397-neon-pmull` (hold session f00d817f73da, acquired
2026-12-15T09:11Z). Owner direction of 15 December 2026 (#3420, `docs/journal/decisions.md`),
item (1): independent B5 safety reviews of #3399 and #3397 proceed in parallel with 0.5.28.

**Question.** Is #3397 at `f11bdeab686df142b291ffb6227107ef5964820b` sound to integrate after
0.5.28, towards 0.5.29, or does it have findings to resolve?

**Reviewer's involvement.** I did not write or previously review any of #3397's code
(`build/aarch64-neon-pmull` `ba4afe19` or its rebase). The proof scope is the new `unsafe`
in `src/crc.rs` (`pmull_update`), `src/mtf.rs` (`NEON_STEPS`, `second_neon`, `mtf_neon`),
`src/runs.rs` (`front_neon`) and `src/rle.rs` (`unrle_neon`, `find_runs_neon`), plus the
`Kernels` invariant in `src/lib.rs` and every dispatch site. x86_64 code is out of scope
except where the PR changes it (only test literals, `bwt::prefetch` under Miri, and docs).

## Method

1. **Line-by-line argument check.** Every `unsafe` block was read against its `SAFETY`
   comment, and every bound was re-derived independently (below). `front_neon` was
   also compared structurally with `front_avx2`, which it twins.
2. **Miri, aarch64 target, `+aes`** (nightly `miri 0.1.0 995a6320 2026-12-14`, local), running the
   PR's Miri tests and the reviewer's tests (`adversarial.rs`, `fresh.rs`, `oob_syms.rs` here, appended
   to `src/runs/tests.rs` in a local copy only).
3. **Debug build under `qemu-aarch64 -cpu max`** (NEON, AES, PMULL detected), with overflow checks
   and `debug_assert!` on, because the PR's native CI tests run `--release` only. The release
   build also ran the reviewer's 20,000-case randomised differential.
4. **Mutation testing.** Six mutants each weaken one bound that a `SAFETY` comment relies on
   (`mutants.sh`). Each was run under Miri on the PR's tests and the reviewer's tests.

## Results

### Bounds re-derived

- **`Kernels`.** The `neon`/`pmull` fields are private and `cfg(aarch64)`. They are set true
  only in `detect()`: `pmull` requires `neon`, `aes` and `pmull`, and `aes` is the Rust feature
  that covers `vmull_p64`. `restrict` only clears. `new_unchecked` and `scalar` set them false.
  Every literal in `src/parallel.rs` tests uses `..Kernels::scalar()`. Every dispatch
  (`crc.rs:62`, `mtf.rs:44`, `rle.rs:19`, `rle.rs:507`, `runs.rs:318`) is gated on the
  matching flag. **Holds.**
- **`pmull_update`.** It is entered only with `len >= 128`, so `blocks >= 2`. The loop
  `b in 1..blocks` loads `b*64 + {0,16,32,48} + 16 <= blocks*64 <= len`. The `tail` stores go to
  `i*16 + 16 <= 64`. `u128` to `uint8x16_t` is a same-size bit pattern. **Holds.**
- **`mtf_neon`.** `ll.reserve(max)` on a cleared `Vec` gives `capacity >= max`.
  - The 64-byte store runs only when `n + 64 <= max`.
  - `write_bytes` runs only after `n + run <= max`.
  - `*out.add(n)` runs only after `n >= max` → `Err`.
  - `set_len(n)` covers bytes `0..n`, all written.
  - `NEON_STEPS` is indexed at `nn < 32`. `second_neon` gets `t = nn - 32 <= 223` from `.min(255)`.
  - Every `tbl` index is below 32.

  **Holds.**
- **`second_neon`.** It touches row 0 (`t < 16`), rows 0 and 1 (`t < 32`) or rows 0 to 13, of
  a 224-byte buffer. The lane arithmetic `idx + 16j <= 223` cannot wrap. **Holds.**
- **`front_neon` pass 1.**
  - Vector loads cover `wi*64 + 64 <= m`.
  - `lit`/`one` writes reach at most index `n64 + 2 < m/64 + 3 = words`.
  - The tail loop reads `syms[wi*64 + t]` for `t < rem`.

  **Holds.**
- **`front_neon` pass 2.**
  - `seek!` reads `lit[wi]` only for `wi <= last = end/64 < len`.
  - `*spw.add(tz)` reads index `< end < m`, because bits past `end` are masked in the EOB word.
  - `count!`'s unaligned 8-byte read ends at byte `8*last + 14`, inside the `>= last + 3`
    words written.
  - The records stay within `m + slack + 2`. There is one per literal, plus the first run.
    The extra records of runs longer than `CAP` are charged to `slack`, which is checked
    before any write.
  - The `rows` buffer (`MaybeUninit`, 224 bytes) is fully initialised by
    `copy_nonoverlapping` before any read.

  **Holds.**
- **`unrle_neon` / `find_runs_neon`.**
  - The 64-wide stride guard `i + 80 <= n` covers five 16-byte loads.
  - The 16-wide guard `i + 19 <= n` covers loads at `i..i+3`.
  - `j < i + 64` (`trailing_zeros` of a non-zero mask). The count byte is read with
    `rle.get(j + 4)`.
  - All output goes through safe `Vec` methods.

  **Holds.**

### Tests

| run | result |
|---|---|
| Miri aarch64 `+aes`: PR's `crc::miri_`, `rle::miri_` (3), `runs::miri_runs_front` (2), plus reviewer's `miri_b5_review_neon_adversarial` | 7 passed, 0 UB (1408 s) |
| Miri aarch64 `+aes` (round 2): reviewer's `fresh_runs_exact_capacity`, `out_of_alphabet_symbols` | 2 passed, 0 UB (241 s) |
| qemu-aarch64 debug: `--lib` (241 passed, 6 ignored), `kernels` 3, `mtf_kernels` 4, `corpus` 2, `decode` 14 | all passed |
| qemu-aarch64 release (round 2): reviewer's three tests (20,000 random cases) | 3 passed |
| Exact-head GitHub checks at `f11bdeab` (incl. `tests (ubuntu-24.04-arm)`, `tests (macos-15)`, both `miri`) | all success |

### Mutants (Miri, aarch64 `+aes`)

| mutant | killed by |
|---|---|
| `mtf_neon` 64-byte store guard `n + 64` → `n + 48` | **reviewer's** `miri_b5_review_neon_adversarial` (16-byte store past allocation); no PR Miri test reaches `mtf_neon` |
| `unrle_neon` stride guard `i + 80` → `i + 72` | PR's `rle::tests::miri_edge_runs` |
| `find_runs_neon` guard `i + 19` → `i + 18` | PR's `rle::tests::miri_edge_runs` |
| `pmull_update` loop `1..blocks` → `1..=blocks` | PR's `crc::tests::miri_detected_crc_lengths_and_alignments` |
| `front_neon` `words = m/64 + 3` → `m/64 + 1` | **survived** the PR's tests (each test reuses one `Runs`, so earlier capacity hides it); killed in round 2 by the reviewer's `miri_b5_review_fresh_runs_exact_capacity` (8-byte access past a 40-byte allocation) |
| `front_neon` second level `.min(255)` → `.min(256)` | equivalent within `Symbols`' domain (`s < eob <= 257`); killed in round 2 out of domain by the reviewer's `miri_b5_review_out_of_alphabet_symbols` (`second_neon`'s `debug_assert!(t < 224)`) |

All six mutants are killed once the reviewer's tests are included. Raw outputs: `mutants.out`, `round2.txt`.

## Findings

No safety defect was found in the new `unsafe`. Requested corrections, none blocking:

1. **Miri does not reach `mtf_neon`.** The `aarch64.yml` `miri` job runs `crc`, `rle` and
   `runs::miri_runs_front` only, and `tests/mtf_kernels.rs` is an integration test that runs
   natively, not under Miri. The 64-byte store mutant was caught only by the reviewer's test.
   Add a Miri-sized lib test for `mtf_neon` (the reviewer's `adversarial.rs` is one) and
   select it in the job.
2. **The `front_neon` reservation is not pinned by a test.** Shrinking `words` survives the
   PR's Miri tests (the same holds for `front_avx2`'s twin). A test that builds each block on
   a fresh `Runs` at word edges (`fresh.rs`) pins it.
3. **The `trusted` contract is now incomplete.** `Runs::trusted`'s doc and `fill`'s `SAFETY` comment say only
   `front_scalar` or `front_avx2` set `trusted`, but `front_neon` sets it too. There is no
   consumer on aarch64 (`fill_avx2_trusted` is x86_64-only), so there is no UB today. I
   re-derived that `front_neon` establishes the same invariant: every record has
   `1 <= len <= CAP`, and the counts sum to `n <= max_len`. Name it in both comments, so that
   a later aarch64 trusted fill inherits a true precondition.
4. **Big-endian aarch64.** `cfg(target_arch = "aarch64")` includes `aarch64_be`
   (tier 3). The bit packing (`vreinterpretq_u64_u8` with `vgetq_lane_u64`) and the CRC's
   `u128` transmute assume little-endian. Memory safety does not depend on endianness:
   every derived index is bounded by a `trailing_zeros` within a checked window. Output
   and CRC acceptance could still be wrong there. Gate the kernels on
   `target_endian = "little"`, or state that aarch64_be is unsupported.

Also noted:
- **Sequencing with #3399.** `mtf_neon` and `front_neon` read `&[u16]` symbols, and #3399's u8+pos256
  handover changes that representation. Whichever lands second re-ports or drops those
  two kernels. `crc` and `rle` are independent of symbol width (the claim's
  stop_test already allows keeping only the passing sub-kernels).
- **Fuzzing.** There is no aarch64 cargo-fuzz run. The reviewer's 20,000-case randomised
  differential under qemu and 160 cases under Miri stand in for it in this review.

**Verdict:** sound to integrate after 0.5.28 towards 0.5.29, subject to the ordinary gates.
Findings 1 to 3 are cheap test and comment changes that should land with the PR. Finding 4
is a one-line `cfg` choice.
