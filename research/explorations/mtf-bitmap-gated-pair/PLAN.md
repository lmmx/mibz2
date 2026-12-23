# PLAN: Pass-1 Bitmap-Gated Multi-Literal MTF (`explore--mtf-bitmap-gated-pair`)

- **Claim:** `explore--mtf-bitmap-gated-pair` (session `3d913105b1c3`, mechanism `pass1-gt16-gated-pair-mtf`)
- **Baseline pin:** `origin/master` `0164e72d` (`v0.5.35` default: `par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2`)
- **Target kernel:** `src/runs.rs::front_avx2_u8` (#1 front-half stage on 0.5.35: **438.0M Ir = 17.5% of non-memset `decode-1t` Ir** on Wikidata x1; **278.1M Ir = 18.7%** on distinct `c00-100`; **30.7 ms = 12.7%** of i9 10T CPU ledger in `docs/journal/2026-12-22-ground-up-decoder.md`)
- **Host:** 4-vCPU `Intel(R) Xeon(R) CPU @ 2.00GHz` (family 6 model 85, Skylake-SP, single Port-5 shuffle unit matching Comet Lake i9-10900K). VM screening only (no physical i9 run under this claim).
- **Corpora:**
  - `wikidata`: all 383 records-route blocks from `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; covers all 233 Open blocks + 150 non-Open records-route blocks; 15,148,085 literals).
  - `c00`: all 436 distinct blocks from `prefix/wikidata-20261214/c00.bin` (43,908,163 literals; 1.8x denser thin runs than benchmark).
  - `synthetic`: edge/refusal suite (empty, all-RUNA, all-RUNB, `s==2`, `s==16`/`17`, `s==32`/`33`, `s==255`, runs `> 127`, spans `> 22`, word-crossing stretches, `max_len` overflow).

## Prior evidence & what is new

- `frontier/dead-ends.tsv:58`: per-literal `s < 17` 1-`vpshufb` branch regressed +10..18% from 15–17.5% misprediction.
- `frontier/dead-ends.tsv:192-196` (`hot-loop-chain-mtf-front`): `V1/V1f` (base+disp), `V2` (`cold_path`), `V3/V3b` (3-shuffle near move), `V4` (deferred counts), `V5/V5w` (tile-expanded positions) produced zero VM keepers on Golden Cove.
- `docs/journal/2026-12-20-atlas-hill-climb.md:180-181`: `B1_V3b` (`1.023x D / 0.993x J`) and `B2_PAIR16` (`1.464x D / 1.395x J` — branched per pair on `((s-1)|(s2-1)) < 16` with ~21.6% unpredictable fallback + `w2!=0` branch) stopped on Skylake-SP.
- `research/composition-probes/rle2-executing-huff-front/findings.tsv:8`: `PAIR32` (31.7 KiB table) regressed `1.043–1.107x` because the table spilled L1d (+39..41% D1mr) and pair/word-boundary branching added +27..37% Bcm.

**What is new:** Shift the `s <= 16` / `s <= 32` classification into `front_avx2_u8`'s Pass 1 (already loading 64 bytes/iter into `ymm2, ymm3`), emitting a 3rd L1d-hot bitmap (`gt16` or `gt32`, ~1.7 KiB/block) alongside `lit` and `one`. Pass 2 uses that bitmap to enter **counted/stretch-bounded** fast loops with **zero per-literal/per-pair `s <= 16` branch** on **100% L1d-resident** tables (`STEPS16` = 256 B, `COMP16` = 4 KiB).

## Pre-timing census (measured before this plan)

| Metric | `wikidata` (431 blks) | `c00` distinct (436 blks) |
|---|---:|---:|
| `s <= 16` / `s <= 32` | 84.83% / 98.48% | 83.31% / 98.27% |
| `s <= 16` 1-bit / 2-bit miss rate | 22.43% / 17.47% | 24.42% / 19.31% |
| `w == 1` (`zeros_after == 0`) | 71.67% | 70.89% |
| 64-sym words ALL `s <= 16` (share of lits) | 16.56% (16.23%) | 17.13% (13.83%) |
| 64-sym words ALL `s <= 32` (share of lits) | 75.49% (80.75%) | 71.58% (73.06%) |
| `lt16` (RUN ok) stretch `>= 4` / `>= 8` | 74.8% / 60.1% | 71.9% / 56.0% |
| `pure16` (no RUN) stretch `>= 2` / `>= 4` | 68.6% / 48.1% | 66.9% / 40.6% |
| non-overlap 2-lit pairs in `s <= 16` (any `w`) | 38.69% lits saved | 37.66% lits saved |
| non-overlap 2-lit pairs in `pure16` (`w=1`) | 31.73% lits saved | 30.45% lits saved |
| `s == 2` (`2after2`) | 14.53% (41.88%) | 17.18% (48.38%) |

## Arms

- **`A` (verbatim):** Exact copy of `src/runs.rs::front_avx2_u8` (`0.5.35` @ `0164e72d`).
- **`M1_word32`:** Pass 1 emits `gt32` (`s > 32`). Words with `gt32 == 0` (75.5% WD / 71.6% `c00` lit-words) run a `s < 33`-guaranteed loop with zero `cmp $0x21; jae` check and no far-path code.
- **`M2_stretch16`:** Pass 1 emits `gt16` (`s > 16`). While `tz` is strictly before the first set bit of `w & gt16`, runs a 1-`vpshufb` loop (`STEPS16`, 256 B) leaving `f1` untouched.
- **`M3a_pair16_stretch`:** Pass 1 emits `gt16`. Inside each `lt16` stretch (`stop = (w & gt16).trailing_zeros()`), consumes pairs of literals `(tz, t2)` via 1 `vpshufb(f0, COMP16[s1][s2])` (4 KiB table, `c2 | (c1 << 8)` from one `vmovd`, `f1` untouched!), falling back to `STEPS16` for any odd leftover literal.
- **`M3b_pair16_pure_w1`:** Pass 1 emits `gt16`. Computes `pure = w & !gt16` and handles adjacent 1-bit pairs (`(pure >> tz) & 3 == 3`, or `pure & (pure >> 1)` stretches) with `COMP16`, skipping `bzhi`/`shrx`/`cmp 0x7f` for the first literal (`w1 = 1`) and storing `(1, c1)` directly, while keeping `M2`/`A` for non-pure positions.
- **`M4_word16`:** Pass 1 emits `gt16`. Only enters the `STEPS16` + `COMP16` fast loop when an entire 64-symbol word has `gt16 == 0` (16.6% WD / 17.1% `c00` — zero stretch-entry branch on mixed words!).
- **`M5_s2_toggle`:** Fast-path for `s == 2` (`c = f0[1]; f0 = swap01`)? Only if a bitmap (`eq2`) or `(s1, s2) == (2, 2)` check beats 4 `vpshufb`s without branch blowup; **bonus arm: `M5_eq2_stretch`** using Pass 1 `neq2` bitmap to handle streaks of `s == 2` (14.5% WD / 17.2% `c00`, 42–48% `2after2`!) with zero `vpshufb`!
- **`M6_v3b_ctrl`:** Calibrated Skylake-SP control (3-shuffle `alignr + vpblendvb`, matching `atlas-hill-climb` `B1_V3b`).

## Frozen predictions (before timing)

1. **`P1` (`M1_word32`):** Because `s < 33` is already 98.5% predicted, removing it via a 64-bit `gt32` check saves only ~1–2% Ir and will land **0.96–1.02x** (unlikely to clear `0.94`).
2. **`P2` (`M2_stretch16`):** Cutting 4 `vpshufb` + 2 `vpor` -> 1 `vpshufb` on ~75% of literals will cut Skylake-SP Port-5 pressure substantially, but stretch-entry branching every ~7.6 literals (`1.70M` times on WD) will eat part of the gain. Predicted ratio: **0.88–0.98x** on `wikidata` and `c00`.
3. **`P3` (`M3a_pair16_stretch`):** Composing pairs with `COMP16` (4 KiB, `1 vpshufb / 2 lits`, `c2 | (c1 << 8)` from one `vmovd`) cuts Port-5 shuffles by up to **8x** on pairs and avoids `B2_PAIR16`'s 21.6% mispredict wall. However, checking `t2 < stop` inside the stretch still branches per pair (~2–3 lits). Predicted ratio: **0.80–0.96x** if pair-loop branch cost < Port-5 savings; **> 1.00x** if `Bcm` rises > +20%.
4. **`P4` (`M3b_pair16_pure_w1`):** Skipping `bzhi`/`shrx`/`cmp 0x7f` for the 1st literal of `pure16` `w1` pairs cuts `Ir` by the most (~20–30%), but checking adjacency adds a ~28–34%-missable branch unless counted over `pure` streaks (`>= 2`). Predicted ratio: **0.85–1.05x**.
5. **`P5` (`M4_word16`):** Word-level `gt16 == 0` has near-zero overhead on mixed words (only 1 branch per 64 symbols!), covering 16.6% of lit-words (16.2% WD / 13.8% `c00` lits). Predicted ratio: **0.95–0.99x** (safe win, bounded by 16% coverage).
6. **`P6` (`M6_v3b_ctrl`):** Replicates `atlas-hill-climb` `B1_V3b` (~0.99–1.03x).

## Frozen contract & decision rule

- **Exactness:** Every arm must match `A` bit-for-bit on return value, `runs` records, `counts`, `len`, `trusted`, and `injective` on ALL 383 `wikidata` blocks, ALL 436 `c00` blocks, and ALL synthetic edge/refusal cases, in BOTH `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`) builds before timing.
- **Timing protocol:** 15 interleaved, rotated rounds after 2 warmup rounds, pinned to CPU 0 (`taskset -c 0`), separately in `default` and `jcc32`, separately on `wikidata` (383 blks) and `c00` (436 distinct blks).
- **Callgrind audit:** `--cache-sim=yes --branch-sim=yes` on `A` and every competitive arm (`Ir`, `D1mr`, `Bcm`) on `wikidata`.
- **KEEP gate:** Paired median vs `A` **`<= 0.94`** (`>= 6%` faster on `front_avx2_u8`, translating to `~>= 0.8%` warm `10t_par_fused` CPU / `~>= 1.0%` fresh `decode_parallel` Ir!) on **BOTH** `wikidata` and `c00`, in **BOTH** `default` and `jcc32` builds, with exact parity.
- **Minor-win note:** Any arm between `0.94` and `0.98` in both builds & both corpora will be tested in full `decode` / `decode_parallel` context only if `Bcm` and `D1mr` do not regress; otherwise clean STOP.
- **Whole-decode pricing:** If any arm passes the KEEP gate, port to a scratch `src/runs.rs` patch, verify all library tests + malformed-input parity + Miri (for any changed `unsafe`), and measure full `decode_parallel` and `decode` on `wikidata` and `c00` before deciding on a PR / i9 recipe.
- **Budget:** 1 session, VM only, no i9 queue spend, no `src/` edit unless a KEEP survives.

---

## Round 2 Addendum (before Round 2 timing)

**Round 1 findings (`results/time-*.txt`, `results/callgrind-jcc32-w00.tsv`):**
1. **`Mask16` padding bug caught by `objdump`:** `#[repr(C, align(64))]` on `struct Mask16([u8; 16])` padded every element to **64 bytes** (`STEPS16` = 1,024 B instead of 256 B; `COMP16` = **17,472 B** instead of **4,368 B**!), explaining `+17.8k..+24.1k D1mr` in `M3a`/`M3b`/`M4`.
2. **LLVM stack spills in `M2`/`M3a`/`M3b`/`M4`/`M4b`:** putting `pass1` + `second()` + a second Pass-2 loop + `gtp` in one function spilled `f1` (`vmovdqa 0xc0(%rsp)`) and `spw` (`0x80(%rsp)`) in the fallback loop (`M4b`: `4.09M -> 6.16M Dw`, `6.57M -> 11.13M Dr`!).
3. **`Bcm` explosion confirmed for stretch-based loops (`M2`/`M3a`/`M3b`):** `Bcm` jumped `91.6k -> 304.6k` (`3.33x`) in `M2`/`M3a` and `478.7k` (`5.23x`) in `M3b` — proving stretch-entry/exit branches transfer the unpredictable `s<=16`/`w=1` transition into loop exits. By contrast, word-level `M4`/`M4b` kept `Bcm = 95.4k–95.6k` (+4%) and `M1_word32` kept `Bcm = 101.6k` (+11%).
4. **`M1_word32` result:** even WITH `f.extra` (`+4.3k D1mr`, `+4.3k D1mw`, `+390 DLmw`), `M1_word32` cut `Ir` **-8.9%** (`35.95M -> 32.74M`) and `Bc` **-21.7%** (`4.13M -> 3.24M`), hitting **`0.9891x` (11/15 wins)** on `jcc32` Wikidata and **`0.9942x` (8/15 wins)** on `default` `c00`.

**Round 2 arms (fixed 4 KiB `COMP16`, 256 B `STEPS16`, inline word-header `gt32`/`gt16` with zero `f.extra` Vec!):**
- `A_verbatim`: unchanged `0.5.35` baseline.
- `R1_word32_inline`: Pass 1 unchanged (no `f.extra`); compute `gt32` at the top of each 64-symbol word via 2x32B AVX2 loads; run the zero-`s<33`-check loop on `gt32 == 0` words (75.5% WD / 71.6% `c00`).
- `R2_word32_and_word16_comp`: Pass 1 unchanged; compute both `gt16` and `gt32` from the same 2x32B loads per word; `gt16 == 0` runs 4 KiB `COMP16` (2-lit 1-`vpshufb`); `gt32 == 0` runs `s<33`-free `STEPS`; else standard loop (with fallback loop cleanly structured).
- `R3_word16_comp_4k`: Pass 1 unchanged; inline `gt16 == 0` -> 4 KiB `COMP16`, else standard loop (isolates fixed 4 KiB `COMP16` from `R1_word32`).
- `R4_word32_gtp`: `M1_word32` with `pass1::<2>` kept as direct comparison against `R1_word32_inline`.
- `R5_pair16_stretch_4k`: `M3a` with fixed 4 KiB `COMP16` + 256 B `STEPS16` (checks whether fixing the 4x table bloat overcomes `Bcm = 308k`).
- `R6_word16_comp_only_nospill`: `R3` with the `else` fallback kept `#[inline(never)]`-free and `f1` verified spill-free via `objdump` (and `COMP16` = exact 4,096 B via `-17` base offset!).

**Round 2 predictions (frozen before Round 2 timing):**
- `P2-1`: `R1_word32_inline` eliminates `f.extra`'s `+4.3k D1mr`/`D1mw` and will land **0.95–0.99x** on both corpora in both builds (beats `M1_word32`, likely near/above 0.94 gate).
- `P2-2`: Fixing `COMP16` `17.1 KiB -> 4.3 KiB` will cut `R3`/`R5` `D1mr` back to `~79–83k` and improve `R3` over Round 1's `M4` (`1.125x -> ~0.95–1.03x` depending on `f1` spill).
- `P2-3`: `R2_word32_and_word16_comp` will be the fastest arm overall (**0.91–0.98x**) if `f1` stays in register across the `gt32 == 0` and fallback loops.
- `P2-4`: `R5_pair16_stretch_4k` will stay **> 1.05x** because fixing table size does not fix `Bcm = 308k`.

---

## Round 3 Addendum (before Round 3 timing)

**Round 2 findings (`results/r2-time-*.txt`, `results/r2-callgrind-jcc32-w00.tsv`, `objdump`):**
1. **`Mask16` fix confirmed:** `R3` `D1mr` dropped `-20,235` (`103,024 -> 82,789`), `R5` `D1mr` dropped `-12,311` (`96,701 -> 84,390`), `shl $0x4` / `$0x8` verified in `objdump`, `-0x220` folded directly into `vpshufb` for `COMP16_4K`!
2. **`R0_peel_only` control:** identical Callgrind (`35.95M Ir`, `4.13M Bc`, `91.4k Bcm`), proving `R1`/`R4`'s `-6.9%..-8.9% Ir` and `-21.2%..-21.7% Bc` come from removing `s < 33` per symbol (not loop peeling). In `DEFAULT`, `A_verbatim` ran unusually slow (`83.0 ms` wd / `325.1 ms` c00 vs `R0`'s `65.7 ms` / `228.5 ms`); in clean `JCC32 c00` (`min/max` tight `0.88..1.03`), `A` was `250.2 ms`, `R0` was `260.1 ms` (`1.046x`), `R1` was `262.4 ms` (`1.043x`).
3. **`R2_word32_and_word16_comp` beat `A_verbatim` in ALL FOUR runs:** `0.7919x` (15/15) `DEFAULT wd`, `0.8343x` (9/15) `JCC32 wd`, `0.7300x` (14/15) `DEFAULT c00`, and **`0.9356x` (14/15, `min=0.8837, max=1.0300`) clean `JCC32 c00`** (and `0.908x` vs `R0`!), cutting `vpshufb`s **-15.7%** (`4.65M -> 3.92M` on `w00`) even though `objdump` showed **both `spw` (`0x60(%rsp)`) and `after` (`0x80(%rsp)`) were spilled** in the `COMP16_4K` loop because inline `long!` kept `slack`/`big` live!
4. **`R6`/`R7` (`second_cold`):** hurt (`1.072x` / `1.110x` clean `JCC32 c00`) because System V caller-saved XMM registers forced 16–19 XMM spills across the call boundary.
5. **Granularity census (`mtf_gran`, `wikidata` / `c00`):**
   - **64 B:** `ok16L = 16.21% / 13.82%` (`flip16 = 10.70% / 8.26%`), `ok32L = 80.75% / 73.06%`.
   - **32 B:** `ok16L = 22.95% / 19.55%` (`flip16 = 15.82% / 12.99%`), `ok32L = 87.31% / 81.77%` (single 32B `ymm` load, zero `vpmaxub`!).
   - **16 B:** `ok16L = 34.33% / 29.83%` (`flip16 = 25.81% / 22.37%`), `ok32L = 91.93% / 88.27%` (single 16B `xmm` load!).

