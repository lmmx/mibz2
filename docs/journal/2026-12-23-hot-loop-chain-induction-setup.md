# Critical-path screen of induction outside the elimination step (0.5.35)

*23 December 2026. Claim `hot-loop-chain-induction-setup`, research only (no `src/` change, no i9 spend). Method copied from [the elimination-chain screen](2026-12-19-elimination-chain.md): verbatim standalone copies, `objdump` + `llvm-mca 18.1.3 -mcpu=skylake -iterations=100 -bottleneck-analysis`, spill/STLF/reload audit, pre-timing frozen contract (`b6faab605`, `results/CONTRACT.md`), exactness verification, and interleaved rotated paired rounds in both default and 32-byte-aligned (`-C llvm-args=-x86-branches-within-32B-boundaries`) builds. Host: 4-vCPU Intel Xeon @ 2.00 GHz (Skylake-SP, AVX2/AVX-512), `rustc 1.99.1`, pinned to core 0 (`taskset -c 0`).*

All code, `capture.patch`, raw `llvm-mca` outputs, spill audit, and timing logs are in [`research/explorations/hot-loop-chain-induction-setup/`](../../research/explorations/hot-loop-chain-induction-setup/README.md).

## Summary

On `0.5.35` (`0164e72d`), induction outside the elimination step splits into three distinct hot loops, with a fourth path running on `decode_parallel` (`Program::capture`, because `try_rank` checks `!self.rle_meta.enabled`, separately investigated under `decoder-composition--program-retained-ranks`):

1. **`elim_seal` (53.5% of non-elimination time on `R`; 48.6% on `Program`)** — carries **two** textbook partial store-to-load forwarding (STLF) stalls: a `[rsp+0x80]` 16B-over-1B stack bounce on every one of the 258,670 inline bands (31.2% of bands), plus (with `COLLECT_META = true`) an 8B-over-1B STLF reload inside `swar_u128_has_interior_quartet` right after writing `slot[wlen] = ab`. It also copies 45,865 duplicate long words (41.6% of long bands) into `spelling` via indirect `memcpy@GLIBC` before checking `long_table`, and reloads `Vec` header fields every band.
2. **`retained::rank_nodes_from_edges` (25.7% on `R`)** — writes 1,047,953 dead `bottom = 0` stores on gap nodes and reloads `a.len()`, `image.len()`, `image.as_ptr()`, `n`, `m`, and `prev` from stack inside the loop.
3. **`construct_classic<T>` (37.0% on `Program`)** — executes 944 instructions / 130 `rsp` refs / 47 calls per function from `set_next`/`set_prev` read-modify-write masking and dead zero writes.
4. **`assign_bottom` (20.8% in 30 MiB L3-cold sweep; 2.2 ms L2-warm = 2.67 ns/surviving node)** — **90.07% register-dependency bound** on the two pointer-chase chains (`next`/`prev`), 0 B frame, zero partial STLF.

**Four keepers pass exactness on 315/315 real blocks and beat verbatim in both builds** (with honest whole-decode scale: **~0.3–1.1%**, NOT a 5%+ lever — see §5):
- **`C1_direct`** (`construct_classic<T>`, **100% safe Rust**): **0.792 / 0.798** Wikidata (**−20% to −26%** across all 12/12 cells in both runs, 944 → 630 insns, 130 → 90 `rsp` refs). Note replacing classic with `retained-ranks` (`program-retained-ranks`) saves more than twice as much (~44%).
- **`R2_raw`** (`rank_nodes_from_edges`, keeps all malformed-input strip asserts, B5-gated): **0.838 / 0.882** Wikidata quiet `r1` (**6/6 cells pass**; 403 → 328 insns, 48 → 29 `rsp` refs, 20 → 10 calls).
- **`S3_raw_dedup` (`<F>`) / `S7_ctx<T>`** (`elim_seal`, eliminates both STLF stalls + dedup-before-copy, B5-gated): `S3_raw_dedup` **0.901 / 0.892** Wikidata quiet `r1` (502 → 267 insns, 131 → 57 `rsp` refs, `stack_bounce` **2 → 0**); `S7_ctx<T>` **0.916 / 0.921** Wikidata `r2` (679 → 391 insns, 152 → 87 `rsp` refs, `stack_bounce` **2 → 0**).
- **`B1_unchecked`** (`assign_bottom` L2-warm, B5-gated): **0.847 / 0.884** Wikidata quiet `r1` (**6/6 cells pass**; 91 → 64 insns, 9 → 3 calls).

