# Native body: class-split page spelling (CSP), tier L

Implementer record for the native lane of `explore--paid-inversion-climb` (INV = this
investigation's directory, `research/explorations/paid-inversion-climb`). Specification:
`synth/INV1/spelling.md` section 2, S1, with the executable byte-level replay
`synth/C/scripts/spell_csp_replay.py`; the independent climb check `synth/INV1/spelling--1--check.md`
(and its replay `spell_csp_check_replay.py`) was read after it appeared and its four implementation
obligations are met (section "Deviations", item 11). Harness: `map/harness.md` sections 4.1-4.5
(`hole_replay`, pin `10ffe9de12b672823eb9a4553def8b89d1656371`, `map/harness-kit/kernel_patch.py`).

**Status (2026-12-24 19:58 UTC): built and exact.** Both layouts, x1 tier L (also `--depth 1`), held-out
`--every 4` and the whole held-out corpus: bad 0, one output hash a run, equal to the ref binary's hash.
Every fallback path ran on real blocks with output exact. No timing evidence exists for this body: the
timings in the logs are a one-round smoke that it runs, not a measurement (A/A swings up to 26% there).

## What is built

`Candidate` (with slot type `CSlot`) in `src/open/hole_replay/candidate.rs`, a type implementing
`super::Hole`, tier L:

- **construct** = `Shipped::construct` (delegated), after the slot reset that `Shipped::construct`'s
  `prog.reset()` performs (a refused block leaves no program).
- **chase** = `Program::capture` line for line (entry checks, RLE1 `interval_rle::edited_length`,
  `record`, the dictionary swap), plus the capture-time class tables and the chase's table load, both
  inside `chase` (timed in tier L):
  - `classify`: ClassDict from the edited dictionary, after RLE1, before `record`. Inline codes get
    class index `i = 1, 2, ...` in code order, LONG codes `i = -1, -2, ...`; entry 0 is a zero-length
    dummy (slot of zeros, advance 0). Tables `cslot` (16 B: inline word, or a LONG word's first 16 B),
    `adv` (u16 true length) and `src` (u32 LONG start in `long`), each contiguous with its base at index
    0 (`nl` entries below it). Every LONG word is validated once (`spelling.get(start..end)`,
    `16 < len <= 65,535`). `pi[c] = 2i` as a u16 (i16 bit pattern); the segment stop maps to
    `PI_STOP = 1` (odd).
  - the chase is the shipped `Arena::chase_pages` with its two kernels (`run_out_u16_const_bits::<17|18, 12>`,
    `run_out_u16_v2_fast`) copied, the only changes being the batch store
    `batch[lane][step] = pi[x >> BITS]` (generic kernel: `pi[(x >> bits) & 0xFFFF]`, the same index the
    shipped `as u16` truncation gives), the stop's position found by comparing with `pi[stop]`, and
    `next_page` passed in (the copies are private items of `out_tail_tour`).
  - a dictionary the class tables cannot hold takes the shipped path for the whole block: `pi` the
    identity, the shipped tape, `Program::emit` line for line with the shipped `spell_program_page`.
- **finish** = CSP's `Program::emit`, with the shipped tile CRC (`crc::update_with` whenever
  `d - at >= 32 KiB`, then the tail) and the shipped first touch (the harness's fresh `mmap`ped output,
  written only by `finish`):
  - pass 1 (`pass1_avx2` / `pass1_portable`, outlined so the loop keeps its operands in registers): eight
    codes an iteration, each a sign-extended tape load, a u16 `adv` load at `adv0 + v`, a 16 B slot copy
    from `slot0 + 8v` stored at the true offset, `p += adv`; per group of four codes the group end `p4` is
    computed first and the group is placed only if `p4 <= limit - 16` (the replay's guard), then one
    checkpoint store `cp[g] = p`. The page's partial last group reads absent codes as the dummy. Returns
    the codes placed.
  - per-page sign mask: 16 YMM loads, `vpacksswb`, `vpermq 0xD8`, `vpmovmskb` (portable: a scalar sign
    loop), four u64 words, each ANDed with the page's placed prefix (`keep`).
  - pass 2 (`pass2_avx2` / `pass2_portable`) at every 4-page batch end, before every 32 KiB CRC fold and
    at a failed guard: non-zero mask words compacted without a branch, one `tzcnt`/`blsr` loop with
    branch-free word transitions; each LONG's start is `cp[j >> 2]` plus the advances of its group's
    earlier codes (one u64 group load masked to those codes, three `adv` loads); then `adv` and `src`,
    and the hole `[p + 16, p + L)` is filled: 17..64 B as three 16 B pieces at `min(16, L - 16)`,
    `min(32, L - 16)`, `L - 16`; above 64 B the shipped `copy_long_avx2_bl64` shape (64 B steps from 0,
    then `[L - 64, L)`).
  - a failed guard: pass 2 of the batch, then the rest of the block on the shipped exact path
    (`exact_codes`: each code's word bytes only, bounds-checked, on the class tape).
  - AVX2 bodies are selected on `Kernels::avx2` as the shipped kernels are; the portable body is kept for
    other CPUs and for the test hook.
- **Shipped modules: no edit.** No accessor was needed: everything the body reads is visible to
  `open::hole_replay::candidate` (descendants of `open` see `Kernel`'s and `Shipped`'s private fields and
  `Shipped::kernels`; `out_tail_tour::spell_program_page` and `interval_rle::edited_length` are
  `pub(super)`; `Kernels::avx2` is crate-visible). `Program`'s private fields are not used: the slot holds
  its own copy of the program state (segments, `next_page`, the swapped dictionary, the tape).
- **Test hooks**, read once in `Candidate::default` (environment, unset in any timing run):
  `CSP_FORCE_GUARD=SEED` lowers each block's guard limit to a varied position (a splitmix64 choice per
  finish among: 0, the exact path from the start, near a 32 KiB fold, below 4,096 B, no forced failure,
  uniform), `CSP_FORCE_SHIPPED=K` sends every K-th block to the shipped path after building its class
  tables (so the identity `pi` must overwrite them), `CSP_FORCE_PORTABLE=1` runs the portable body,
  `CSP_FORCE_GENERIC=1` takes the generic chase kernel for every `bits`, `CSP_STATS=1` prints per-block
  path counts to stderr when the body is dropped (`# csp-stats ...`). The counters are updated always
  (about ten integer updates a block, never per code).

## PATCH.py

`research/explorations/paid-inversion-climb/native/csp/cand_kernel.py`,
sha256 **`e8fa2dbdf5749baf37deff26fc7a9723097d65e3f9662835ece06277168ec9d0`**.

In the style of `map/harness-kit/kernel_patch.py`, applied after it: one exact single-match edit, the
harness template `src/open/hole_replay/candidate.rs` replaced whole by `SOURCE` (embedded; its sha256
`7e9dd3d7903e5fcc66e0f9d69651a5908ebb5f2672262dd76c36a3da33b98ff6` is checked by the script, so
STAGE.json's hash of the PATCH pins the whole body). It refuses a file that is not the template. No other
file is touched.

## Trees and binaries

| tree | what | STAGE.json |
|---|---|---|
| `/home/user/scratch/pic/kernel/ref` | pinned harness tree (kernel_patch.py only) | pin 10ffe9de12b6, kernel_patch.py d08f02b2... |
| `/home/user/scratch/pic/kernel/cand-csp` | iteration tree (staged once with kernel_patch.py; candidate.rs edited in place) | as ref |
| `/home/user/scratch/pic/kernel/cand-csp-final` | **clean tree re-staged once from the PATCH** | pin 10ffe9de12b6, kernel_patch.py d08f02b2..., cand_kernel.py e8fa2dbd... |

The clean tree's `candidate.rs` is byte-identical to the iteration tree's; its `src/` differs from ref's
only in `src/open/hole_replay/candidate.rs` (`diff -r -q`).

| binary | sha256 |
|---|---|
| ref/hole_replay-default | `3decb6775d02d8fe7cd669a44f741833353196a9a2833555e194f4df51ce9a4e` |
| ref/hole_replay-jcc32 | `4b2c1cc52af7c01910b883068d6a86472d1ac07445981d31c522cb63d134a4f4` |
| cand-csp-final/hole_replay-default | `98bdbd3f57123691d5dce2842f91abb05f2c611e43f722177920831e84996210` |
| cand-csp-final/hole_replay-jcc32 | `803f37bc167408464773c5dcf2659796c04687a2feab23b7bcdcc1ed1a186f07` |

Built incrementally in the shared per-layout target directories under their locks, exactly as
`map/harness.md` 4.3 (release, the hole_replay example only; about 24 s each):

```
K=/home/user/scratch/pic/kernel; C=cand-csp-final
L=default; F=""
L=jcc32;   F="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
(cd $K/$C && RUSTFLAGS="$F" CARGO_TARGET_DIR=/home/user/scratch/pic/target-$L \
  flock /home/user/scratch/pic/target-$L.lock sh -c "cargo build -q --release --example hole_replay && \
  cp /home/user/scratch/pic/target-$L/release/examples/hole_replay $K/$C/hole_replay-$L")
```

No compiler warnings. No check, clippy, fmt, test, Miri or CI run (lane rule).

## Exactness

All from `/home/user/mibz2`, one round (`L 1`), every arm (shipped, aa, cand; warm-up and timed pass)
listed in the log; the harness asserts each block's CRC and length (`bad`) and hashes the whole output.
Logs: `native/csp/logs/<name>.out` (each starts with the command and the binary's sha256).

| # | name | command (`$F` = cand-csp-final, `$R` = ref) | result |
|---|---|---|---|
| 1 | ref-x1-L-default | `$R/hole_replay-default corpora/wikidata.bz2 L 1` | bad 0, hash `7f50c5945f078952` |
| 2 | ref-x1-L-jcc32 | `$R/hole_replay-jcc32 corpora/wikidata.bz2 L 1` | bad 0, `7f50c5945f078952` |
| 3 | ref-x1-L-jcc32-depth1 | `$R/hole_replay-jcc32 corpora/wikidata.bz2 L 1 --depth 1` | bad 0, `7f50c5945f078952` |
| 4 | **x1-L-default** | `$F/hole_replay-default corpora/wikidata.bz2 L 1` | **bad 0, one hash `7f50c5945f078952` = ref** |
| 5 | **x1-L-jcc32** | `$F/hole_replay-jcc32 corpora/wikidata.bz2 L 1` | **bad 0, `7f50c5945f078952` = ref** |
| 6 | **x1-L-jcc32-depth1** | `$F/hole_replay-jcc32 corpora/wikidata.bz2 L 1 --depth 1` | **bad 0, `7f50c5945f078952` = ref** |
| 7 | x1-L-default-depth1 | `$F/hole_replay-default corpora/wikidata.bz2 L 1 --depth 1` | bad 0, `7f50c5945f078952` = ref |
| 8 | ref-ho4-L-default | `$R/hole_replay-default corpora/pic-distinct-heldout.bz2 L 1 --every 4` | bad 0, `8c303b0732373310` (251 blocks) |
| 9 | **ho4-L-default** | `$F/hole_replay-default corpora/pic-distinct-heldout.bz2 L 1 --every 4` | **bad 0, `8c303b0732373310` = ref** |
| 10 | **ho4-L-jcc32** | `$F/hole_replay-jcc32 corpora/pic-distinct-heldout.bz2 L 1 --every 4` | **bad 0, `8c303b0732373310` = ref** |
| 11 | ref-ho-L-default | `$R/hole_replay-default corpora/pic-distinct-heldout.bz2 L 1` | bad 0, `eb6d9a315322e51c` (1,001 blocks, 900,896,925 B) |
| 12 | **ho-L-default** | `$F/hole_replay-default corpora/pic-distinct-heldout.bz2 L 1` | **bad 0, `eb6d9a315322e51c` = ref** |
| 13 | **ho-L-jcc32** | `$F/hole_replay-jcc32 corpora/pic-distinct-heldout.bz2 L 1` | **bad 0, `eb6d9a315322e51c` = ref** |

x1: 233 programs, 233 blocks, 209,691,304 B. The same suite ran on the iteration tree's binaries during
development, with the same hashes. Natural paths (`CSP_STATS=1`, logs `t-x1-L-default-stats`,
`t-ho-L-default-stats`): every block took CSP (no class fallback: largest classes 535 LONG / 3,089 inline
codes on x1, 716 / 3,965 held-out); `bits` 17 or 18 for all held-out blocks, and one x1 block took the
generic chase (`bits` < 17); every block's guard fails once, in its last pages, as expected, and the
exact tail averages 7.0 codes a block on x1 (3,270 over 466 finishes), 8.2 held-out.

Smoke (not evidence), cand vs shipped one-round `timed` ratio from the same logs: x1 0.976 / 0.955
(default / jcc32), held-out every 4 0.992 / 0.908, held-out 0.987 / 0.861; the aa arm read 1.018 / 0.981,
0.985 / 0.975, 1.265 / 0.955 in the same runs, so these single rounds say only that the body runs. Its
`plan` share (the chase with the `pi` load and the tables) reads 0.97-1.14x shipped, `finish` 0.82-0.96x.

## Fallback paths exercised

All exact (bad 0, one hash = ref) with `CSP_STATS=1`; logs `native/csp/logs/t-*.out`, each with its
`# csp-stats` line (chases and finishes count both passes of the cand arm).

| log | hooks | path counts |
|---|---|---|
| t-x1-L-default-guard1..8 | `CSP_FORCE_GUARD=1..8` | per seed 42-71 finishes exact from the start, 395-424 guard failures in every batch slot (e.g. seed 1: [167, 73, 85, 77]), at the page's first group (57-85), middle (296-334) and last group (17-26), in every tenth of the block; 31.8-34.4 M codes on the exact path |
| t-x1-L-jcc32-guard1, 2 | `CSP_FORCE_GUARD=1, 2`, jcc32 | same counts as default |
| t-x1-L-default-shipped1 | `CSP_FORCE_SHIPPED=1` | all 466 chases on the shipped path (tables built, then replaced by the identity) |
| t-x1-L-default-shipped3 | `CSP_FORCE_SHIPPED=3` | 155 shipped, 311 CSP, interleaved (stale-entry clearing of `pi` both ways) |
| t-x1-L-default-portable | `CSP_FORCE_PORTABLE=1` | 466 finishes on the portable pass 1, mask and copies |
| t-x1-L-default-portable-guard7 | portable + `CSP_FORCE_GUARD=7` | 42 exact-start, 424 guard failures |
| t-x1-L-default-generic | `CSP_FORCE_GENERIC=1` | every block through the generic chase kernel |
| t-x1-L-default-generic-shipped2-guard21 | generic + `CSP_FORCE_SHIPPED=2` + `CSP_FORCE_GUARD=21` | 233 shipped, 233 CSP, 25 exact-start, 208 guard failures |
| t-x1-L-jcc32-depth1-portable-guard9 | jcc32, `--depth 1`, portable + `CSP_FORCE_GUARD=9` | 52 exact-start, 414 guard failures |
| t-ho4-L-default-guard3 | held-out every 4, `CSP_FORCE_GUARD=3` | 67 exact-start, 435 guard failures, 64.8 M exact-path codes |
| t-ho4-L-jcc32-guard4-shipped5 | jcc32, `CSP_FORCE_GUARD=4` + `CSP_FORCE_SHIPPED=5` | 100 shipped, 52 exact-start, 350 guard failures |
| t-ho4-L-default-generic-portable-guard6 | generic + portable + `CSP_FORCE_GUARD=6` | 64 exact-start, 438 guard failures |
| t-ho-L-default-guard5 | whole held-out, `CSP_FORCE_GUARD=5` | 261 exact-start, 1,741 guard failures in all slots, places and tenths |

Paths covered: CSP pass 1 (both bodies), the partial last group, the mask cut at a page's placed prefix
(partial pages and failed pages), pass 2 at batch ends, at folds and at failures (both bodies, both copy
classes), the exact path after a failure and from the start (the path of a block under 16 B), the
whole-block shipped path (identity `pi`, shipped speller) after tables were built, both chase kernels,
both layouts, depth 1 and 4. The class-overflow and invariant refusals in `classify` return to the same
whole-block shipped path that `CSP_FORCE_SHIPPED` exercises; no real block reaches them.

## Deviations from the specification

1. **Dummy class entry.** Inline class indices start at 1; index 0 is a zero-length dummy (advance 0,
   slot of zeros) that no code maps to. The specification numbers inline codes from `i = 0`. The dummy
   lets the LONG recovery mask the group's u64 to the earlier codes (masked codes read advance 0) instead
   of a `cmov` select, and lets the page's partial last group run branch-free (absent codes read as the
   dummy). Class bound as specified: at most 16,383 codes a class (inline 1..16,383, LONG -1..-16,383).
2. **Guard.** The replay's exact group-end test (`p4 + 16 <= limit`, from the group's four true advances,
   before its stores), not the text's conservative `p <= limit - 16 - 4 * max_adv`, so no `max_adv` is
   kept. Same safety bound (every store of a placed group ends at or before `limit`); the exact tail is
   7-8 codes a block here, where the text's guard would leave about 2.3 KB (spelling.md) to 2.7 KB (the
   check) a block.
3. **After a failed guard the rest of the block** takes the exact path (the text). The replay sends the
   rest of the page and retries pass 1 on the next page; at `limit = n` that retry always fails again
   (`p` never decreases), so both rules write the same bytes. Only the forced test limits tell them apart.
4. **Exact path on the class tape**: `exact_codes` is the shipped `spell_program_page` tail loop's logic
   over ClassDict (word bytes only, bounds-checked), not a call into the shipped speller, which reads
   shipped codes. Same bytes.
5. **Order at a failure:** pass 2 of the batch runs before the exact tail (the replay runs the page's
   exact tail, then pass 2 at the batch end). The byte ranges are disjoint; same bytes.
6. **`pi` table.** A 65,536-entry u16 table owned by the body, written for the block's codes and its stop
   at chase time (entries above the dictionary size are the dummy; only the previous block's range and
   stop are cleared). Both chase kernels read it unchecked: `x >> 17` and `x >> 18` are below 2^15, and
   the generic kernel reads `(x >> bits) & 0xFFFF`, the index the shipped `as u16` store keeps. The links
   keep the shipped stop code; `pi[stop] = PI_STOP` (odd) and the batch's stop position is found by
   comparing with it (the check's obligation 3, first option; the alternative of remapping the anchor
   sentinel to code `ncodes` for a 4 KB table was not taken, to keep the chase line for line). The table
   touched a block is the codes' entries plus one stop line.
7. **More whole-block fallbacks** than the specification's (a class above 16,383 codes, a word above
   65,535 B): a non-LONG width above 16, a LONG word outside `spelling` or of 16 B or less, or no inline
   code (needed for the `PI_STOP` reads). These are invariants of the shipped dictionary (the shipped
   speller relies on them unchecked); none occurs on these corpora.
