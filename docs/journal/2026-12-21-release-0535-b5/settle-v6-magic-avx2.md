# B5 independent adversarial review: atlas-settle-v6 (S) and atlas-magic-avx2 (M) on the 0.5.35 default path

Reviewer: independent B5 reviewer (not the implementer of S or M, and not the author of the 0.5.35 Cargo.toml promotion).
Tree reviewed: HEAD 55a0ea1ec1 plus the uncommitted working-tree promotion in Cargo.toml. During the review the coordinator added a diagnostic `kernel_hit!` macro and `src/kernel_hits.rs`; these touch crc.rs:461/466, pooled.rs:138/142 and out_tail_tour.rs:919/922. They are safe code and expand to nothing unless the non-default `kernel-hits` feature is enabled. Line numbers below are for the current working tree.

## 1. Inventory: unsafe compiled into a default build only because of S or M

| # | item | file:line | what it does | arch / miri gating | CPU-feature check |
|---|---|---|---|---|---|
| S1 | `unsafe fn clmul_finish_4lanes`, `#[target_feature(enable="pclmulqdq,sse4.1,ssse3,sse2")]` | src/crc.rs:394-451 | Tree-folds four 128-bit CLMUL lanes and Barrett-reduces them to the 32-bit CRC. Register-only intrinsics: no pointers or memory. | `all(feature="atlas-settle-v6", target_arch="x86_64")`; no `not(miri)` | Only caller is S2, which has a superset of these features. Inlined into S2 (objdump shows no separate symbol). |
| S2 | `unsafe fn clmul_update_clean_rle1_v6_avx2`, `#[target_feature(enable="avx2,pclmulqdq,sse4.1,ssse3,sse2")]` | src/crc.rs:481-561 (raw loads at 494-497 and 526-529) | One fused pass: an AVX2 equal-neighbour mask finds RLE1 quartets while a 4x128 CLMUL fold computes the CRC. It returns `Clean(crc)`, or `Quartet{prefix_len = b*64, prefix_crc}` when the first block containing a quartet is found. Four unaligned 32-byte loads per 64-byte block at `p+b*64+{0,1,32,33}`. | x86_64 only; no `not(miri)` | See S3 |
| S3 | `unsafe { clmul_update_clean_rle1_v6_avx2(..) }` in safe `pub fn try_update_clean_rle1_v6_with` | src/crc.rs:457-477 (unsafe at 463) | Dispatch. The unsafe call runs only when `k.avx2 && k.clmul && data.len() >= 129`; otherwise portable `has_rle1_quartet` + `update` runs. | x86_64 branch only; other arches take the portable path | Runtime check through the `Kernels` invariant. `Kernels` fields are private (compile_fail doctest at lib.rs:190). `detect()` sets `avx2` only when `avx2 && bmi1` are detected and `clmul` only when `pclmulqdq && sse4.1 && ssse3` are detected (lib.rs:222-231). SSE2 is the x86_64 baseline. The only other route is `unsafe Kernels::new_unchecked`, which puts the obligation on its caller. |
| S4 | settle-v6 use sites in `PageSettlement::settle` | src/open/out_tail_tour.rs:167-205, 216, 263-270 | Safe code with no `unsafe`. It takes `Clean` as the chunk CRC. On `Quartet` it keeps a prefix hint and reuses `prefix_crc` only when `prefix_len <= first_rel && prefix_len <= self.at - at`. | none | n/a. This is a correctness obligation (bytes before the first run are unchanged by expansion), not a memory-safety one. All indexing is bounds-checked. |
| M1 | `unsafe { find_blocks_avx2_stride2(..) }` inside **safe** `pub(crate) fn find_blocks_stride2` | src/magic_avx2.rs:51-57 | Wrapper. Its precondition (AVX2 present) is enforced only by `debug_assert!`. | Module is `#[cfg(all(feature="atlas-magic-avx2", target_arch="x86_64"))]` (lib.rs:135-136) | The **caller** checks: `find_blocks` (pooled.rs:135-143) runs `is_x86_feature_detected!("avx2")`, which in std_detect also checks OS XCR0 YMM state, and dispatches only when it is true. The test caller (pooled.rs:988) checks the same thing. There are no other callers. |
| M2 | `unsafe fn find_blocks_avx2_stride2`, `#[target_feature(enable="avx2")]` | src/magic_avx2.rs:59-160 (loads at 102-106 and 115, 117) | A 16-pattern 3-byte nibble-bloom over even offsets (stride 2), 32 positions per iteration. It has a scalar tail, and every hit is confirmed by `confirm16_stripe`. Loads: `_mm_loadu_si128` from five 16-byte stack tables, and `_mm256_loadu_si256` at `data+q` and `data+q+2`. | x86_64 only; no `not(miri)` | AVX2 only (SSSE3 `pshufb` and `ptest` are subsumed). Runtime-checked by the M1 caller. |
| M3 | `confirm16_stripe` (safe, `#[cold] #[inline(never)]`) | src/magic_avx2.rs:28-46 | Exact confirmation with `read48`. Canonical `q4` ownership filter. | — | Safe indexing (`data[q2..q2+2]`), so it panics rather than causing UB. |

