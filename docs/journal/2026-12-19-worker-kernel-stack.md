# Worker-Side Kernel Stack on `10t_par_fused`: Predictions vs Results

- **Date:** 2026-12-19
- **Investigations / claims:** `decoder-composition--worker-kernel-stack`, `hot-loop-chain-spelling-production`
- **Base:** `research/par-fused-10t` (`a736fc3105f045d0b902542cc90d775846b7c2d4`, PR `#3762`, confirmed on physical i9-10900K at **`109.08 ms`, `7.69 GB/s`** default / **`109.46 ms`, `7.66 GB/s`** `jcc32`)
- **Source planner:** `docs/journal/2026-12-19-cost-planner.md` (`research/cost-map/plan.py`), owner direction + amendment (19 December 2026)
- **Combined i9 recipe:** `bench-worker-kernel-stack-i9` (`.just/worker-kernel-stack-i9.just`, `research/composition-probes/worker-kernel-stack/i9/`)

---

## 1. Executive Summary

Following the cost planner (`#3759`) and the owner amendment after `10t_par_fused` (`#3762`, `109.08 ms`, `7.69 GB/s`, `κ = 0.1009`) and `V6b` (`bench-v6-in-context-i9`, `#3764`, **KEEP**) were confirmed on the physical i9-10900K, we built the worker-side kernel levers directly on top of `research/par-fused-10t`, gated behind opt-in Cargo features (`default` build unchanged):

| Priority / Rank | Lever | Feature | Disposition | Pre-impl `plan.py` (`10t_par_fused`, def / jcc32) | VM `4t_par_fused` (def / jcc32) | VM `1t_oneshot` (def / jcc32) | Callgrind (`w00`, `par-fused`) |
|---|---|---|---|---:|---:|---:|---|
| **Priority 1 (Rank 5)** | **`V6b` register-chain elimination + direct link stores** (`#3747`/`#3764`, B5 ACCEPTED `#3741`) | `elim-v6b` | **KEPT in stack** | `0.9844×` / `0.9843×` (`108.33 ms`, anchored `107.38 ms`) | `0.9866×` / `0.9748×` | `0.9789×` / **`0.9890×`** | `Ir -2.41%`, `Bcm -0.56%` |
| **Priority 2 (Rank 6)** | **`pass1` `out.resize` zero-fill removal** | *(none)* | **DROPPED** *(not repeated)* | *(hypothetical `-23% pass1`: `0.9734×`, `-2.93 ms`)* | — | — | **`construct_capped` `out.resize` = `0.06% Ir` (`1.76M / 2,822.6M`) inside `10t_par_fused`!** |
| **Priority 3 (Rank 4a)** | **`P6`/`PB6` 1× in-loop `LONG` + AVX2 `bl64` + `.p2align 6` in `spell_settle`** (`T5` dropped per `#3764`) | `spell-inline-long` | **KEPT in stack** | `0.9771×` / `0.9832×` (`107.52 ms`, anchored `106.58 ms`) | **`0.9461×`** / `0.9754×` | **`0.9757×`** / `0.9729×` | `Ir -1.66%`, **`Bcm -11.36%` (`-152.9k`)** |
| **Rank 4b** | **1-byte literal-storm reduction** (`LLP16` v1; `SWAR4` v2) | `spell-literal-prefix` *(diagnostic only)* | **EXCLUDED from stack** | *(part of spelling headroom)* | v1 `1.005–1.021×`; v2 `1.013–1.037×` | v1 `1.016×`; v2 `1.013×` | v1 `Ir -5.69%` (15-cyc serial chain); v2 **`Bcm +156k` (`+12.7%`)** |
| **Priority 1 + 3** | **`V6b + P6`** | `elim-v6b,spell-inline-long` | **KEPT** | `0.9615×` / `0.9676×` (`105.80 ms`, anchored **`104.88 ms` / `8.00 GB/s`**) | **`0.9707×`** / **`0.9260×`** *(both CIs `< 1.000`)* | **`0.9643×`** / **`0.9679×`** *(both CIs `< 1.000`)* | `Ir -4.07%`, `Bcm -11.77%` |
| **Rank 7a** | **Branch-minimized AVX2 wiring (`span <= 16` two-`vpmaskmovd` + 16-wide loop)** | `wire-branchless` | **KEPT in stack** | `0.9841×` / `0.9841×` (`108.29 ms`, anchored `107.35 ms`) | `0.9664×` / `0.9838×` | `0.9751×` / `0.9935×` | `wire_fwd_edges` **`Ir -59.8%`, `Bcm -39.2%`** (total `Bcm -3.51%`) |
| **Rank 7b** | **Const-`BITS` (`17`/`18`) 12-lane spill-free scalar chase** (`links` L2 shrinkage blocked at fixed `m`) | `chase-wide-const-bits` | **KEPT in stack** | `0.9721×` / `0.9723×` (`106.97 ms`, anchored `106.04 ms`) | `1.0048×` / `0.9753×` *(VM 2 MiB L2)* | `1.0153×` / `0.9993×` *(VM 2 MiB L2)* | `0` `%rsp` lane spills, 1-uop `shr $0x11` |
| **Combined Stack** | **`V6b + P6 + wire-branchless + chase-wide-const-bits`** | `worker-kernel-stack` | **QUEUED for i9** | **`0.9177×` / `0.9240×`** (`100.98 ms` / **`8.31 GB/s`**; anchored **`100.10 ms` / `8.38 GB/s`**) | **`0.9127× [0.892, 0.953]`** / **`0.9362× [0.884, 1.007]`** | **`0.9286× [0.908, 0.948]`** / **`0.9481× [0.939, 0.978]`** | **`Ir -4.52%` (`-11.15M`), `Bcm -15.24%` (`-205.1k`)** |