8. **Out-of-range codes.** A code at or above the dictionary size cannot occur (the shipped speller's
   SAFETY relies on `Program::capture` having that invariant); here it would read as the dummy and fail
   the block's CRC instead of indexing out of bounds.
9. **Portable body** (scalar mask, 16/64 B copies) besides the AVX2 one, selected as the shipped kernels
   are. Not in the specification; exercised by the test hook.
10. **Test hooks and counters** are in the timed code paths (an environment read at body creation, about
    ten integer updates a block). Unset hooks change no path.
11. **The climb check's obligations** (`spelling--1--check.md`, section 2): (1) the mask is ANDed with each
    page's placed prefix (`keep`), on partial pages and at a failed guard; (2) pass 2 finishes before the
    exact path and before every fold; (3) the stop has an odd `pi` entry and the stop position compares
    against it (item 6); (4) classes follow the edited true length (`LONG` widths), with words of 16 B or
    less refused for LONG (item 7). Its pricing verdict (marginal, composition) is outside this build.

## Unsafe inventory

Line numbers in `cand-csp-final/src/open/hole_replay/candidate.rs`. Every block has a SAFETY comment
stating the bound. New code: 1-24; copied from the shipped chase with the `pi` read added: 25-31.
Soundness of the finish rests on `CSlot`'s documented invariant (fields private to the module, `csp` set
only by `chase`, which writes the tape and the tables together) plus the checks at entry of `emit_csp`.