The S and M items contain no `get_unchecked`, no `unsafe impl` and no writes through raw pointers. The CLMUL v5 kernel `clmul_update_clean_rle1_avx2` (crc.rs:278) is pre-existing and is no longer reached from settle when S is on.

Generic-x86_64 codegen check (release objdump of a binary built on the default features): ymm, pclmul and pshufb instructions occur **only** inside `clmul_update_clean_rle1_v6_avx2` and `find_blocks_avx2_stride2`. `pooled::find_blocks` reads the std_detect cache (`test %ax,%ax; js`) before it branches to the AVX2 path, and no AVX2 code was inlined into a caller without the feature. aarch64 and other targets compile neither M nor S1-S3 (cfg `target_arch="x86_64"`). On those targets S reduces to the portable branch of S3 plus the safe S4.

## 2. Prior review

**PR #3814** (merged as 561bcddf31). Review id **6431989793**: "B5: PASS / C6: FIT TO QUEUE", an independent cold review at head `d0593bd3e77b4b71c695989356c4d8e2db255773`. It explicitly covers `clmul_finish_4lanes`, `try_update_clean_rle1_v6_with`, `clmul_update_clean_rle1_v6_avx2`, out_tail_tour.rs L167-273, `find_blocks_stride2`, `find_blocks_avx2_stride2`, `confirm16_stripe`, the `find_blocks` dispatch and the lib.rs:135 gate. Its non-blocking notes on my scope:
- (1) the safe `find_blocks_stride2` wrapper relies only on `debug_assert`;
- (7) `from + 4` could be `saturating_add`;
- (8) a stale "Wait:" comment at crc.rs:431.

The review was posted under the owner's GitHub account, with independence stated in its text. I cannot verify the reviewer's identity beyond that.

Changes since the reviewed head: `git diff d0593bd..HEAD` shows **no change** to src/crc.rs, src/magic_avx2.rs, src/pooled.rs, src/lib.rs or src/rle.rs. src/open/out_tail_tour.rs changed only in hunks @666, @689 and @1867 (the `spell-xmm8` leaf, which is off by default, and test fixtures). The settle-v6 region L160-275 is unchanged. The only working-tree edits in scope are the safe, feature-off `kernel_hit!` counters. **The prior B5 PASS therefore applies to unchanged code for S1-S4 and M1-M3.**

#3835 has no reviews or comments in scope. #3847 (b9ea8b2033) touched out_tail_tour.rs outside the S region only.

What the prior review did not cover: these pieces composed as **the default** with worker-kernel-stack + R + B. I checked whether that composition changes any precondition (section 3). It does not.

## 3. Adversarial re-review (done anyway, because S and M now ship by default)

