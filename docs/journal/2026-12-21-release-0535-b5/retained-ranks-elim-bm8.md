# B5 review: `retained-ranks` (R) and `atlas-elim-bm8` (B) as defaults (mibz2 0.5.35)

Reviewer: an independent adversarial agent (not the implementer). Tree: HEAD `55a0ea1ec1` plus the uncommitted `Cargo.toml` default promotion. Repository files: read-only. Builds used `CARGO_TARGET_DIR=/tmp/claude-0/s/284127576866/scratchpad/b5-rb-target`, and mutants were built in a scratch copy of the crate.

**Overall verdict: PASS-WITH-NOTES. There are no objections.** Each unsafe item that R or B puts on the default path already has an independent B5 PASS. The code is byte-identical to the reviewed heads. I re-derived every argument for the new context: a default build, generic x86_64, malformed input, and R and B composed. All of them hold.

## 1. Inventory: code that reaches a default build only because of R or B

### R (`retained-ranks`): no new `unsafe`

| id | site | what it does |
|---|---|---|
| R1 | `src/open/endpoint/out_scratch_flat/retained.rs:24-119` `rank_nodes_from_edges` | Builds the `Narrow` arena directly in retained coordinates. The file has `#![forbid(unsafe_code)]` (line 18) and every access is bounds-checked. **It establishes invariant I for the unsafe eliminators.** |
| R2 | `out_scratch_flat.rs:455-485` `induced_rank_edges`; `:487-575` the retained branch of `induced_out_scratch_flat_with` (`hdr_words = 5*ns`, `split_at_mut`) | Safe. Its result flows into `eliminate_plain` (B1 or the pre-existing scalar `eliminate_narrow`). |
| R3 | `src/open.rs:301-303`, `372-374` (`to_field = thin_a`); `931-940` (`try_rank`, arena sizing `5ns + 4*nodes_most`); `1011-1023` (`rank_cursors`); `1046-1066` (fallback rebuild `sw[1] += first[a] + thick_seen[a]`); `1192-1230` (dispatch, `induced_inline_short` fallback) | Safe control flow and arithmetic. |
| R4 | `src/open/checks.rs:273`, `retained.rs:121+`, `open.rs:3600+` | Tests only. |

Unsafe code that R reaches: the `eliminate_plain` dispatch (`out_scratch_flat.rs:1746-1763`) runs on a retained-built arena. On x86_64 with AVX2 it goes to B2. Otherwise it goes to the pre-existing default `eliminate_narrow` (`:1853`) on little-endian targets, or to safe `eliminate::<false>` on big-endian targets.

### B (`atlas-elim-bm8`): all gated `all(feature="atlas-elim-bm8", target_arch="x86_64", not(miri))`

| id | site | what it does | CPU-feature handling |
|---|---|---|---|
| B1 | `out_scratch_flat.rs:1756-1759` (in `eliminate_plain`) | `unsafe { self.eliminate_narrow_bm8_avx2(..) }` | **Runtime check:** `crate::Kernels::detect().avx2` (`src/lib.rs:222-232`), which is `is_x86_feature_detected!("avx2") && is_x86_feature_detected!("bmi1")`. std's detection includes the OS XSAVE/YMM check. If the check fails, the code falls through to scalar `eliminate_narrow`. |
| B2 | `out_scratch_flat.rs:2033-2160` `eliminate_narrow_bm8_avx2` | `#[target_feature(enable="avx2")] unsafe fn`. Does raw-pointer arena link and width/word reads and writes through `NarrowArena` (`:2171-2210`, pre-existing). Inline 32+32-byte tape join with `_mm256_loadu_si256` / `_mm256_storeu_si256` on `v = tape.v.as_mut_ptr()`. | Requires only AVX2, and it is reached only through B1. |
| B3 | `out_scratch_flat.rs:2627-2648` `copy_avx2_no_memmove` | `#[target_feature(enable="avx2")]` 32-byte unaligned load/store copy | Called only from B4. |
| B4 | `out_scratch_flat.rs:2652-2710` `put_cold_bm8` | `#[target_feature(enable="avx2")]`. Reads the escaped length with `read_unaligned` at `pa-4`, writes the prefix with `write_unaligned` at `p-4`, calls B3 twice, and falls back to safe `put_cold` (`:2606`, pre-existing, `from_raw_parts_mut`). | Called only from B2. |

**Not on the default path** (cfg also needs `elim-pair33` or `atlas-fused-seal-wire`, both off): `:644-687` and `:1054-1062` (H33 dispatch), `eliminate_narrow_pair33_bm8_avx2` (`:2380+`), and `put_pair_cold_bm8_avx2` (`:2551+`). Test-only: `:3044` and `:3598`.