| # | line | where | bound |
|---|---|---|---|
| 1 | 480 | `finish`: `emit_csp_avx2` | `k.avx2` is set only by `Kernels::detect` on an AVX2 CPU |
| 2 | 568 | `emit_csp_avx2`: `emit_csp::<true>` | the caller's AVX2 |
| 3 | 581 | `emit_csp_portable`: `emit_csp::<false>` | no CPU requirement; the rest is checked inside |
| 4 | 617 | `emit_csp`: table base pointers `as_ptr().add(nl)` | `nl + 2 <= cslot.len() == adv.len()`, `src.len() == nl` (checked): in the table or one past |
| 5 | 654 | `emit_csp`: pass 1 call | page = 512 readable bytes (`get`); its first `words <= 256` values are `pi` values of these tables (invariant); `d <= glim` and `glim + 16 <= limit` (checked, else exact from the start); `cp` has 64 entries |
| 6 | 671 | `emit_csp`: `pe.offset_from(base)` | `pe` is `base + d` or a group end `<= base + glim`: same allocation |
| 7 | 675, 685, 708 | `emit_csp`: `fill_batch` | every batch page was placed by pass 1 with these tables into `dst`; AVX2 the caller's |
| 8 | 681, 691 | `emit_csp`: `from_raw_parts_mut(base, limit)` | `dst`'s own bytes; no other access to them live |
| 9 | 696, 711 | `emit_csp`: `from_raw_parts(base + at, d - at)` | `at <= d <= limit`, initialized, no write live |
| 10 | 742 | `code` | `t + 2j .. + 2` readable (callers: `j < 256` in a 512 B page) |
| 11 | 753 | `adv` | `adv0 + v .. + 2` in `adv`: `v = 2i`, `i` in `-nl..ni`, 0, or `PI_STOP = 1` (entries 0 and 1, `ni >= 2`) |
| 12 | 763 | `put` | `slot0 + 8v .. + 16` in `cslot` (as 11, `PI_STOP` spans entries 0-1); `p .. p + 16` writable, disjoint |
| 13 | 782, 799 | `pass1_avx2` / `pass1_portable` | the caller's (`pass1`'s contract; AVX2 for the first) |
| 14 | 832 | `pass1` group: code loads | `j + 4 <= cnt <= 256` |
| 15 | 835 | `pass1` group: advances | values of the tables' `pi` (adv reads in table); addresses only compared until `p4 <= gend` |
| 16 | 847 | `pass1` group: checkpoint and four slot stores | `p <= p1 <= p2 <= p3 <= p4 <= gend`, each store ends `<= gend + 16 <= base + limit`; `j >> 2 < 64` |
| 17 | 872, 877, 886 | `pass1` partial group | `j` a multiple of 4 below `cnt`, so `j + 2 < 256`; absent values replaced by the dummy; stores as 16 with `p3 <= gend` |
| 18 | 919 | `long_mask` | `64q + b < 256` |
| 19 | 938 | `long_mask_avx2` | four 32 B loads in `t[128q .. 128q + 128)` inside the 512 B page; AVX2 |
| 20 | 962, 970, 982, 990 | `fill_batch`, `pass2_avx2`, `pass2_portable` | the caller's (AVX2 only for the AVX2 body) |
| 21 | 1011, 1013, 1016 | `pass2`: page masks | `t` is a 512 B page; AVX2 the caller's |
| 22 | 1023, 1024 | `pass2`: chunk and checkpoint pointers | `128q < 512`, `16q < 64` |
| 23 | 1038 | `pass2`: `fill` | the bit is a LONG code below the page's placed count (mask cut by `keep`) |
| 24 | 1065, 1089 | `fill`, `copy_hole` | group u64 inside the 128 B chunk; masked codes placed or dummy; LONG `v = 2i`, `-nl <= i < 0`, so `adv`/`src` entries exist; `[p, p + L)` inside the placed group (`<= gend`), `[from, from + L)` inside `long` (`classify`), `L > 16`; every piece inside `[0, L)` of both |
| 25 | 1152 | `write_u16_quantum32_fast` (shipped copy) | 32 initialized u16 to a 64 B array, disjoint |
| 26 | 1214 | `chase_pages`: kernels | shipped argument (link targets `< m`), plus `pi.len() == 1 << 16` (checked just above) |
| 27 | 1339 | `run_out_u16_v2_fast`: `pi` read | `(x >> bits) & 0xFFFF < 1 << 16 == pi.len()` |
| 28 | 1343 | `run_out_u16_v2_fast`: link read | shipped precondition `idx < m` |
| 29 | 1463 | `run_out_u16_const_bits`: `.p2align 6` | assembler directive, no effect (shipped) |
| 30 | 1472 | `run_out_u16_const_bits`: `pi` read | `x >> BITS < 1 << (32 - BITS) <= 1 << 16`, `BITS >= 16` const-asserted |
| 31 | 1476 | `run_out_u16_const_bits`: link read | shipped precondition `idx < m` |