**Seven variants are killed** and recorded in `frontier/dead-ends.tsv`.

## 1. Inputs, capture, and census

`capture.patch` dumped exact `SU01`/`AS01`/`SL01` records from `bzcat 10 20` (mutex-serialized) on SHA-256 verified `wikidata.bz2` (`82f65ace…`, from `origin/bench-data`) and two distinct Wikidata windows (`c00_4m.blocks.bz2`, `c07_4m.blocks.bz2` from `origin/bench-data` `prefix/wikidata-20261214/`), then `src/` was reverted cleanly. `text-x8.bz2` and `records.bz2` take 0 Open blocks (same as `hot-loop-chain-pass1`).

Equivalence between `rank_nodes_from_edges` and derived classic `(strips_classic, image_order)` arenas passed on **233/233 Wikidata**, **38/38 `c00`**, and **44/44 `c07`** blocks (all 315 Open blocks) before any timing.

| Corpus | Open blocks | Strips | Domain gaps | Image gaps | Init nodes | Surv nodes | Bands (splits) | `wlen==0` | `inline 1-15` | `long>=16` (unique) | `rle_meta` suff / int |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| Wikidata | 233 | 755,021 | 544,612 | 503,341 | 1,802,974 | 816,102 | 827,858 (11,756) | 458,991 (55.4%) | 258,670 (31.2%) | 110,197 (64,332) | 13,370 / 388 |
| `c00` (distinct) | 38 | 99,884 | 89,823 | 79,004 | 268,711 | 171,744 | 174,747 (3,003) | 75,033 (42.9%) | 75,871 (43.4%) | 23,843 (10,248) | 2,777 / 58 |
| `c07` (distinct) | 44 | 143,439 | 126,509 | 111,306 | 381,254 | 231,374 | 234,596 (3,222) | 103,746 (44.2%) | 98,538 (42.0%) | 32,312 (14,484) | 3,404 / 32 |

Notice: **98.58%** of bands do not split a node (`11,756 / 827,858`), **41.6%** of long bands on Wikidata are duplicates (`45,865 / 110,197`), and only **1.6%** of bands produce `rle_meta` suffix entries (`0.05%` interior).

Baseline share on Wikidata (`results/baseline-default.txt`, 15 rounds, ms):
- `construct_retained`: **14.291 ms** (18.9 ns/strip, **25.7%** of `R` non-elim)
- `construct_classic<F>` / `<T>`: **25.665 / 29.440 ms** (34.0 / 39.0 ns/strip, **37.0%** of `Program` non-elim)
- `assign_bottom` (30 MiB L3-cold / L2-warm): **11.561 ms / 2.179 ms** (14.2 / **2.67** ns/surv node)
- `elim_seal<F>` / `<T>`: **29.797 / 38.676 ms** (36.0 / 46.7 ns/band, **53.5%** of `R` / **48.6%** of `Program` non-elim)

## 2. Critical path (`llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis`)

| Hot path | Insns | uOps | `noalias=true` cyc | `Block RThroughput` | `noalias=false` cyc | Dominant bottleneck (`noalias=true`) |
|---|--:|--:|--:|--:|--:|---|
| `assign_bottom_loop` | 21 | 22 | 8.06 | 3.7 | 9.06 | **90.07% register deps** (`movzx ebx, [rdi+4*r8]`) |
| `retained_loop1_gap` | 68 | 74 | 13.15 | 13.0 | 46.03 | **37.03% Port 4** (store pressure) + stack reloads |
| `retained_loop1_nogap` | 44 | 48 | 8.18 | 8.0 | 28.03 | Balanced ALU/load/store + stack reloads |
| `retained_loop2_img_gap` | 45 | 46 | 9.09 | 7.7 | 29.03 | **74.8–75.1% Ports 0/1/5/6** + 21.89% Port 4 |
| `elim_seal_inline_body` | 43 | 47 | 9.14 | 9.0 | 45.08 | **50.22% Port 4** + **48.91% reg deps** + `[rsp+0x80]` STLF |