Target coverage:
- On aarch64, 32-bit x86 and every other non-x86_64 target, B is compiled out and R is safe Rust feeding the existing `eliminate_narrow` (little-endian) or `eliminate::<false>`.
- Nothing in B assumes a feature beyond the SSE2 baseline without a runtime check.
- There is no `.cargo/config.toml` `target-cpu` setting.
- **Generic x86_64 release artifacts are sound on CPUs without AVX2.**

## 2. Prior reviews

| item | prior B5 | reviewed SHA | changed since? |
|---|---|---|---|
| R1–R3 | PR #3812: review **6431126795** (B5 PASS at `a62e5db4`), delta re-reviews 6431142003, 6431146818 and **6431254489** (B5 PASS at `bcb9c9d0`) | `bcb9c9d0` (merged as `90c711f875`, with an identical `src/` diff) | `retained.rs`: **0-line diff** `90c711f875..HEAD`. `open.rs` retained sites: the only changes are F-gated additions (`fused_rank_res`, a constant `None` without F) and re-nesting under `cfg(not(all(out-scratch-flat, atlas-fused-seal-wire)))`. With F off the logic is identical. `induced_out_scratch_flat_with`: the elimination dispatch was split into spiral and non-spiral arms, and with `elim-pair33` off it is equivalent (`eliminate`/`eliminate_plain` → `failed` check → `assign_bottom`). |
| B1–B4 | PR #3814: review **6431989793** (B5 PASS). It names `eliminate_narrow_bm8_avx2`, `copy_avx2_no_memmove` and `put_cold_bm8`, and covers the retained+F composition. | `d0593bd3` (`git diff d0593bd3 561bcddf -- src` is empty) | **Byte-identical** at HEAD. I compared the function bodies of `eliminate_narrow_bm8_avx2`, `copy_avx2_no_memmove`, `put_cold_bm8`, `put_cold`, `eliminate_plain`, `NarrowArena`, `eliminate_narrow`, `FlatSlice::create` and `Kernels::detect` between `561bcddf` and HEAD by md5. All matched. |

PRs #3824 and #3835 contain no B5 review and no `src/` safety change for R or B. #3847 (`b9ea8b2`) changed `out_scratch_flat.rs`, but only pair33-gated (P) code and the not-default F code. B1–B4 are unchanged.

## 3. Adversarial re-review in the new context

### Invariant I
I means:
- `1 <= nodes <= 65536 = NARROW_NODES`.
- `4*nodes <= a.len()`.
- Every link half is below `nodes`.
- Every word start is at most `limit`.
- `limit + 32 <= v.len()` and `stop <= limit`.

**R establishes I.** `rank_nodes_from_edges` checks the following before it returns:
- It asserts `most = 3ns+3 <= 65536` and `a.len() >= 4*most`.
- `emit!` writes all four words of each node through bounds-checked slices. The bottom link starts at 0, so stale arena contents never survive.
- Image ids are asserted in `1..=domain_end`, and ranks are asserted monotone and at most `m`.
- The closure writes six scalar links, and I traced them for `domain_end == 1`, `last == domain_end+1`, `ns == 0` and `ns == 21844` (`most == 65535`). At `id == 65535` the provisional `(id+1)<<16` wraps to 0 in u32. Shl overflow checks only the shift amount, so this does not panic. The value is overwritten at closure.
- The final check is `assert!(domain_end>0 && domain_end<last && last<most)`.
- Words are 0 or `flat_atom(c)` with offset ≤ 255. Here `tape_limit >= 255` is asserted, and `FlatSlice::create` guarantees `4096 <= limit <= min(len-32, 2^19)` with `stop = 256`.

Any violation is a panic before the unsafe code runs, never UB.

Malformed input reaching R:
- The inputs are `n, m, thin, thick, strips_raw`, all produced by the decoder's own first pass.
- A block with too many strips (`ns > cap.strips`) returns `None` before induction (`open.rs`, `construct_capped`).
- `wide(ns)` blocks are refused (`induced_rank_edges` returns `None`).
- `m > 0` and `sum(all) == n` are asserted by the caller.
- `thick[c]` is incremented in lockstep with every strip push (`piece`, `push_strip`), so each image slot is written exactly once.

The stale-header guard is therefore defence in depth. It is unreachable on real blocks, but it is load-bearing if that invariant ever breaks (see note N2).