### S2 bounds
`len >= 129` gives `blocks = (len-1)/64 >= 2`. The block-0 loads span `[0, 65)`. Block `b` (for `1 <= b < blocks`) loads `[b*64, b*64+65)`, and `(blocks-1)*64 + 65 = blocks*64 + 1 <= len` because `blocks*64 <= len-1`. That is in bounds with zero slack at the maximum (`len ≡ 1 mod 64`). Tail: `done = blocks*64 >= 128`, so `data[done-2..]` and `data[done..]` are valid safe slices. No arithmetic overflow is possible (`len` is a slice length and `b*64 < len`). Alignment: only `loadu` is used. Aliasing: read-only `&[u8]`.

### S2/S4 correctness of prefix reuse
- Quartets are caught as follows:
  - **Inside a block:** `m & m>>1 & m>>2`, where `m` bit `i` means `d[i]==d[i+1]`, and bit 63 compares the block's last byte with the next block's first.
  - **Starting at `b*64-2` or `b*64-1`:** the cross-term from `prev_top2`.
  - **Starting at `done-2` or later:** the tail `has_rle1_quartet(&data[done-2..])`.
- `prefix_crc` is the CRC of `data[..prefix_len]` from `state`. S4 reuses it only when `prefix_len <= first_rel`, where `first_rel` is the first run record `find_runs` produced over the same `out[at..*d]`.
- Expansion rewrites only bytes at or after `first`: `copy_within(first..)`, and fills from `dst >= first`. The bytes in `[at, at+prefix_len)` are therefore identical before and after expansion.
- A boundary quartet (start `< prefix_len`) forces `first_rel < prefix_len`, so the hint is dropped and the code falls back to the full `update_with`.
- If `find_runs` returns `Err` with `last == false` and no earlier run, `runs` is empty and no expansion happens, so reusing the prefix is exact.
- `self.at - at` cannot underflow: `self.at = *d - carry`, with `carry <= end - src` or `carry_default <= data.len()`. In any case the slice is bounds-checked.

### M2 bounds
With `len >= 6`:
- `last_probe = ((len-2)/4)*4 <= len-2`
- `to2 = ((len-3)/2)*2 <= len-3`
- `scan_end = min(to_clamped+2, to2) <= len-3`
- `limit = min(scan_end+2, len-2)`

Loop guard `q+32 <= limit <= len-2`:
- the load at `q` covers `[q, q+32)`;
- the load at `q+2` covers `[q+2, q+34)`, and `q+34 <= len`.

Lanes are restricted to the even bytes `0..=30` (`& 0x5555_5555`), so `q+lane+2 <= q+32 <= len-2`. The scalar tail reads `data[q..q+3]` with `q <= scan_end <= len-3`.

Short, zero and truncated inputs:
- `len < 6` returns early;
- `from+4 > to_clamped` returns early;
- `q > scan_end` returns early;
- a `to` beyond `len` is clamped;
- a `from` beyond `len` returns early.

A `from` or `to` that is not a multiple of 4 is only `debug_assert`ed. In release, an odd `from` makes `q` odd, which mis-phases the stride-2 bloom and could **miss** candidates, but it cannot read out of bounds: the loop bounds never use parity, and the confirmations are safe-indexed. Every caller passes multiples of 4:
- `block_magics` uses `stripe = …*4` and `last_probe`;
- `par_fused::candidates` and `placed::contiguous::candidates` use `width = …*4` and `64<<10` steps;
- `pooled_inc` is research-only.

`from` near `usize::MAX` overflows `from + 4`. That panics in debug and, in release, still returns via `q > scan_end`. The same expression exists in the pre-existing scalar path. It is not reachable, because `from <= last_probe(len)`.

Completeness: a magic at `bit` owned by stripe `(from, to]` has even `q2 = (bit+d)/8` with `d ∈ 8..=23`, `q2 >= 2` and `q2 <= q4+2 <= to_clamped+2`. Because the magic fits, `q2+3 <= len`, so `q2 <= to2`, and `q2` lies in `[max(from,2), scan_end]`, which is scanned. The canonical `q4` filter in `confirm16_stripe` equals `find_blocks_scalar`'s ownership.