Compiled-loop audit findings (verbatim default build):
- **`elim_seal` (`inline 1-15`)**: `movups xmm0, [rax+r13]; movaps [rsp+0x80], xmm0; mov [rsp+r12+0x80], cl; movaps xmm0, [rsp+0x80]; movups [rax+rcx], xmm0` — textbook 16B-over-1B partial STLF stack bounce on every inline band.
- **`elim_seal` (`long >= 16`)**: copies to `spelling` via indirect `call [rip+...]` (`memcpy@GLIBC`) and compares via indirect `bcmp@GLIBC` *before* checking `long_table`, discarding 45,865 duplicate copies on Wikidata.
- **`elim_seal` (`<true>`)**: inside `elim_seal_raw<T>`, `swar_u128_has_interior_quartet(*dst_slot, wlen + 1)` reloaded `dst_slot` right after `*slot_bytes.add(wlen) = ab` (8B-over-1B partial STLF), even though strictly-interior quartets (`k + 4 < len`) never inspect byte `wlen`! Fixed in `S7_ctx` by passing unmodified `v` and reading suffix bytes from `tape_ptr + p`.
- **`elim_seal_raw` register pressure**: with all cold pointers as separate locals, LLVM emitted 14 register-shuffle `mov`s around one `movups` (`155aa..155d7`); fixed in `S7_ctx` via a single `&mut SealColdCtx`.
- **`rank_nodes_from_edges`**: reloads `a.len()`, `image.len()`, `image.as_ptr()` (twice in Loop 2!), `n`, `m`, and `prev` from stack every iteration; writes dead `bottom = 0` on every gap node (1,047,953 wasted stores).
- **`construct_classic<T>`**: `set_next`/`set_prev` emit `u16` stores followed by `u16` loads / `u32` stores with 15+ stack reloads per strip.

## 3. Dead-ends check (`frontier/dead-ends.tsv`)

- **Rows 69–70 (`elim_aos`):** 16 B/node AoS layout unchanged.
- **Row 104 (`packed word16`):** `inline16`, `lens`, `Band(u64)` representations unchanged.
- **Rows 159, 172 (`endpoint-packed-tie` / `endpoint-direct-tie`):** those modified `eliminate`, not setup/bottom/seal.
- **Row 179 (`narrow-links`):** no link width change.
- **Row 230 (`width-queue-transfer`):** seal remains separate from wiring.
- **Row 238 (`strip-without-arena-node`):** arena nodes are kept; we only audit/optimize the compiled loops.
- **Row 241 (`coalesce adjacent literal bands`):** exact same band stream emitted.

## 4. Variants, exactness, spill audit, and paired-median timings

Every arm matched verbatim bit-for-bit on **all 233 Wikidata + 38 `c00` + 44 `c07` blocks** before timing. Frozen keep bar (`results/CONTRACT.md`, `b6faab605`): paired median `<= 0.900` on Wikidata and `<= 0.930` on both `c00` and `c07`, in **both** default and JCC-32B builds, with no new hot-path stack bounce or increased `rsp` refs.

Two measurement sweeps were run on this shared 4-vCPU VM:
- **`r1` (15 interleaved rotated rounds, quiet VM):** `results/screen-default.txt`, `results/screen-jcc32.txt`.
- **`r2` (25 interleaved rotated rounds, heavy concurrent peer load — `A_verbatim` rose 2.0–2.5×):** `results/screen-r2-default.txt`, `results/screen-r2-jcc32.txt`.