**B2 (`eliminate_narrow_bm8_avx2`).**
- On entry it asserts `STRIDE==4 && BOTTOM==1`, `nodes in 1..=NARROW_NODES`, `4*nodes <= a.len()` and `limit+32 <= len && stop <= limit`.
- Every arena access goes to node 0 or to an id read from a link half, which is below `nodes` by I.
- Every link written comes from a link read, so I is preserved.
- Unconditional sentinel `prev` writes when a neighbour is 0 go to node 0, which is in bounds. They are overwritten at loop exit.
- Inline join runs only when `m<=32 && n<=32 && end=p+m+n<=limit`:
  - Loads at `pa` and `pb` are each at most `limit` by I, so `pa+32 <= len`.
  - The store at `p` reaches `p+32 <= limit+32`, and the store at `p+m` reaches `p+m+32 <= limit+32 <= len`.
  - Both loads complete before either store, so overlap is harmless.
  - The new word start `p <= limit`.
  - There is no overflow: `m,n <= 8191` and `p <= 2^19`.
- Escaped words (length field ≥ 8191) never take the inline path.
- Termination: each iteration either decreases `left` by at least 1 or breaks (`w.wrapping_sub(1) >= left` catches `w == 0`). This holds even for a malformed list structure, because I alone makes it memory-safe.
- Panic parity with the general loop goes through `step_out_of_range`.

**B4 (`put_cold_bm8`).**
- Escaped-length reads at `pa-4..pa` happen only when `4 <= pa <= len`.
- `total`, `p` and `end` use `checked_add`, and `end > limit` returns a failed tape, the same as `FlatSlice::put`.
- Before any write it checks `pa<=limit`, `pb<=limit`, `pa+m<=p`, `pb+n<=p` and `p<=FLAT_MASK`. On any violation it falls back to safe `put_cold`.
- The prefix write `[p-4, p)` equals `[stop, stop+4)`, which is within `end <= limit`.

**B3 (`copy_avx2_no_memmove`) from B4.**
- With `len <= 32` it does one 32-byte load at `src <= limit` and one store at `dst` with `dst+32 <= end+32 <= limit+32 <= len`.
- For the second copy, `p+m+32 <= limit+32`.
- With `len > 32`, all chunks stay within `[src, src+len)` and `[dst, dst+len)`, and these ranges are disjoint because `pa+m <= p`.
- The first copy's spill past `p+m` is overwritten by the second copy. The second copy's sources lie below `p`, so the first copy never clobbers them.

### Composition R+B
R's I is exactly B2's precondition. This was exercised natively below.

### Miri coverage
- B1–B4 are `not(miri)`, so Miri never runs them, by design.
- Under default features `cargo miri test --lib -- miri_` now compiles and runs:
  - `retained::tests::miri_retained_link_and_tape_bounds`: R1 → general loop vs `eliminate_plain`, which under Miri is the scalar `eliminate_narrow`.
  - `narrow_tests::miri_construction_keeps_invariant_i`.
  - `miri_eliminate_narrow_matches_the_general_loop`.
  - `miri_eliminate_narrow_refuses_rows_the_lists_lack`.
  - `miri_narrow_sound_refuses_an_arena_outside_i`.
  - `miri_eliminate_plain_takes_the_register_chain_kernel`.
- This resolves #3812's note 1 (Miri did not run the retained test).
- **I could not run Miri here** (no nightly toolchain). CI's Miri job is the evidence.

Covering B instead of Miri:
- Native differential tests against the general loop `eliminate::<false>`, which on AVX2 hosts now run through B1 for every `narrow_tests` case (the `run(.., narrow=true)` helper calls `eliminate_plain`).
- `atlas_elim_bm8_tight_tape_and_widths`: every m,n pair in {1..64} at slack 0..10000 and FLAT_ESC words.
- `retained_generated_orders`: 4096 random R arenas on 4 KiB tapes, so tape failure is hit.
- All end-to-end decodes in the default test suite.

### Results I obtained (this machine has AVX2, so B is selected)
- `cargo test --lib --release -- retained narrow bm8 eliminate invariant`: **11/11 pass**, including `retained_ranks_end_to_end_matches_plain` (Narrow and forced-Wide).
- `cargo test --lib -- open::` in a debug build, where `debug_assert!(narrow_sound())` runs before every B2 call: **79 pass, 5 ignored, 0 fail**.
- `examples/fuzz.rs` (default features, release, mixed mode): 120 s at seed 7351 and 60 s at seed 7352 (7416 cases). **0 failures**: no panic, no byte mismatch, no error disagreement with libbzip2. I did not measure how often the fuzz reaches Open with retained.

### Mutation testing
I applied 9 mutants to a scratch copy and ran `-- narrow bm8 retained open::`:

| mutant | result |
|---|---|
| M1 inline width 32→33 | KILLED |
| M2 inline `end<=limit`→`limit+32` (unsafe) | KILLED (test binary failed) |
| M3 drop `pa+m<=p` guard in `put_cold_bm8` | survived: the guard is defensive and unreachable under I |
| M4 cold `end>limit`→`limit+32` (unsafe) | KILLED |
| M5 tail copy `len-32`→`len-31` | survived: equivalent on reachable inputs (1-byte spill inside slack, overwritten or past `stop`) |
| M6 drop final sentinel `prev` (B2) | KILLED |
| M7 drop retained head-prev clear | KILLED |
| M8 weaken retained image-id guard to `<= last+1` | survived (N2) |
| M9 `most<=65536`→`65540` | survived: `wide()` refuses first |

The safety guards that real data can reach are all killed. The survivors are guards for states that construction makes unreachable.

## 4. Verdicts

| item | file:line | prior B5 | verdict |
|---|---|---|---|
| R1 `rank_nodes_from_edges` (safe; establishes I) | `retained.rs:24-119` | #3812 6431126795 / 6431254489, unchanged | **PASS**. Scope: invariant I on every return, any `edges`/arena prior contents, blocks with `ns <= 21844`. |
| R2/R3 retained routing, sizing, fallback | `out_scratch_flat.rs:455-575`; `open.rs:301,372,931-1066,1192-1230` | #3812, logic unchanged with F off | **PASS** (safe code; fallback leaves `strips_raw` untouched) |
| B1 runtime dispatch | `out_scratch_flat.rs:1756-1759` | #3814 6431989793, unchanged | **PASS-WITH-NOTE** (N1) |
| B2 `eliminate_narrow_bm8_avx2` | `out_scratch_flat.rs:2033-2160` | #3814 6431989793, unchanged | **PASS**. Scope: any arena satisfying I, any list shape, x86_64 with AVX2 detected at runtime. |
| B3 `copy_avx2_no_memmove` | `out_scratch_flat.rs:2627-2648` | #3814 6431989793 (note 3: doc wording), unchanged | **PASS-WITH-NOTE**: the doc comment says the source and destination windows are "disjoint". For `len <= 32` the 32-byte windows may overlap, which is sound because the load precedes the store. Wording only. |
| B4 `put_cold_bm8` | `out_scratch_flat.rs:2652-2710` | #3814 6431989793, unchanged | **PASS**. Scope: any `wx`, `wy` and tape bytes, given `limit+32<=len` and `stop<=limit`. |
| Composition R→B2 (and R→scalar `eliminate_narrow` off AVX2) | — | covered by #3812 (R→`eliminate_narrow`) and #3814 (bm8 with retained) | **PASS** |

## 5. Notes (none blocking, no objections)

- **N1.** B1 dispatches on `Kernels::detect()`, not on the `Kernels` the caller chose. With `Kernels::scalar()` or `restrict(false, ..)`, AVX2 elimination still runs on AVX2 CPUs. This is not UB, and the documented `Kernels` contract lists only MTF, RLE1 and run records. Two consequences:
  - On AVX2 CI hosts, the default build never exercises scalar `eliminate_narrow` natively. It is covered by Miri, by `--no-default-features` and by aarch64/qemu runs. Keep those jobs.
  - A user cannot opt out of B at runtime. Either document this or thread the caller's `Kernels` through.
- **N2.** No test exercises the stale-header guard `pair[1] > 0 && pair[1] <= domain_end` (`retained.rs:99`), and mutant M8 survives. The guard is load-bearing for I if the `thick`/strip lockstep ever broke. Smallest fix: add a unit test that calls `rank_nodes_from_edges` with an image region pre-filled with `u32::MAX` and a `thick` table one short, and expects a panic. This is #3812 note 2, still open.
- **N3.** `.github/workflows/miri.yml`'s "selected" step does not grep for `open::endpoint::out_scratch_flat::retained::tests::miri_retained_link_and_tape_bounds:`, so a rename could silently drop it. Add one line.
- **N4.** The new `Cargo.toml` comment labels B as "`atlas-elim-bm8` (B, D1+D9)". D9 is `atlas-elim-v6c`. That feature is **not** in default, and it should stay out: it downgrades the `node`/`append_to`/`close` I-asserts to `debug_assert!` (#3814 note 4). The factorial's B is `atlas-elim-bm8` alone (`v5/child.sh:62`). Reword to "B, D1", so that nobody enables v6c to match the comment.
- **N5.** Release builds have no sanitizer run (no nightly here). B's memory safety rests on the argument above, on Miri for the R construction and scalar eliminator, and on native differential and fuzz testing.
