# B5 review: worker-kernel-stack members (spell-inline-long, wire-branchless, chase-wide-const-bits) on the 0.5.35 default path

Reviewer: independent B5 reviewer subagent (not the implementer of #3772 / #3814; no prior hold on these claims).
Tree reviewed: working tree at `55a0ea1ec1` + uncommitted Cargo.toml default promotion; re-checked against `043a1829fb`
(branch `claude/festive-hypatia-hv1odn`). In-scope code is identical between the two apart from no-op `kernel_hit!` lines (`kernel-hits` feature only).
Scope: only the code that the default build compiles **because of** `spell-inline-long`, `wire-branchless`,
`chase-wide-const-bits` (`elim-v6b` is a no-op alias; R/B/S/M and P/X/F are other reviewers').

## 1. Inventory (default build, x86_64 unless stated)

| # | Item | Location (HEAD) | Kind | Arch / CPU-feature gating |
|---|---|---|---|---|
| S1 | `copy_long_avx2_bl64` | src/open/out_tail_tour.rs:377-416 | `unsafe fn`, `#[target_feature(enable="avx2")]`, `_mm_loadu/_mm_storeu`, `_mm256_loadu/_mm256_storeu` raw-pointer copies | `cfg(target_arch="x86_64")`; reached only via S4 `AVX2=true` |
| S2 | `copy_long_small_cold` | out_tail_tour.rs:420-425 | `unsafe fn`, `ptr::copy_nonoverlapping` | x86_64 |
| S3 | `copy_long_portable` | out_tail_tour.rs:431-447 | `unsafe fn`, `copy_nonoverlapping` (32/16 B steps + overlapping tail) | all arches |
| S4 | `spell_inline_long_body::<AVX2>` | out_tail_tour.rs:462-517 | `unsafe fn`: `read_unaligned` u16 codes, `*w_ptr.add(w)`, 16 B `copy_nonoverlapping` from `slots`, `offset_from`, inline `asm!(".p2align 6")` | asm `cfg(all(x86_64, not(miri)))`; `AVX2` const generic |
| S5 | `spell_inline_long_avx2` | out_tail_tour.rs:520-541 | `unsafe fn`, `#[target_feature(enable="avx2")]`, `#[inline(never)]` | x86_64; called only from S7 under `if avx2` |
| S6 | `spell_inline_long_portable` | out_tail_tour.rs:544-564 | `unsafe fn` leaf | all arches |
| S7 | `spell_codes_fast` | out_tail_tour.rs:770-808 | `unsafe fn` dispatcher (xmm8/literal-prefix arms compiled out in S*) | `avx2: bool` from callers, see §2 |
| S8 | `spell_program_page` | out_tail_tour.rs:816-878 | **safe** `pub(super) fn` containing an `unsafe { spell_codes_fast(..) }` block | `avx2` parameter from `Program::emit` (`k.avx2`, a `Kernels`) |
| S9 | 4 call sites of `spell_codes_fast` in the tour (unsafe blocks) | out_tail_tour.rs:~1244 (`spell_direct`), ~1382 (`spell_direct_settle`), ~1745 (`spell_evac_u16_no_settle`), ~1863 (`spell_evac_u16_settle`) | `unsafe` blocks (replace 0.5.34's `spell_codes_until_long`) | `avx2` = `Kernels::detect().avx2` (two sites) or `st.k.avx2` (two sites) |
| S10 | `Program::emit` → `spell_program_page` | out_tail_tour/program.rs:146-156 | safe code in a `#![forbid(unsafe_code)]` module that now reaches S8's unsafe block (0.5.34 used fully bounds-checked `Program::spell`) | `k.avx2` |
| W1 | `wire_fwd_edges` AVX2 dispatch | src/open.rs:1855-1875 | `unsafe { wire_fwd_edges_plain_avx2 }` | `cfg(all(x86_64, not(miri)))`, runtime `crate::Kernels::detect().avx2` |
| W2 | `WireMask8` / `WIRE_MASK8` | open.rs:1922-1947 | `#[repr(align(32))]` static read by aligned `_mm256_load_si256` | x86_64, not(miri) |
| W3 | `wire_band_avx2` | open.rs:1956-2032 | `unsafe fn` (no `#[target_feature]`; `#[inline(always)]` into W4's closure): `_mm_loadu_si128`, `_mm256_cvtepu16_epi32`, `_mm256_maskstore_epi32`, `_mm256_storeu_si256`, raw `add` | x86_64, not(miri) |
| W4 | `wire_fwd_edges_plain_avx2` | open.rs:2041-2074 | `unsafe fn`, `#[target_feature(enable="avx2")]` | x86_64, not(miri) |
| W5 | `ReaderOf::wire_with`, `fill_fwd_overlap_branchless`, `wire_fwd_edges_plain`, `wire_fwd_edges_aa` | outq.rs:710-740, 1133-1160; open.rs:2077-2156 | **safe** (`outq.rs` is `#![forbid(unsafe_code)]`); listed because W3's soundness depends on `wire_with`'s `cur.len() >= 2*span` | all arches |
| C1 | `run_out_u16_const_bits::<17,12>` / `<18,12>` | out_tail_tour.rs:1601-1720 (+ dispatch at 990-1032) | `unsafe fn`: `*links_ptr.add(idx)` gather, `asm!(".p2align 6")` inside the outer loop | asm `cfg(all(x86_64, not(miri)))`; no CPU-feature requirement (scalar) |

No `unsafe impl`, no `get_unchecked`, no `is_x86_feature_detected!` inside scope: every AVX2 gate goes through
`Kernels` (src/lib.rs:179-290), whose `detect()` sets `avx2` only with `is_x86_feature_detected!("avx2") && ("bmi1")`,
whose fields are private, and whose only claiming constructor is `unsafe fn new_unchecked`. The
`compile_fail` doctest (lib.rs:190-192) proves safe code cannot forge one.

### CPU-feature gating proof (generic x86_64 artifact, CPU without AVX2)
- S5 is called only at out_tail_tour.rs:800 inside `if avx2`; S1 only from `spell_inline_long_body::<true>`, which is instantiated only by S5 (and by the excluded P/X arms). `avx2` sources: `Kernels::detect().avx2` (lines 1203, 1735), `st.k.avx2` (1387, 1865; `PageSettlement.k: Kernels`), `Program::emit`'s `k.avx2` (program.rs:155; `k: Kernels` from `contiguous::worker`'s `k`). All are `Kernels` values ⇒ AVX2 verified at run time (or asserted by an `unsafe new_unchecked` caller). **No AVX2 instruction is reachable on a non-AVX2 CPU.**
- W4 is called only at open.rs:1872 inside `if crate::Kernels::detect().avx2`; W3 only from W4's closure (and from F, excluded).
- aarch64 / other targets: S1, S2, S5, W1-W4 are `cfg(target_arch="x86_64")`; only S3/S4/S6/S7/S8 portable and C1 compile. `cargo check --lib --target aarch64-unknown-linux-gnu` and `i686-unknown-linux-gnu` build (see §6 for a warning that fails aarch64 CI).

## 2. Prior review status

| Item(s) | Prior review | Covered same code? | Changed since? |
|---|---|---|---|
| S1-S10 (spell-inline-long) | **None independent.** PR #3772 (merged `a65ee40f25`, 2026-12-20) has zero GitHub reviews (`gh api .../pulls/3772/reviews` = []); its issue comments are a bench bot, a V6b landing note, and a preview bot. The only "B5" text is the implementer's own audit in docs/journal/2026-12-19-worker-kernel-stack.md §4 and frontier/deltas/2026-12-19-worker-kernel-stack.md — not independent. Review 6431989793 on #3814 inspected only out_tail_tour.rs L167-273 (atlas-settle-v6), not S1-S10. | n/a | `git diff a65ee40f25 HEAD`: S1-S10 unchanged except the dispatcher gained the (excluded) `spell-xmm8` arm and docs. |
| W2-W4 (wire-branchless AVX2) | **#3814 review 6431989793** (state COMMENTED, body "B5: PASS / C6: FIT TO QUEUE", independent cold review at head `d0593bd3e77b`, merged as `561bcddf31`): checked `wire_band_avx2` (open.rs:1963 then) and `wire_fwd_edges_plain_avx2` (L2045 then): store-branch checks, `WIRE_MASK8` index clamp. Noted no Miri coverage (`not(miri)`). | Yes: #3814 is the commit that extracted the #3772 closure body into `wire_band_avx2`; the review was of the extracted form, i.e. the current form. | `git diff 561bcddf31 HEAD -- src/open.rs src/open/outq.rs`: no change to W1-W5 (only F/atlas-stack test cfg text). **Valid prior PASS on unchanged code.** |
| W5 (safe) | Covered by the same #3814 review (outq gating) | yes | no |
| C1 (chase-wide-const-bits) | **None independent** (only #3772 self-audit; #3814 review did not look at it). Its body is a token-for-token copy of the 0.5.34 default `run_out_u16_v2_fast` (out_tail_tour.rs:1478) with `bits→BITS`, `LANES(8)→L(12)`, plus the `.p2align` asm. | n/a | unchanged since `a65ee40f25` |

So W2-W4 carry a valid prior B5 PASS; I nonetheless re-verified them (§3.2) because they are newly on the default path. S1-S10 and C1 needed a fresh review.

## 3. Adversarial review

### 3.1 spell-inline-long (S1-S10)

**Safety argument (S4, the core).** Preconditions (doc at out_tail_tour.rs:449-460): (P1) `start_wi <= cnt`, `page_bytes.len() == cnt*2`; (P2) `out_ptr` valid for writes of `limit` bytes, disjoint from `page_bytes`, `slots`, `widths`, `long`; (P3) `d + (cnt-start_wi)*INLINE <= limit`; (P4) `slots.len() == widths.len()`, every code `w < widths.len()`, every non-`LONG` width `<= INLINE` (16); (P5) `AVX2 ⇒ CPU has avx2`.
Loop invariant **I**: `dst_off + (cnt - wi)*16 <= limit` with `wi` = index of `p_cur`.
- Entry: I = P3.
- Non-LONG step: writes `[dst_off, dst_off+16)`; since `cnt-wi >= 1`, `dst_off+16 <= limit` by I. Advances `dst_off` by `len <= 16` (P4) and `wi` by 1 ⇒ I preserved. Reads: `p_cur..p_cur+2 ⊂ page_bytes` (loop guard `p_cur < p_end`, both even offsets), `widths[w]`, `slots[w]` in bounds by P4.
- LONG step: `value = long_word(..)` is a **bounds-checked safe slice** of `long` (open.rs:3011; panics, never UB, on a bad offset). Copy happens only if `end + (cnt-wi-1)*16 <= limit` (checked, not assumed), so `[ld, end) ⊂ [0, limit)` and I holds after `wi+1`. `end_max` is a semantic (RLE1/`n`) bound, not needed for memory safety.
- S1 `len ∈ [16,64]`: `a=min(len-16,16)`, `b=len-16-a`, `c=len-16`; all four 16 B windows lie in `[0,len)`, union covers `[0,len)` (`a+16 >= b` since `2a+32 >= len`). `len>64`: loop `i+64 <= len`, tail windows `[len-64,len)`; all loads precede their stores per block; src/dst disjoint by P2 so ordering is irrelevant for memory safety. `len<16`: `copy_nonoverlapping(len)`. `len==0` ok. S3: same shape with `copy_nonoverlapping`.
- Overflow: `ld + value.len()` and `(cnt-wi-1)*16` bounded by `|long| + 900 000*2` and `256*16`; no wrap on 32/64-bit. `cnt - wi - 1` computed only when `wi < cnt`.
- Pointer provenance: all pointers derive from slices covering the accessed ranges; `offset_from` within one allocation.
- `asm!(".p2align 6", options(nomem, nostack, preserves_flags))`: emits code-section alignment padding (multi-byte NOP fill under LLVM's integrated assembler for text sections); NOPs touch no memory, stack or flags, so the options are truthful. No soundness effect. (Placement/size is what the #3820 asm parity check is for.)

**Who establishes P1-P4 at each caller.**
- `spell_direct` / `spell_direct_settle` (S9): `out.split_at_mut(safe_top)`; `out_ptr = head` (len `safe_top` = `limit`), `page_bytes = tail[base-safe_top .. +cnt*2]` (safe indexing ⇒ P1, disjointness ⇒ P2). P3: checked `d + cnt*16 > safe_top ⇒ evacuate` before the page, and after every `ChunkHit::Long` the caller re-checks `end + (cnt-lwi-1)*16 > safe_top ⇒ evacuate` (out_tail_tour.rs ~1285, ~1420). Identical to 0.5.34's discipline for `spell_codes_until_long`.
- `spell_evac_u16_*` (S9): `chunk` from `edges_as_bytes_mut(links)` (disjoint from `out`); `limit = n`, `out.len() >= n + INLINE` (phase1_setup resizes); checks `d + cnt*16 <= n` before the chunk and re-checks after each LONG, else drops to a fully bounds-checked scalar tail.
- `spell_program_page` (S8): `dst.as_mut_ptr()` with `limit = dst.len()`, entered only if `cnt*16 <= dst_len`; after each Long, `dst.get_mut(ld..ld+len)?` (checked) then `d + (cnt-wi)*16 > dst_len ⇒ break` to a fully safe tail (`widths[w]`, `slots[w]`, `get_mut`). Even page length and `slots.len()==widths.len()` are checked and return `None`.
- **P4 is not checked locally anywhere** (not in 0.5.34 either): codes come from the link words' code half `e >> bits`; `widths`/`slots` are `Kernel.lens`/`inline16`. Established by construction: every wired code is a dictionary code (pushed in lock-step into `lens`/`inline16`), and `interval_rle::edited_length` (interval_rle.rs:683-695) pushes only `elen as u8` for `elen <= INLINE` or `LONG`, with `new_code = lens.len() < stop`. This invariant is **already load-bearing on the 0.5.34 default path** (`spell_codes_until_long` in the same tour, out-scratch-flat default). New in 0.5.35: the **Program path** (S10) now depends on it too; in 0.5.34 `Program::spell` was bounds-checked safe code (a violated invariant would panic, now it would be an OOB read).

**Attempts to break it.**
1. Guard-page differential (scratch harness, not committed): every buffer (`out` of exactly `limit` bytes, `page_bytes`, `slots`, `widths`, `long`) placed flush against a `PROT_NONE` page (and preceded by one), so any 1-byte over/under-read or write faults. Random dictionaries (literals, inline widths 0..=16 incl. 0, LONG lengths 0..300 incl. <16 and exactly 16/64/65), random `start_wi`, `d`, `limit` set to the **exact P3 minimum** in 40% of cases, `end_max` random (incl. < first LONG end). Compared hit + bytes against a safe reference speller. `adv_spell_codes_fast_guarded_random`: 12 000 runs (6 000 AVX2 + 6 000 portable), 5 755 inline LONG copies each path: **0 faults, 0 mismatches**, release and debug (debug_assertions on).
2. `spell_program_page` with `dst` exactly sized, **short by 1..20 bytes**, and generous; page flush against a guard page: 6 000 runs, AVX2 + portable: exact output when large enough, `None` (never a fault) when short.
3. Miri (nightly 2026-12-20, Stacked Borrows): `miri_spell_inline_long_boundaries_and_bailout`, `miri_spell_codes_until_long_*`, and a scratch `adv_miri_spell_exact` (exact-length boxed allocations, 120 random rounds) **both portable and, with `RUSTFLAGS=-C target-feature=+avx2,...`, the AVX2 leaf S5/S1**: all pass. `miri_deferred_tour_on_a_checked_in_stream` (default features: real Program capture → `spell_program_page` portable leaf): **pass** (688 s).
4. Integration reach (instrumented copy, counters): the lib suite makes 620 778 AVX2 and 33 385 portable inline-LONG copies; `deferred_interval_tour_matches_the_bypass_on_damaged_streams` alone 99 260 AVX2 LONG copies and 22 865 `spell_program_page` calls on damaged streams. Fuzz (`examples/fuzz`, mixed 150 s 24 352 cases; classic 60 s 121 352 cases; read-api 60 s 2 185 cases): **0 failures** — but fuzz does not reach the tour's LONG spelling (counters 2-5 stayed 0 in fuzz), so fuzz coverage of S1-S8 is nil; coverage comes from the unit/damaged-stream tests above.
5. Malformed input: cannot inject codes or widths directly (they are produced by the decoder's construction from run records, not read from the stream). The strongest path is damaged streams through the deferred tour (item 4): no failures.

**Notes.**
- N-S1 (encapsulation): `spell_program_page` is a **safe** `pub(super)` fn whose memory safety depends on two unchecked caller facts: every code `< widths.len()` with non-LONG widths `<= 16` (P4), and `avx2 ⇒ CPU has AVX2` (it takes a raw `bool`, not a `Kernels`). Any code in `crate::open` can call it with `avx2 = true` or a bad page and get UB from safe code. It exists to keep `program.rs` under `#![forbid(unsafe_code)]`, but this launders the unsafe precondition: `program.rs`'s forbid no longer implies `Program::emit` is memory-safe by construction. No reachable UB found (every production caller passes `Kernels`-derived `avx2` and capture-built tables), so **not an objection**, but fix before or soon after release: mark it `unsafe fn` (and keep the forbid by moving the call behind a small `unsafe`-allowed shim), or take `k: Kernels` instead of `avx2: bool`, and add `debug_assert!(page codes < widths.len())`.
- N-S2 (semantics, not safety): `spell_direct` and `spell_evac_u16_no_settle` use `Kernels::detect().avx2` rather than the caller's `Kernels`, so `decode_with(.., Kernels::scalar())` still runs AVX2 spelling (same for W1). Sound (detect checks the CPU) but it breaks the public `Kernels::scalar()` contract ("forced to the scalar ones"). As a result, on AVX2 CI hosts the portable *wire* leaf (`wire_fwd_edges_plain`) is never executed outside Miri (counter stayed 0 across lib suite and fuzz). It is safe code; portable coverage comes from Miri and aarch64 CI.

### 3.2 wire-branchless (W1-W5): re-verification of the #3814 PASS

Safety argument for W3 (callers guarantee `cur.len() >= 2*span` via `wire_with`'s `bytes_need <= cur.len()`; `edges_len == edges.len()` passed by W4):
- `span <= 16`, `cur.len() >= 32 && dst+16 <= edges_len`: loads `cur[0..32)`; mask rows `min(span,8)`, `span.saturating_sub(8)` ∈ 0..=8 (table has 9 rows, each 32 B in an `align(32)` struct ⇒ `_mm256_load_si256` aligned); `vpmaskmovd` address range `[dst, dst+16) ⊂ edges`, enabled lanes exactly `[dst, dst+span)`. Masked-off lanes neither fault nor are written (Intel SDM; LLVM lowers to `llvm.masked.store`, which only accesses enabled lanes).
- `8 <= span <= 16` fallback: `&mut edges[dst..dst+span]` checked; loads `cur[0..16)`, `cur[2(span-8)..2span)` ⊂ `cur[0..2span)`; stores `[0,8)`, `[span-8,span)` ⊂ slice.
- `span < 8`, `cur.len() >= 16 && dst+8 <= edges_len`: one masked store, row `span` ≤ 7.
- else: safe `fill_fwd_overlap_branchless` on checked slices.
- `span > 16`: checked slice; loop `i < span-16` loads `[2i, 2i+32) ⊂ [0, 2span)`, tail at `limit = span-16` ends exactly at `2span`/`span`.
- Values written equal stock `fill_fwd_overlap` (`hi | zext(u16)`), and `wire_with` advances `cur` by exactly `2*span` as `wire` does, so the link invariant `(e & mask) < m` that C1 and the 0.5.34 chase rely on is preserved bit-for-bit.
- W3 has no `#[target_feature]`; it is `#[inline(always)]` into W4's closure. Closures inherit W4's `avx2` target feature (Rust ≥1.86), and even un-inlined, calling AVX2 intrinsics from it is sound given the runtime gate (Rust ABI passes vectors indirectly). The release build compiles without warnings on x86_64.

Attack: exhaustive guard-page differential `adv_wire_band_avx2_guarded_exhaustive`: `span` 0..=70 × `cur` slack {0,1,2,7,14,15,16,17,30,31,32,33,64} bytes × `edges_len` ∈ {span, +1, +7, +8, +15, +16, +40} × `dst` ∈ {0, end-flush, middle}, `cur` and `edges` both flush against guard pages; sentinel check that nothing outside `[dst,dst+span)` changes. 19 383 cases hitting all five branches (14 742 / 1 109 / 1 497 / 538 / 1 497): **0 faults, 0 mismatches**. Integration: fuzz classic reaches W3 409 976 times (all branches), mixed 91 195, read-api 16 156: 0 failures.
Miri: W2-W4 are `not(miri)` — **no Miri coverage** of the AVX2 wire (unchanged from #3814's note); Miri runs the safe portable leaf instead.

### 3.3 chase-wide-const-bits (C1)

**Safety argument.** Only unsafe operation: `*links_ptr.add(idx)` with `idx = state & ((1<<BITS)-1)`. Precondition: every `e` in `links` and `initial` has `(e & mask) < links.len()`; dispatch at 990-1032 selects `BITS` equal to the runtime `bits` (17 ⇒ `<17,12>`, 18 ⇒ `<18,12>`, else the 0.5.34 `v2_fast`), so `mask` is identical to the runtime mask. Established by `chase_pages`' callers (`phase1_setup`/`Program::capture`): `1 <= bits <= 20`, `m <= 1<<bits`, anchors `initial[i]` target `at[i] < m`, and `Kernel::finish` wired all `m` links with targets `< m` (W1-W5 preserve this, §3.2); `edited_length` changes only the code half. All other accesses (`batch`, `state`, `owner`, `seg_*`, `out[base..]`, `next_page`) are safe indexing. Retired lanes (`owner == N`) keep chasing valid links (harmless). `const { assert!(L > 0 && L <= N) }`. `taken > m`/`len == 0`/`num_pages >= max_pages`/`id` checks return `None`; `trace_cycle` validates the path. Termination: `complete < N` loop terminates or returns `None` via `taken > m`. The asm is the same NOP padding as above, now executed once per outer iteration (perf only).
This is the same precondition and the same gather as the 0.5.34 default `run_out_u16_v2_fast`, which is already on the shipped path; the precondition's source changes in 0.5.35 only through retained-ranks (R), which rewrites the rank (`to`) fields of construction (`open.rs` ~935-1210): **C1's soundness inherits R's reviewer's conclusion that every wired target is `< m`** (as does v2_fast).

**Coverage finding.** Instrumented counters show **no test in the lib suite reaches C1** (0 hits over all 327 lib tests); fuzz mixed reached it once. In particular `direct_spell_tests::worker_kernel_stack_large_open_block_parity`, whose doc claims to exercise `run_out_u16_const_bits::<17,12>`, the AVX2 wire and spans 1..=40, **reaches none of C1, W3 or S1-S8** (all counters 0; runs in 0.04 s): its parity assertions are real but its stated coverage is false.
Attack: scratch differential `adv_const_bits_matches_v2_fast`, calling `run_out_u16_const_bits::<17|18,12>` and `run_out_u16_v2_fast` on identical links for `m` ∈ {65 537, 70 001, 100 003, 131 072, 131 073, 200 000, 262 144}, shapes: one random cycle, one cycle with embedded `stop`-valued codes, 2 cycles, 7 cycles; comparing `Option<(path, num_pages)>` and the logical per-segment code sequences (raw page layout legitimately differs because 12 lanes allocate pages in a different order than 8): 28 cases, 7 accepted, **all equal**, release + debug. Miri (Stacked Borrows) run of the same at m ∈ {65 537, 131 073}, shapes 0-1: **pass** (992 s, together with the portable `adv_miri_spell_exact`).

## 4. Verdicts

| Item | file:line (HEAD) | Prior review | Verdict |
|---|---|---|---|
| S1 `copy_long_avx2_bl64` | out_tail_tour.rs:377 | none independent (#3772 self-audit only) | **PASS** — scope: callers' P2 (writable `len` dst, readable `len` src, disjoint); AVX2 established by `Kernels`; guard-page + Miri(+avx2) tested |
| S2 `copy_long_small_cold` | out_tail_tour.rs:420 | none | **PASS** (trivial `copy_nonoverlapping`, same scope) |
| S3 `copy_long_portable` | out_tail_tour.rs:431 | none | **PASS** — Miri + guard pages |
| S4 `spell_inline_long_body` (+ `.p2align` asm) | out_tail_tour.rs:462 | none | **PASS** — scope: P1-P5; P4 is a construction invariant already load-bearing in 0.5.34 (not re-proved here beyond `edited_length`) |
| S5 `spell_inline_long_avx2` | out_tail_tour.rs:520 | none | **PASS** — only called under a `Kernels`-derived `avx2` |
| S6 `spell_inline_long_portable` | out_tail_tour.rs:544 | none | **PASS** |
| S7 `spell_codes_fast` | out_tail_tour.rs:770 | none | **PASS** (P/X arms compiled out in S*) |
| S8 `spell_program_page` | out_tail_tour.rs:816 | none | **PASS-WITH-NOTE** N-S1: safe fn with unchecked unsafe preconditions (`avx2: bool`, code/width invariant); make it `unsafe` or take `Kernels` |
| S9 four tour call sites | out_tail_tour.rs ~1244, ~1382, ~1745, ~1863 | none | **PASS** — P3 re-established after every Long exactly as for 0.5.34's `spell_codes_until_long`; N-S2 (ignores caller's `Kernels`) is semantic |
| S10 `Program::emit` → S8 | program.rs:146 | none | **PASS-WITH-NOTE** — new dependence of the Program route on P4 (was bounds-checked in 0.5.34); covered by Miri deferred-tour + damaged-stream tests |
| W1 dispatch | open.rs:1855 | #3814 review 6431989793 (B5 PASS, head d0593bd), unchanged | **PASS** (prior PASS confirmed) |
| W2 `WIRE_MASK8` | open.rs:1922 | same | **PASS** |
| W3 `wire_band_avx2` | open.rs:1956 | same | **PASS** — re-verified, exhaustive guard-page differential; no Miri coverage (not(miri)) |
| W4 `wire_fwd_edges_plain_avx2` | open.rs:2041 | same | **PASS** |
| W5 safe helpers (outq) | outq.rs:710, 1136 | same | **PASS** (safe; `#![forbid(unsafe_code)]`) — but see §6 build blocker |
| C1 `run_out_u16_const_bits` | out_tail_tour.rs:1601 | none independent | **PASS-WITH-NOTE** — scope: link-target invariant `(e & mask) < m` (shared with 0.5.34 `v2_fast`, sourced from construction incl. R); note: zero lib-test coverage, the test claiming it is inert; differential added in scratch only |

**No OBJECTION** on memory safety. No AVX2 instruction is reachable without a runtime check.

## 5. Coverage / gate facts for the release PR
- Miri CI (`.github/workflows/miri.yml`) is path-filtered to `src/**` files and **does not list `Cargo.toml`**: a PR that only changes default features does not trigger Miri. The current release branch also touches src/ (948c4c0e68), so Miri will run on it, but a later commit that changes only Cargo.toml would not re-trigger it: run Miri by `workflow_dispatch` on the final release head.
- Under default features Miri now covers: S3/S4/S6/S7/S8 portable (`miri_spell_inline_long_boundaries_and_bailout`, `miri_deferred_tour_on_a_checked_in_stream`), W5 portable; **not** S1/S5 (the existing test forces `avx2_modes = [false]` under Miri even in the `+avx2` Miri step), **not** W2-W4 (`not(miri)`), **not** C1 (no Miri-sized test at `bits` 17/18).
- Local Miri results this review: `miri_spell_inline_long_boundaries_and_bailout`, `miri_spell_codes_until_long_exact_even_and_odd_slices`, `miri_outq_wire_and_wire_xor`: pass (29 s). `miri_reject_a_disconnected_primary_cycle`, `miri_deferred_tour_on_a_checked_in_stream`: pass (688 s). Scratch `adv_miri_spell_exact` with `+avx2`: pass (S1/S5 under Miri). Scratch `adv_const_bits_matches_v2_fast` under Miri (m = 65 537 and 131 073, bits 17 and 18) plus portable `adv_miri_spell_exact`: pass (992 s).
- Release lib suite on the default build: 327 passed, 0 failed, 7 ignored (instrumented copy; the unmodified tree's targeted subset 22/22).

## 6. Non-safety blocker found (release gate)
**aarch64 clippy fails on the new default build.** `ReaderOf::wire_with` (outq.rs:1136-1138, `cfg(any(feature = "wire-branchless", feature = "atlas-fused-seal-wire"))`) has its only callers under `cfg(target_arch = "x86_64")`, so on aarch64 it is dead code. `cargo clippy --all-targets --target aarch64-unknown-linux-gnu -- -D warnings` (what `.github/workflows/aarch64.yml:67` runs) reports `error: method 'wire_with' is never used` at src/open/outq.rs:1138. `--no-default-features --features out-scratch-flat,par-fused` is clean. Smallest fix: `#[cfg_attr(not(target_arch = "x86_64"), allow(dead_code))]` on `wire_with` (or add `target_arch = "x86_64"` and `not(miri)` to its cfg; under Miri on x86_64 it is also unused, a warning there).

## 7. Recommended follow-ups (non-blocking for B5)
1. N-S1: make `spell_program_page` `unsafe fn` or pass `Kernels`.
2. Fix or relabel `worker_kernel_stack_large_open_block_parity`: it reaches none of the code it documents. Commit a direct differential like the scratch `adv_const_bits_matches_v2_fast` (cheap, 0.06 s) and a guard-page/exact-allocation test for `wire_band_avx2` and `spell_codes_fast(avx2=true)`; let the `+avx2` Miri step run the spell test with `avx2 = true` when `cfg!(target_feature = "avx2")`.
3. N-S2: honour the caller's `Kernels` in `spell_direct`, `spell_evac_u16_no_settle` and `wire_fwd_edges` (or document that `Kernels::scalar()` does not govern them).

## Artefacts
- Scratch harness (not committed; built against the `55a0ea1ec1` tree): docs/journal/2026-12-21-release-0535-b5/wks-harness/wks_adv_tests.rs, the `adv_const_bits_tests` module (now committed as `out_tail_tour::const_bits_chase_tests`, see the patch), counters (`wkscov`, in the patch); full diff vs the repo in docs/journal/2026-12-21-release-0535-b5/wks-harness/b5-wks-harness.patch (also shows the repo's later `kernel_hit!` lines as removals; ignore those).
- Miri logs were kept in the review session's temporary directory only; results are summarised in §5.