**Key headlines:**
1. **`pass1` zero-fill removal (Rank 6) is irrefutably dead under `10t_par_fused`:** Direct Callgrind profiling of `10t_par_fused` (`a736fc310`) on full `corpora/wikidata.bz2` (209.7 MB, 431 blocks, 233 Open) shows `Kernel::construct_capped`'s `out.resize(n + INLINE, 0)` accounts for **`1,763,885 / 2,822,612,411 = 0.06%` of whole-decode instructions** (`0.12%` for all `memset`s in the entire binary combined), because `par_fused.rs`'s `POOLED_FROM = 64 KiB` LIFO pool already preserves hot `~900 KiB` buffer lengths. The planner's `102.88 ms (8.15 GB/s)` projection for `V6b + P6 + pass1` over-credits `pass1` by `-2.93 ms` (from the 1T OLS intercept where runts shrink `Scratch::ll`).
2. **Rank 7a + 7b more than replace the unavailable `pass1` savings:** Stacking `V6b + P6 + wire-branchless + chase-wide-const-bits` onto `10t_par_fused` predicts **`100.98 ms` (`8.31 GB/s`)** on `plan.py` (**`100.10 ms` / `8.38 GB/s`** anchored to measured `109.08 ms`) and achieves **`0.9127× [0.8923, 0.9532]`** (`default`, `-0.50 pp` vs `plan.py`'s `0.9177×`) and **`0.9362×`** (`jcc32`, `+1.22 pp` vs `plan.py`'s `0.9240×`) on VM `4t_par_fused`, with `294/294` SHA-256 exactness cells and `1,320/1,320` malformed-input parity checks passing.
3. **1-byte literal-storm branching hits an information-theoretic wall inside the speller:** Both SIMD prefix compaction (`LLP16`, v1: 15-cycle serial `p_cur += 2*k` dependency chain on non-literals) and 4-code SWAR all-literal skipping (`SWAR4`, v2: `0.816^4 = 44.3%` near-50/50 branch entropy adding `+156k` mispredicts) lose to unconditional 1× `PB6` (`10` instructions, zero spills, `1` branch at `6.43%` LONG, `-152.9k` mispredicts). Reducing the 1-byte literal storm requires reducing `m` at construction time (Rank 3), not branching in the speller.