**Round 3 arms (`src/r3.rs`, all reusing Pass 1 `pass1::<0>` unchanged + `COMP16_4K`):**
- `A_verbatim`: 0.5.35 reference.
- `R2_64b_r2ref`: exact Round 2 winner (unmodified).
- `S1_64b_cold`: `R2` with `#[cold] #[inline(never)] emit_long_cold` to relieve GPR pressure (`spw`/`after`).
- `S2_64b_v3b`: `S1` using 3-shuffle `V3b` on `s < 33` (cuts `Dr` and Port-5 uops on the 64% `s <= 32` literals not in `all_lt17`).
- `S3_64b_pair_nocheck`: `S1` with `while (w & (w - 1)) != 0` inside `all_lt17` (removes per-pair `if w != 0`).
- `S4_32b_comp_lt33`: 32-byte half-word granularity (`lit` as `*const u32`, 1 `vmovdqu ymm` load), `PAIR_NOCHECK`, `USE_LT33`.
- `S5_32b_v3b`: `S4` with `V3b` on `s < 33`.
- `S6_16b_comp_lt33`: 16-byte quarter-word granularity (`lit` as `*const u16`, 1 `vmovdqu xmm` load), `PAIR_NOCHECK`, `USE_LT33`.
- `S7_32b_comp_only`: 32-byte granularity with `COMP16_4K` only (no separate `all_lt33` lane).
- `S8_16b_comp_only`: 16-byte granularity with `COMP16_4K` only.