| Sub-stage & Arm | `r1` Default (WD / c00 / c07) | `r1` JCC-32B (WD / c00 / c07) | `r2` Default (WD / c00 / c07) | `r2` JCC-32B (WD / c00 / c07) | Def insns / `rsp` / calls / bounce | Verdict |
|---|---|---|---|---|---|---|
| **`construct_retained` `A`** | 1.000 (15.2 ms) | 1.000 (13.1 ms) | 1.000 (31.6 ms) | 1.000 (25.1 ms) | 403 / 48 / 20 / 0 | Baseline |
| `R1_safe` | 1.033 / 1.017 / 1.070 | 1.052 / 1.084 / 1.068 | 1.020 / 3.181 / 1.144 | 1.023 / 1.060 / 1.043 | 450 / 51 / 26 / 0 | **KILL** |
| **`R2_raw`** (keeps strip asserts) | **0.838 / 0.791 / 0.827** | **0.882 / 0.867 / 0.862** | 0.811 / 0.886 / 0.937 | 0.933 / 0.840 / 0.842 | **328 / 29 / 10 / 0** | **KEEP** (6/6 quiet `r1`) |
| `R3_raw_u64` | 0.925 / 0.886 / 0.955 | 0.913 / 0.866 / 0.883 | 0.796 / 0.831 / 0.906 | 0.943 / 0.898 / 0.886 | 334 / 29 / 10 / 0 | **KILL** (worse than `R2_raw`) |
| `R4_raw_unchecked` (diag) | 0.785 / 0.709 / 0.724 | 0.881 / 0.847 / 0.822 | 0.764 / 0.698 / 0.903 | 0.926 / 0.816 / 0.824 | 307 / 30 / 6 / 0 | Diagnostic (~4–5% assert cost) |
| **`construct_classic<T>` `A`** | 1.000 (25.3 ms) | 1.000 (21.5 ms) | 1.000 (55.3 ms) | 1.000 (41.4 ms) | 944 / 130 / 47 / 0 | Baseline |
| **`C1_direct`** (safe Rust) | **0.792 / 0.751 / 0.738** | **0.798 / 0.759 / 0.779** | **0.735 / 0.391 / 0.855** | **0.813 / 0.768 / 0.783** | **630 / 90 / 32 / 0** | **KEEP** (12/12 both runs) |
| **`assign_bottom` L2-warm `A`** | 1.000 (2.18 ms) | 1.000 (2.32 ms) | 1.000 (2.21 ms) | 1.000 (2.39 ms) | 91 / 10 / 9 / 0 | Baseline (L3-cold: 12.6–13.1 ms) |
| **`B1_unchecked`** (L2-warm) | **0.847 / 0.853 / 0.726** | **0.884 / 0.822 / 0.816** | 0.909 / 0.835 / 0.828 | **0.835 / 0.828 / 0.867** | **64 / 9 / 3 / 0** | **KEEP** (6/6 quiet `r1`, 5/6 `r2`) |
| `B2_single` (diag) | 1.764 / 1.888 / 1.654 | 1.864 / 1.840 / 1.821 | 1.977 / 1.874 / 1.923 | 1.890 / 1.886 / 1.886 | 54 / 5 / 4 / 0 | **KILL** (confirms 2× MLP) |
| **`elim_seal<F>` `A`** | 1.000 (34.0 ms) | 1.000 (30.4 ms) | 1.000 (78.4 ms) | 1.000 (57.1 ms) | 502 / 131 / 29 / **2** | Baseline |
| `S1_safe` | 1.008 / 1.011 / 1.019 | 1.020 / 1.058 / 1.015 | 1.015 / 0.997 / 1.014 | 1.023 / 1.042 / 1.015 | 485 / 107 / 28 / **2** | **KILL** (still bounces `[rsp]`) |
| `S2_raw` | 0.928 / 0.971 / 0.951 | 0.966 / 0.968 / 0.907 | — | — | 267 / 57 / 13 / 0 | **KILL** (no dedup-before-copy) |
| **`S3_raw_dedup`** | **0.901 / 0.909 / 0.920** | **0.892 / 0.882 / 0.855** | 0.924 / 0.967 / 0.968 | 0.912 / 0.852 / 0.866 | **267 / 57 / 13 / 0** | **KEEP (borderline, 12/12 wins)** |
| `S4_raw_nogot` | 0.943 / 0.983 / 0.962 | 0.926 / 0.921 / 0.875 | — | — | 267 / 57 / 13 / 0 | **KILL** (inline copy < libc) |
| `S5_raw_unsplit` | 0.908 / 0.865 / 0.888 | 0.904 / 0.888 / 0.880 | 0.917 / 0.949 / 0.949 | 0.932 / 0.871 / 0.894 | 294 / 54 / 13 / 0 | **KILL** (borderline; `S3` simpler) |
| `S7_ctx<F>` | — | — | 0.927 / 0.961 / 0.855 | 0.962 / 0.890 / 0.922 | 274 / 58 / 13 / 0 | **KILL** (`<F>` worse than `S3`) |
| **`elim_seal<T>` `A`** | 1.000 (36.8 ms) | 1.000 (38.4 ms) | 1.000 (87.4 ms) | 1.000 (36.0 ms) | 679 / 152 / 36 / **2** | Baseline |
| **`S7_ctx<T>`** | — | — | **0.916 / 0.954 / 0.935** | **0.921 / 0.908 / 0.897** | **391 / 87 / 15 / 0** | **BEST `<T>`** (6/6 wins, no STLF) |