### Composition with worker-kernel-stack, R and B
S consumes only the safe slice `&out[at..*d]` that the speller produced, plus `Kernels`. M consumes only the raw input slice. Neither has a precondition that the other default pieces establish, so the composition introduces no new obligation.

### Differential and guard-page harness (mine)
Harness: docs/journal/2026-12-21-release-0535-b5/guard-page-harness/src/main.rs. It links to mibz2 with default features, builds with release opt-level and debug-assertions plus overflow-checks, and places every buffer with a PROT_NONE page immediately **before** (head placement) or **after** (tail placement), so any over- or under-read faults.

- **M through the public `pooled::block_magics`:**
  - Inputs: random, magic-byte-dense (bloom-saturating), all-zero, all-0xFF, and 3-symbol data. Each has up to 12 planted 48-bit magics at random bit offsets, and half also have a magic truncated across the buffer end.
  - Lengths 0..=1100, plus 4093-4097, 8191, 65540, 131075 and 262147, at t ∈ {1,2,3,5,7,10,13}: **231,700 cases, ~157k magics, all equal to a brute-force bit-by-bit `read48` reference.**
  - Stripe-split sweep, lengths 0..=400 × t=1..=48 (every multiple-of-4 split those thread counts generate): **57,744 cases equal.**
- **S through the public `crc::try_update_clean_rle1_v6_with`:**
  - Lengths 0..=1200 × 6 reps × head and tail placement × 3 seeds × {scalar, detected} Kernels, with 0-3 inserted triples or quartets at random positions (including 64-byte-boundary straddles by chance).
  - **86,472 cases (45,366 Quartet results).** `Clean` ⇒ no quartet and CRC equals `update_bytewise`. `Quartet` ⇒ a quartet exists, `prefix_len <= len`, `prefix_crc` equals `update_bytewise(prefix)`, and `prefix_len <= first_quartet + 2`.
- No faults and no mismatches.

### Repository tests
- `cargo test --lib -- i1b_matches_scalar_every_stripe clean_rle1 crc::` in a debug build: 8 passed.
- `cargo test --lib -- out_tail_tour pooled:: crc:: placed::` in a debug build: 45 passed.
- `i1b_matches_scalar_every_stripe` compares AVX2 to scalar for lengths 0..=128 and every multiple-of-4 `(from,to]` pair on 512 B.
- `clean_rle1_v6_matches_bytewise_and_prefix` checks every length 0..=512 and quartets at every position for 11 boundary lengths.

### Fuzz smoke
- `examples/fuzz 90 - - mixed`, release, default features, AVX2+CLMUL host: **13,704 cases, 0 failures**. It includes sequential and `decode_parallel`/`BzReader::parallel` pipeline candidates against libbzip2.
- Reach into S and M per case was not counted (`kernel-hits` was off). `decode_parallel` necessarily runs `candidates` → `find_blocks` on AVX2 hosts.

### Miri coverage (gap)
No `miri_`-named test reaches S2 or M2, and none reaches the S/M branches of S3 or M1. In the default Miri job, std_detect reports runtime-detected features as absent, so `Kernels::detect()` is scalar and `is_x86_feature_detected!("avx2")` is false. Miri therefore runs only:
- the portable branch of `try_update_clean_rle1_v6_with` (when a `miri_` test reaches settle);
- `find_blocks_scalar`.

The miri.yml "+avx2,+pclmulqdq" step filters to `miri_compact*`/`miri_runs_*` and does not include `i1b_*` or `clean_rle1_v6_*`. The prior review recorded the same gap. Miri was not run here: only stable 1.99.1 is installed, without nightly or the miri component.

Current coverage of S2 and M2:
- native unit tests on AVX2+CLMUL hardware;
- my guard-page differential above;
- fuzz.

## 4. Verdicts