---

## 2. Pre-Implementation Planner Predictions (`plan.py`)

Recorded from `research/cost-map/plan.py` (`7d1b5da3`) before measurement and frozen in `research/composition-probes/worker-kernel-stack/i9/prediction.json` (Wikidata ×4, `838,800,784` B out). Anchored columns scale by the confirmed i9-10900K `bench-par-fused-i9` baseline (`109.08 ms` / `7.69 GB/s` default, `109.46 ms` / `7.66 GB/s` `jcc32`, `κ = 0.1009 / 0.1013`):

| Arm | `plan.py` `10t_par_fused` def (`ms` / ratio / `GB/s`) | Anchored i9 def (`ms` / `GB/s`) | `plan.py` `10t_par_fused` jcc32 (`ms` / ratio / `GB/s`) | Anchored i9 jcc32 (`ms` / `GB/s`) | `plan.py` `1t_fused` def ratio |
|---|---:|---:|---:|---:|---:|
| `pf_base` | `110.04` / `1.0000×` / `7.62` | `109.08` / `7.69` | `110.30` / `1.0000×` / `7.60` | `109.46` / `7.66` | `1.0000×` (`951.29 ms`) |
| `pf_v6b` | `108.33` / `0.9844×` / `7.74` | `107.38` / `7.81` | `108.57` / `0.9843×` / `7.73` | `107.74` / `7.79` | `0.9845×` |
| `pf_p6` | `107.52` / `0.9771×` / `7.80` | `106.58` / `7.87` | `108.45` / `0.9832×` / `7.73` | `107.62` / `7.79` | `0.9765×` |
| `pf_v6b_p6` | `105.80` / `0.9615×` / `7.93` | `104.88` / `8.00` | `106.72` / `0.9676×` / `7.86` | `105.91` / `7.92` | `0.9610×` |
| `pf_v6b_p6_pass1_hyp` *(DROPPED)* | **`102.88`** / `0.9349×` / **`8.15`** | `101.98` / `8.23` | `103.77` / `0.9408×` / `8.08` | `102.98` / `8.15` | `0.9323×` |
| `pf_r7a` (`wiring 0.65×`) | `108.29` / `0.9841×` / `7.75` | `107.35` / `7.81` | `108.55` / `0.9841×` / `7.73` | `107.72` / `7.79` | `0.9848×` |
| `pf_r7b` (`chase 0.80×`) | `106.97` / `0.9721×` / `7.84` | `106.04` / `7.91` | `107.24` / `0.9723×` / `7.82` | `106.43` / `7.88` | `0.9721×` |
| **`pf_stack` (`V6b+P6+r7a+r7b`)** | **`100.98`** / **`0.9177×`** / **`8.31`** | **`100.10`** / **`8.38`** | **`101.91`** / **`0.9240×`** / **`8.23`** | **`101.14`** / **`8.29`** | **`0.9178×`** |