**Round 3 predictions (frozen before Round 3 timing):**
- `P3-1`: `S1_64b_cold` eliminates `spw`/`after` spills inside `COMP16_4K` and improves `Dr` and wall time by **1–3%** over `R2_64b_r2ref`.
- `P3-2`: `S4_32b_comp_lt33` raises `COMP16_4K` coverage **16.2% -> 23.0% WD / 13.8% -> 19.6% `c00`** at only `15.8%/13.0%` flips and saves the `vpmaxub`, beating `R2_64b_r2ref` to **~0.88–0.94x** on clean `JCC32`.
- `P3-3`: `S6_16b_comp_lt33` raises `COMP16_4K` coverage to **34.3% / 29.8%**, beating `S4` IF `Bcm` growth stays `< +35%`, else losing to `S4`.
- `P3-4`: `S2`/`S5` (`V3b`) may shave another **0–3%** on Skylake-SP single-Port-5 by dropping `all_lt33` shuffles from 4 to 3.
- **Promotion gate:** if any arm beats BOTH `A_verbatim` and `R2_64b_r2ref` cleanly in both `default` and `jcc32` on both corpora (tight paired 1v1 check), port it to `src/runs.rs` and measure **full `decode` and `decode_parallel`** on `wikidata.bz2` and `c00.bz2` (and `c07.bin`!).

---

## Verdict: STOP (2026-12-23)

See `docs/journal/2026-12-23-mtf-bitmap-gated-pair.md` and `results/r3b-*.{tsv,txt}` / `results/r3b-confirm-jcc32-*.txt`. Zero arms cleared the `0.94` gate or beat `A_verbatim` in clean 20-round `jcc32` timing (`T5_64b_lt33_v3b`: `1.0117x` WD / `1.0312x` `c00`; `T2_64b_pair`: `1.0137x` WD / `1.0160x` `c00`; `R2_64b_r2ref`: `1.0430x` WD / `1.0502x` `c00`). `default`'s apparent `0.706–0.924x` wins were caused by 9 32B-boundary JCC crossings/touches in `default` `arm_a_verbatim` (`276.1 ms` `c00` vs `168.2 ms` in `jcc32`, 0 crossings). No `src/` change.