| item | file:line | prior B5 | changed since? | verdict |
|---|---|---|---|---|
| S1 `clmul_finish_4lanes` | src/crc.rs:394-451 | #3814 review 6431989793 PASS @d0593bd | no | **PASS.** Proof scope: register-only arithmetic, so there is no memory-safety obligation beyond the CPU features, which the only caller (S2) guarantees. Exactness is shown by tests and my differential, not by proof. |
| S2 `clmul_update_clean_rle1_v6_avx2` | src/crc.rs:481-561 | same | no | **PASS-WITH-NOTE.** Proof scope: in-bounds reads for every `len >= 129` (argument above, guard-page tested at both edges for 129..=1200). Feature soundness rests on the `Kernels` invariant. The note is the Miri gap. |
| S3 dispatch `try_update_clean_rle1_v6_with` | src/crc.rs:457-477 | same | only safe `kernel_hit!` lines added (feature-off no-op) | **PASS.** The runtime feature check comes through the private-field `Kernels` invariant; an `unsafe new_unchecked` caller carries the obligation. |
| S4 prefix-CRC reuse (safe) | src/open/out_tail_tour.rs:167-205, 216, 263-270 | same | no | **PASS.** No unsafe. Correctness argument above; the hint is dropped on boundary quartets. |
| M1 safe wrapper `find_blocks_stride2` | src/magic_avx2.rs:51-57 | same (its note 1) | no | **PASS-WITH-NOTE.** No reachable UB: the single production caller runtime-checks AVX2. But a safe `pub(crate) fn` whose soundness depends on its caller is a latent soundness hole inside the crate (a future caller in safe code could execute AVX2 on a pre-Haswell CPU, including in release artifacts built for generic x86_64). Smallest fix: mark it `unsafe fn` with a `# Safety` line, or make the check unconditional (`if !is_x86_feature_detected!("avx2") { return find_blocks_scalar(..) }`). The check is one cached atomic load. Not blocking. |
| M2 `find_blocks_avx2_stride2` | src/magic_avx2.rs:59-160 | same | no | **PASS-WITH-NOTE.** Proof scope: in-bounds for every `len` and every `from`/`to` (including values that are not multiples of 4, exceed `len`, are zero, or come from short or truncated input). Only completeness, not safety, depends on `from` being a multiple of 4, which every caller guarantees. Exactness against brute force covers 289k guard-page cases. Notes: the Miri gap; `from + 4` should use `saturating_add` (cosmetic, unreachable). |
| M3 `confirm16_stripe` (safe) | src/magic_avx2.rs:28-46 | same | no | **PASS** (safe indexing). |
| M dispatch in `find_blocks` (safe) | src/pooled.rs:135-143 | same | only safe `kernel_hit!` lines added | **PASS.** Runtime `is_x86_feature_detected!("avx2")`, confirmed in the release disassembly. |

**OBJECTIONS: none.** No S or M intrinsic runs without a runtime CPU check on generic x86_64. No out-of-bounds read is possible at buffer ends or on truncated streams. No UB on malformed input was found.

## Recommendations (non-blocking, may follow the release)
1. Close the Miri gap. Add small `miri_`-named variants of `i1b_matches_scalar_every_stripe` (for example lengths 0..=80 and a few stripes) and of `clean_rle1_v6_matches_bytewise_and_prefix` (for example n ∈ {129, 192, 193, 257} with a few quartet positions). Add them to miri.yml's `+avx2,+pclmulqdq` step and its `--list` guard. Miri implements the AVX2 and pclmulqdq shims used here, and compile-time features make `is_x86_feature_detected!` and `Kernels::detect()` true under Miri.
2. Make `find_blocks_stride2` `unsafe fn`, or check AVX2 inside it (M1 note; same as #3814 note 1).
3. Tidy: `from.saturating_add(4)` (magic_avx2.rs:79) and the stale "Wait:" comment (crc.rs:431).
4. For the routing gate, confirm with `--features kernel-hits` (the coordinator's planned tests/kernel_routes.rs) that the public APIs actually hit `SettleV6Avx2` and `MagicAvx2` on the i9, so the fuzz and parity gates demonstrably reach S and M.