Note that on `bench-par-fused-i9`, measured i9 `wiring` CPU was `55.32 ms` (`+7.23 ms` above the planner's `48.09 ms`), `spell_settle` was `241.71 ms` (`+10.05 ms`), and `chase_or_walk` was `152.29 ms` (`+4.55 ms`), so the real i9 headroom on Ranks 4a, 7a, and 7b is slightly larger than `plan.py`'s baseline table.

---

## 3. Per-Lever Implementation, Audit, and Results

### 3.1 Priority 1 (Rank 5): `V6b` Elimination (`elim-v6b`)

- **File:** `src/open/endpoint/out_scratch_flat.rs` (gated behind `#[cfg(feature = "elim-v6b")]`; default build remains 100% safe Rust).
- **Mechanism:** Ports the exact i9-KEEP `V6b` patch from `bench-v6-in-context-i9` (`#3747`/`#3764`, B5 ACCEPTED `#3741`): `FlatSliceElim::eliminate_narrow` keeps the `Narrow` elimination loop state in registers with out-of-line `put_cold` and `step_out_of_range`, while `FlatSliceElim::node()` initializes the link words with direct `self.a[at..]` stores instead of `slice::fill(0)` (eliminating 1.80M libc `memset` calls/decode while preserving B5 invariant I). Includes all 5 `narrow_tests` differential fuzz and invariant-I tests.
- **Results vs prediction:**
  - Callgrind (`w00`, `par-fused`): `Ir -2.41%` (`-5.96M`), `Bcm -0.56%`.
  - VM `4t_par_fused`: `0.9866×` default / `0.9748×` `jcc32` (vs `plan.py` `0.9844×` / `0.9843×` — **+0.22 pp** on default).
  - VM `1t_oneshot`: `0.9789×` default / `0.9890× [0.9723, 0.9974]` `jcc32`.

### 3.2 Priority 2 (Rank 6): `pass1` `out.resize` Zero-Fill Removal — **DROPPED**

Before implementing any arm, we audited every prior result and ran a direct Callgrind census inside `10t_par_fused`:

1. **PR `#3501` (`packed-quantum-uninit-spell` arm `U`):** Removed 100% of `out.resize(n + INLINE, 0)` with `MaybeUninit<u8>` on the physical i9 and measured **`1.006×`** (null).
2. **Neon Round 2 `R2-A4`** (`docs/journal/2026-12-18-neon-projected-ideas-round2.md:103`): Priced it at `~3.6% Ir` on 1T decode, cited `#3501`, and killed it.
3. **`fill-free-construction` (`#3678`, `frontier/dead-ends.tsv:181`):** Proved via Callgrind census + unsafe upper-bound arm `U` (`reserve + set_len`) that on worker routes (`reader 4`, `decode_parallel 4`), buffer reuse keeps `out.len()` intact so `out.resize(n + 16, 0)` only fires on ~18–21 of 233 Open blocks (`0.36–0.40% Ir`, `0.08 B/byte out`, null wall `0.974–1.018×`).
4. **Direct `10t_par_fused` Callgrind census (`a736fc310`, `corpora/wikidata.bz2`, 431 blocks / 233 Open, `4T`):**
   - Total program `Ir`: **`2,822,612,411`**
   - Total `__memset_avx2_unaligned_erms` (entire binary): **`3,521,751 Ir` (`0.12%`)**
   - `Kernel::construct_capped` (`out.resize(n + INLINE, 0)`): **`1,763,885 Ir` (`0.06%`)** across `217` calls (mean `8.1k Ir`).
   - Why: `src/pooled/par_fused.rs` recycles output buffers via `POOLED_FROM = 64 KiB` LIFO, preserving `~900 KiB` initialized lengths across all 233 Open blocks (`n ∈ [899,809, 900,000]`). Only the initial pool misses (`~10` at 4T, `~15–20` at 10T) ever grow from `len == 0`, and those pages must be first-touched by `OutQ16` and `spell_settle` regardless.
5. **Why `cost-planner.md` projected `-23%` of `pass1` (`-2.93 ms` wall):** It extrapolated `cost-map.md`'s 1T OLS intercept (where 1T `decode` shrinks `Scratch::ll` on 197 non-Open runts and re-zeroes `171 MB`) onto 10T recycled workers. The other half of Rank 6 (`take_thick` inlining) was already killed across 10 variants in `hot-loop-chain-pass1` (`frontier/dead-ends.tsv:207-216`).

**Disposition:** **DROPPED** (do not repeat `#3501`).

### 3.3 Priority 3 (Rank 4a): `P6`/`PB6` Inside Fused `spell_settle` (`spell-inline-long`; `T5` Dropped)

- **Files:** `src/open/out_tail_tour.rs`, `src/open/out_tail_tour/program.rs` (`#![forbid(unsafe_code)]` preserved in `program.rs`).
- **Why `T5` was dropped:** In `bench-v6-in-context-i9` (`#3764`), `t5` and `v6b_t5` tripped the `text/1T` guard (`1.0061×` / `1.0085×` default on 0 Open blocks due to unaligned placement shifts).
- **Mechanism:** Outlined runtime-dispatched `spell_inline_long_avx2` (`#[target_feature(enable = "avx2")]`, `#[inline(never)]`) and portable `spell_inline_long_portable`, unified across all four fused `spell_settle` / `no_settle` paths (`spell_direct_settle`, `spell_direct_no_settle`, `spell_evac_u16_settle`, `spell_evac_u16_no_settle`) and `Program::emit` (via safe `spell_program_page`).
  - **Fixed 64 B loop alignment:** `core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags))` pins the hot loop header per `#3747`.
  - **1× `PB6` loop (upgraded from 2× `P6` after v1/v2 ablation):** Eliminates the 50/50 `if l0 != LONG` branch split present in 2× pair loops (`#3734`), leaving a single 10-instruction, 49-byte, zero-spill hot loop (`0x5a7e0..0x5a811`, zero 32 B JCC boundary crossings):
    ```asm
    5a7e0: shl    $0x4,%r11d
    5a7e4: vmovups (%rbx,%r11,1),%xmm0
    5a7ea: vmovups %xmm0,(%r9)
    5a7ef: add    %rax,%r9
    5a7f2: add    $0x2,%rdx
    5a7f6: cmp    %r15,%rdx
    5a7f9: jae    5a985
    5a7ff: movzwl (%rdx),%r11d
    5a803: movzbl 0x0(%rbp,%r11,1),%eax
    5a809: cmp    $0xff,%rax
    5a80f: jne    5a7e0
    ```
  - **In-loop `LONG` copy (`copy_long_avx2_bl64`):** Branchless 4×16 B overlapping XMM stores for `16..=64 B`, 64 B-stepped AVX2 `vmovdqu` loop + overlapping 64 B tail for `> 64 B`, cold `< 16 B` fallback (zero `memcpy@PLT` clobbers).
- **Results vs prediction:**
  - Callgrind (`w00`, `par-fused`): `Ir -1.66%` (`-4.09M`), **`Bcm -11.36%` (`-152,926` fewer mispredicts — more than double 2× `P6`'s `-66.5k`!)**.
  - VM `4t_par_fused`: **`0.9461× [0.9158, 0.9984]`** default / `0.9754×` `jcc32` (beats `plan.py`'s `0.9771×` / `0.9832×`).
  - VM `1t_oneshot`: **`0.9757× [0.9390, 0.9940]`** default / `0.9729×` `jcc32`.
  - Combined `pf_v6b_p6`: **`0.9707× [0.9005, 0.9875]`** def / **`0.9260× [0.8481, 0.9816]`** `jcc32` on `4t_par_fused`, and **`0.9643× [0.9146, 0.9884]`** def / **`0.9679× [0.9508, 0.9888]`** `jcc32` on `1t_oneshot` — **wholly `< 1.000` in all four Wikidata cells**, with `text/1T` `jcc32 = 0.9875×` (default CI contains `1.000`).

### 3.4 Rank 4b: 1-Byte Literal-Storm Reduction (`spell-literal-prefix`) — **MEASURED NEGATIVE, EXCLUDED FROM STACK**

We built and measured two distinct designs attacking the `81.56%` 1-byte literal storm (`codes < 256` with `widths[c] == 1 && slots[c][0] == c as u8`):

1. **v1 (`LLP16` AVX2 leading-literal-prefix compaction):** Vector-scanned 16 `u16` codes (`vpminuw` + `vpcmpeqw` + `vpmovmskb` + `tzcnt`), packed low bytes (`vpackuswb`), stored `k` literal bytes, and advanced `p_cur += 2 * k`.
   - Callgrind: `Ir -5.69%`, `Bcm -6.72%`.
   - VM wall/CPU: **REGRESSED** (`1.0051×` default / `1.0205×` `jcc32` on `occ-1-4`, `+3.8%` slower than `r4a`).
   - Root cause: 15-cycle serial `p_cur` dependency chain (`vmovdqu -> vpminuw -> vpcmpeqw -> vpmovmskb -> not -> tzcnt -> p_cur += 2*k`) paid on all `380k` non-literals (`k == 0`), where the entire AVX2 iteration emits zero bytes.
2. **v2 (`SWAR4` 4-code all-literal fast-skip):** Loaded 4 `u16` codes in one 64-bit GPR (`q`) and branched on `(q & 0xFF00_FF00_FF00_FF00) == 0` -> 3 ALU ops + single `u32` store + constant `p_cur += 8` (zero serial chain).
   - Callgrind: `Ir -4.14%`, **BUT `Bcm` jumped `+156k` (`+12.7%` whole-program mispredicts; `502k` in `spell_literal_prefix_avx2` alone!)**.
   - VM wall/CPU: **REGRESSED** (`1.0125×` default `oneshot`, `1.0371×` `jcc32` `occ-1-4`).
   - Root cause (information-theoretic): On Wikidata (`p_lit = 0.8156`), `p_lit^4 = 0.443` sits right at maximum 50/50 branch entropy. Every branch separating literals from inline non-literals (`k = 1, 2, 4, 8, 16`) pays `~1.5–4.0 cyc/code` in BadSpec, exceeding `PB6`'s unconditional `~1.85 cyc/code` (since `slots[0..256]` is only 4 KiB and 100% L1d-hot).

**Disposition:** Retained as an opt-in diagnostic feature (`spell-literal-prefix`), **excluded from `worker-kernel-stack`**.

### 3.5 Rank 7a: Wiring Bad-Speculation Fix (`wire-branchless`)

- **Files:** `src/open.rs`, `src/open/outq.rs` (`#![forbid(unsafe_code)]` preserved in `outq.rs`).
- **Mechanism:** Specializes `wire_fwd_edges` out of the band loop (`wire_fwd_edges_plain_avx2`, `wire_fwd_edges_plain`, `wire_fwd_edges_aa`) so `!wide && !collect_aa` executes zero per-band dispatch branches and zero `vzeroupper` transitions. Note `Band::dst()` is non-monotonic (`out_scratch_flat.rs:308`), so masked stores are mandatory.
  - **v1 (`span < 8` single `vpmaskmovd` + 8-wide loop):** Cut wiring `Ir -53.0%`, `Bcm -12.7%`, leaving `94.3k/95.8k` mispredicts on `if span >= 8` (`43.6%` miss) and the 8-wide loop exit (`31.9%` miss).
  - **v2 (`span <= 16` branchless two-`vpmaskmovd` + 16-wide AVX2 loop + 16-wide overlapping tail, plus safe branchless `1..=3` fallback in `outq::fill_fwd_overlap_branchless`):**
    - Callgrind `wire_fwd_edges` (`w00`): **`Ir -59.8%` (`5.68M -> 2.28M`)**, **`Bcm -39.2%` (`113.6k -> 69.1k`)** — matching `cost-planner.md`'s `42%` BadSpec ceiling!
    - Whole-program `par-fused` Callgrind: `Ir -0.84%`, `Bcm -3.51%` (`-47.2k`).
    - VM `4t_par_fused`: `0.9664×` default / `0.9838×` `jcc32` (vs `plan.py` `0.9841×`).

### 3.6 Rank 7b: Wider Chase MLP / L2-Resident `links` (`chase-wide-const-bits`)

- **L2-resident `links` audit:** `narrow-links` (`research/explorations/narrow-links/README.md`) already proved `232/233` Wikidata Open blocks require `17–18` bits for `next` + `10–12` bits for `code` (`26–30` bits total; `m <= 65,536` on only `1/233` blocks; mean `links` = `446 KiB` vs i9's `256 KiB` L2). Shrinking `links` below `u32` is impossible at fixed `m` (it requires Rank 3 `m`-reduction).
- **Live Rank 7b lever (`chase-wide-const-bits` in `src/open/out_tail_tour.rs`):** Solves the spill wall left open by `wide-lane-chase` (`#3670`) by specializing `Arena::run_out_u16_const_bits::<BITS, 12>` for `BITS = 17` and `18` (`99.6%` of Wikidata Open blocks), with `L = 12` dividing `N = 96` evenly and `.p2align 6` loop alignment.
  - Frees the 3 GPRs spent on dynamic `shift`/`mask`, keeping **all 12 scalar lanes in GPRs with zero `%rsp` lane spills** (verified via `objdump`), and replaces Skylake's 3-uop variable shift `shr reg, %cl` with 1-uop immediate `shr $0x11` / `shr $0x12`.
  - **VM vs i9 expectation:** On this VM's `2 MiB` L2/core, `446 KiB` `links` fits in L2 (`pf_r7b` alone is `1.0048×` def / `0.9753×` `jcc32` on `4t_par_fused`, yet composes cleanly inside `pf_stack` to `0.9127×` / `0.9362×`). On physical i9 (`256 KiB` L2, `15%` L2 miss rate to L3), 12 spill-free scalar lanes saturate all 12 LFBs; the i9 recipe measures `pf_r7b` both standalone and stacked so the physical i9 isolates its exact marginal value.

---

## 4. Verification, B5 Safety, and Combined VM Ablation (`par-fused`)

### Verification summary
- **Clippy:** `cargo clippy --all-targets -- -D warnings` clean on both default and `--features par-fused,worker-kernel-stack` (and `--features spell-literal-prefix`).
- **Unit tests:** `cargo test --release --lib --features par-fused,worker-kernel-stack`: **73/73 `open::`** (including all 5 `narrow_tests` V6b B5 fuzz tests and new boundary tests `miri_spell_inline_long_boundaries_and_bailout` and `worker_kernel_stack_large_open_block_parity`) + **7/7 `pooled::`** PASS.
- **Exactness matrix (`results/par-fused-exactness.tsv`):** **294/294 PASS** (7 arms × 2 builds × 7 corpora × 3 modes `10t_par_fused` 4T, `1t_fused`, `1t_oneshot`, SHA-256 identical to `pf_base`).
- **Malformed-input parity (`check_malformed.py`, `results/malformed-{default,jcc32}.txt`):** **1,320/1,320 PASS** (44 mutated Wikidata/text streams — truncations, magic/level/CRC corruptions, bit-flips, trailing junk × 3 routes × 5 arms × 2 builds, identical `(rc, err, out, hash)`).
- **B5 safety audit:** Every new/changed `unsafe` block carries explicit B5 preconditions and bounds proofs:
  - `elim-v6b` (`out_scratch_flat.rs`): verbatim B5-ACCEPTED (`#3741`) `eliminate_narrow` + direct-store `node()` (`#3747`/`#3764`, invariant I preserved).
  - `spell-inline-long` (`out_tail_tour.rs`): `d + (cnt - start_wi) * INLINE <= limit`, `end <= end_max`, `end + (cnt - wi - 1) * INLINE <= limit` checked before every `copy_long_avx2_bl64`; `out_tail_tour/program.rs` keeps `#![forbid(unsafe_code)]`.
  - `wire-branchless` (`open.rs`): `outq::ReaderOf::wire_with` guarantees `cur.len() >= 2 * span`; explicit `cur.len() >= 32 && dst + 16 <= edges_len` before two `_mm256_maskstore_epi32`; `src/open/outq.rs` keeps `#![forbid(unsafe_code)]`.
  - `chase-wide-const-bits` (`out_tail_tour.rs`): `links.len() <= (1usize << BITS)` checked before entering `run_out_u16_const_bits::<BITS, 12>`, proving `(e & MASK) < links.len()` for every lane step (`next` bounded by verified edge mask + page capacity).

### VM 9-round interleaved ablation (`par-fused-vm-timings.jsonl`, 476 samples)

| Arm | `4t_par_fused` def [95% CI] | `4t_par_fused` jcc32 [95% CI] | `1t_oneshot` def [95% CI] | `1t_oneshot` jcc32 [95% CI] | `text/1T` def / jcc32 | RSS (`4t` def) |
|---|---:|---:|---:|---:|---:|---:|
| `pf_base` | `1.0000` (`135.70 ms`) | `1.0000` (`138.15 ms`) | `1.0000` (`700.83 ms`) | `1.0000` (`633.46 ms`) | `1.0000` / `1.0000` | `29,452 KiB` |
| `pf_v6b` | `0.9866` [`0.910, 1.019`] | `0.9748` [`0.860, 1.161`] | `0.9789` [`0.958, 1.018`] | **`0.9890` [`0.972, 0.997`]** | `1.0086` / `0.9925` | `29,336 KiB` |
| `pf_p6` | **`0.9461` [`0.916, 0.998`]** | `0.9754` [`0.827, 1.047`] | **`0.9757` [`0.939, 0.994`]** | `0.9729` [`0.951, 1.001`] | `1.0348` / `0.9970` | `28,816 KiB` |
| `pf_v6b_p6` | **`0.9707` [`0.901, 0.988`]** | **`0.9260` [`0.848, 0.982`]** | **`0.9643` [`0.915, 0.988`]** | **`0.9679` [`0.951, 0.989`]** | `1.0149` / `0.9875` | `29,384 KiB` |
| `pf_r7a` | `0.9664` [`0.911, 1.025`] | `0.9838` [`0.819, 1.018`] | `0.9751` [`0.932, 1.014`] | `0.9935` [`0.977, 1.012`] | `1.0196` / `0.9921` | `28,720 KiB` |
| `pf_r7b` | `1.0048` [`0.967, 1.034`] | `0.9753` [`0.816, 1.062`] | `1.0153` [`0.975, 1.060`] | `0.9993` [`0.980, 1.022`] | `1.0540` / `0.9891` | `29,296 KiB` |
| **`pf_stack`** | **`0.9127` [`0.892, 0.953`]** (`125.82 ms`) | **`0.9362` [`0.884, 1.007`]** (`130.19 ms`) | **`0.9286` [`0.908, 0.948`]** (`653.76 ms`) | **`0.9481` [`0.939, 0.978`]** (`600.50 ms`) | `1.0174` / **`0.9871`** | `28,760 KiB` |

*(VM `default` `text/1T` CIs all cross `1.000` except `pf_r7b`, with `cpu_ratio = 1.0000` on `pf_p6`, `pf_r7a`, `pf_stack`; `jcc32` `text/1T` is `0.987–0.997×` across every arm. Physical i9 `bench-worker-kernel-stack-i9` runs 12 pinned `text/1T` rounds in both builds as a binding guard.)*

---

## 5. Combined Physical i9 Recipe (`bench-worker-kernel-stack-i9`)

- **Recipe:** `.just/worker-kernel-stack-i9.just` (`just submit bench-worker-kernel-stack-i9`, dry-run `just validate-bench-worker-kernel-stack-i9`, `expect=30m`).
- **Coverage:** Measures all 7 arms (`pf_base`, `pf_v6b`, `pf_p6`, `pf_v6b_p6`, `pf_r7a`, `pf_r7b`, `pf_stack`) in both `default` and `jcc32` builds across:
  1. `10t_par_fused` (10T unpinned, Wikidata ×4, 12 rotated rounds) + `10t_par_fused_inmem` (`pf_base` vs `pf_stack`).
  2. `1t_fused` (pinned CPUs 0,1) + `1t_oneshot` (pinned CPU 0) on Wikidata ×1, and `text_1t` guard (pinned CPU 0, 12 rotated rounds).
  3. Whole-process `perf stat` (`cycles,instructions,branches,branch-misses,LLC-load-misses`, 5 reps) at `10t_par_fused` and `1t_fused` + `read_only` control.
- **Frozen decision rule (`i9/score.py`):** **KEEP** per arm iff `10t_par_fused` paired wall geometric mean 95% t-CI is wholly `< 1.000` in **both** `default` and `jcc32` builds, `text/1T` guard 95% t-CI lower bound `<= 1.005` in both builds, peak RSS `<= 1.05× pf_base`, and 100% SHA-256 parity.