This is research staging code under the harness: a production port would need the repository's B5
review of items 1-24, 26-27 and 30.

## Replay commands

From `/home/user/mibz2` (another session):

```
P=research/explorations/paid-inversion-climb
K=/home/user/scratch/pic/kernel; C=cand-csp-final   # any new directory name
python3 $P/harness/stage.py 10ffe9de12b672823eb9a4553def8b89d1656371 $K/$C \
  $P/map/harness-kit/kernel_patch.py $P/native/csp/cand_kernel.py
# STAGE.json: kernel_patch.py d08f02b2fcd8f88293f1cd04a9ee0edbe9c99e3ed10ec5aaeabf1b0470c95ea5,
#             cand_kernel.py  e8fa2dbdf5749baf37deff26fc7a9723097d65e3f9662835ece06277168ec9d0
# build both layouts as in "Trees and binaries" above, then:
for L in default jcc32; do
  $K/$C/hole_replay-$L corpora/wikidata.bz2 L 1                            # 7f50c5945f078952
  $K/$C/hole_replay-$L corpora/pic-distinct-heldout.bz2 L 1 --every 4      # 8c303b0732373310
  $K/$C/hole_replay-$L corpora/pic-distinct-heldout.bz2 L 1                # eb6d9a315322e51c
done
$K/$C/hole_replay-jcc32 corpora/wikidata.bz2 L 1 --depth 1                 # 7f50c5945f078952
# fallback paths (any seed): CSP_STATS=1 CSP_FORCE_GUARD=3 $K/$C/hole_replay-default corpora/wikidata.bz2 L 1
#   also CSP_FORCE_SHIPPED=K, CSP_FORCE_PORTABLE=1, CSP_FORCE_GENERIC=1 (combinable)
```

A timing session uses the binaries with no `CSP_*` variable set, per `map/harness.md` 4.4-4.5 (paired
rounds, both layouts); the decision bar for this lane is i9 tier ratio <= 0.938 (VM <= 0.916 at transfer
0.74, <= 0.845 at 0.40).