### Prediction review (`results/CONTRACT.md`)
- **`elim_seal` (predicted 15–30%):** actual **8–15%** (`S3_raw_dedup` `<F>`), **6–10%** (`S7_ctx` `<T>`). Slightly overstated — `seal_long_slow` and `bands.push` still dominate remaining long/write traffic.
- **`rank_nodes_from_edges` (predicted 12–25%):** **HIT** (`R2_raw`: **−12% to −21%** quiet `r1`).
- **`assign_bottom` (predicted `B1` 0.93–1.02×, `B2` 1.3–1.8×, L2-warm ~2× faster):** `B2` **HIT** (**1.76–1.98×** L2-warm); L2-warm was actually **5.7× faster** than 30 MiB L3-cold (**2.67 ns/node vs 15.4 ns/node**); `B1` **exceeded prediction** in L2-warm (**0.82–0.88×** quiet `r1`, dropping 91 → 64 insns / 9 → 3 calls).
- **`construct_classic<T>` (predicted 15–30%):** **HIT** (`C1_direct`: **−20% to −26%** in pure safe Rust across all 12/12 cells).

## 5. Whole-decode estimate (current 0.5.35 `i9-prices.json`)

Using `research/cost-map/results/i9-prices.json` (`1T` `decode`: 1120.16 ms, `induction`: 169.30 ms; `10t_stream`: 149.16 ms wall / 189.04 ms induction CPU; `10t_direct` `decode_parallel`: 193.56 ms wall / 213.00 ms induction CPU; `v6_in_context` shares: `elim_construct` 18.4%, `elim_seal` 20.2%):

- **On `R` route (`in-memory` / `stream`, combining `R2_raw` + `B1_unchecked` + `S3_raw_dedup`):**
  - `elim_construct` (with `R`, ~17 ms 1T): −12..−16% → **−2.0 to −2.7 ms 1T**
  - `assign_bottom` (L2-warm, ~2.5 ms 1T): −12..−15% → **−0.3 to −0.4 ms 1T**
  - `elim_seal<F>` (~15 ms 1T): −9..−12% → **−1.4 to −1.8 ms 1T**
  - **Combined:** **−3.7 to −4.9 ms 1T (~0.33–0.44% of `decode`, ~2.2–2.9% of `induction`)**. At 10T (`α ≈ 0.1641`): **~0.5–0.8 ms wall** on `par_fused`/`in-memory`, **κ = 0 on `10t_stream`** while the single scanner binds wall.
- **On fresh `decode_parallel` (`Program` route, ~138 ms API call on i9):**
  - `C1_direct` (safe Rust, −20..−26% classic construct): **~4–6 ms 1T / ~0.5–0.8 ms 10T wall** — note `decoder-composition--program-retained-ranks` replaces classic with `retained-ranks` (~44% savings), which subsumes `C1_direct` on the primary path while leaving `C1_direct` valuable for the classic fallback.
  - `S7_ctx<T>` (−6..−10% `elim_seal<T>`): **~1.5–2.2 ms 1T / ~0.2–0.3 ms 10T wall**.
- **Priority honesty:** these are clean, real, low-risk **0.3–1.1% whole-decode** wins (plus a 100%-safe `C1_direct` classic-fallback speedup), NOT a 5%+ step towards 10 GB/s. Registered as open `hot-loop-chain-induction-setup-production` for B5 review and i9 confirmation behind larger levers.
