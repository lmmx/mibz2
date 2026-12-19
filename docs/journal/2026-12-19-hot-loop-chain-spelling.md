# Shortening the critical path in Open's spelling hot loops (`Program::spell` and `out_tail_tour`)

*19 December 2026. Claim `hot-loop-chain-spelling` (hot-loop critical-path swarm). Hands-on
speedup screen on a standalone copied-kernel harness (`233` Open blocks of Wikidata, `115,382`
pages, `26,567,581` codes, `209.69 MB` decoded; `text_x4` verified `0` Open blocks under
`OpenCells::cap` and byte-exact at `31,750,700 B`). Harness, verbatim copies, all 13 variants,
spill audit and raw `llvm-mca` / timing outputs are in
`research/explorations/hot-loop-chain-spelling/` on branch `research/hot-loop-chain-spelling`.
Measured on a 4-vCPU Intel Xeon @ 2.00 GHz (Skylake-SP, family 6 model 85), `rustc 1.99.1`,
`llvm-mca 18.1.3` (`-mcpu=skylake`).*

In the 17 December i9 profile (`docs/journal/2026-12-18-performance-interface-and-ideation.md`),
spelling and evacuation account for **17% of single-thread decode time** (`1.97 Ir/output byte`
on block 85, `~20 Ir` per pair of inline codes, `~75 Ir` per long-word exit, `19,145` Callgrind
mispredicts in `#3696`). Production has two spelling hot loops:

- **Track P (`Program::spell`, `src/open/out_tail_tour/program.rs`):** the deferred-tour speller
  used by `decode_parallel` (`932/932` Open blocks on Wikidata x4).
- **Track T (`spell_direct_no_settle` + `spell_codes_until_long` + `evacuate_to_edges_u16` +
  `spell_evac_u16_no_settle`, `src/open/out_tail_tour.rs`):** the in-place out-tail tour speller
  and evacuation path used by single-thread `decode` / `StreamDecoder`.

Disassembling both compiled hot loops and running `llvm-mca` reveals why `Program::spell` (`P0`)
loses to the simpler 2x scalar lookup in `out_tail_tour` (`T0`) despite vectorising literal
packing, and why `T0` itself leaves `12–15%` on the table. A single unified, spill-minimal 2x
in-loop `LONG` kernel with AVX2 32B/64B `LONG` copying (`P6` / `T5`, with portable SSE2 fallback
`P7`) cuts step wall time by **18.6% default / 14.3% 32B-aligned** against verbatim `Program::spell`
(`P0`) and **14.5% default / 11.7% 32B-aligned** against verbatim `out_tail_tour` (`T0`), across
15/15 interleaved rotated rounds, while shrinking stack frames by `53–63%` and remaining 100%
byte-exact on all 233 Open Wikidata blocks.

## 1. Census and critical path (`llvm-mca` and real assembly)

### Real-block census (233 Open Wikidata blocks)

- **Pages and codes:** `115,382` pages, `26,567,581` codes, `209,691,304` output bytes in
  `Program` (`209,697,662` pre-RLE1 bytes in `Tour`), `7.89 B/code`.
- **Code mix:** `21,668,071` literals (`81.56%`), `3,191,459` inline non-literals (`12.01%`),
  `1,708,051` `LONG` words (`6.43%`, mean `99.8 B`, **81.29% of all output bytes**).
- **`Program::spell` 16-code groups (`1,650,022` groups):** `29.31%` all-literal; non-literal
  counts per group are spread almost uniformly over `1..8` (`1:11.0%`, `2:11.0%`, `3:10.9%`,
  `4:10.5%`, `5:8.2%`, `6:6.1%`, `7:4.5%`, `8:3.2%`). Of `6,214,535` 16-byte copies from the
  stack array `low[prev..prev+16]`, **`4,564,513` (`73.45%`) have `prev > 0`**.
- **`Tour::spell` pairs and evacuation:** `11,835,664` both-short pairs (`89.14%`), `1,442,575`
  pairs with at least one `LONG` (`10.86%`). All `233/233` blocks evacuate (`8,139,476` codes =
  `30.64%` of codes spelled post-evacuation).
- **`text_x4` (`31,750,700` decoded bytes):** `0` Open blocks under shipped `OpenCells::cap`
  (all blocks route to `Cells`, verified byte-exact).

### `llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis`

| Straight-line hot path | Exec share | Insns | uOps | RThroughput (cyc) | `-noalias=true` cyc/iter (IPC) | `-noalias=false` cyc/iter (IPC) | Bottleneck (`-noalias=true` / `-noalias=false`) |
|---|--:|--:|--:|--:|--:|--:|---|
| `P0` all-lit group (`16` codes) | `29.3%` of groups | 35 | 40 | 6.7 | 7.15 (4.90) | 30.09 (1.16) | Balanced / `low`+`codes` stack round-trip (`81.3%` data, `45.4%` mem) |
| `P0` non-lit inline step (`while mask != 0`) | `3.19M` steps | 25 | 28 | 4.7 | 6.15 (4.07) | 20.04 (1.25) | `tzcnt`+`blsr` reg chain (`64.4%` data) / + stack STLF (`67.4%` mem) |
| `T0` pair short (`2` codes) | `89.14%` of pairs | 20 | 22 | 3.7 | 4.14 (4.83) | 21.03 (0.95) | Balanced (`1.85` cyc/code) / store-alias conservative (`63.9%` mem) |
| `T0` `copy_long_slice` SSE2 loop (`32 B`) | `81.3%` of bytes | 8 | 10 | 2.0 | 2.11 (3.79) | 8.03 (1.00) | `16 B/cyc` (`68.3%` resource pressure, Port 2/3/4) |
| `T5`/`P6` pair short (`2` codes) | `89.14%` of pairs | 20 | 22 | 3.7 | 4.17 (4.80) | 21.10 (0.95) | Balanced, **zero `rsp` refs**, no redundant `r12+r13` address calc |
| `T5`/`P6` `copy_long_avx2` loop (`64 B`) | `81.3%` of bytes | 8 | 10 | 2.0 | 2.11 (3.79) | 9.03 (0.89) | **`32 B/cyc` (2x `T0`'s SSE2 copy)**, `43.1%` resource pressure |

### Assembly audit: spills, partial STLF, and reloaded state

1. **Track P (`p0_spell_page`: `303` insns, `120 B` frame, `41` `rsp` refs, `14` calls):**
   - **4.56M misaligned partial STLF stalls (`~12–15` cycles each):** `movdqa [rsp+0x30], xmm0`
     stores `low[0..16]`; `while mask != 0` and the tail immediately execute `movdqu xmm0,
     [rsp+rcx+0x30]`. For `rcx = prev > 0` (`73.45%` of `low` copies), the 16-byte load straddles
     the younger 16-byte store at `[rsp+0x30]` and `[rsp+0x40]`, failing Skylake STLF.
   - **3.30M redundant 16-byte stack stores + STLF on `codes[0..16]`:** `movdqa [rsp+0x50], xmm0;
     movdqa [rsp+0x60], xmm1` spills `page[pos..pos+32]` onto the stack every group and reloads
     `movzx eax, WORD PTR [rsp+r12*2+0x50]` instead of reading clean L1d `page`.
   - **Unpredictable `while mask != 0` trip count + `6`-cycle `tzcnt`/`blsr` serial chain:**
     `lea eax, [rbx-1]; and eax, ebx; mov ebx, eax` (`2` cyc) -> `tzcnt r12d, ebx` (`3` cyc) ->
     `lea rcx, [r12+1]` (`1` cyc), plus a nearly uniform `1..8` trip count that mispredicts the
     loop exit on most non-empty groups (`~1.17M` groups).
   - **In-loop `memcpy@PLT` (`1.71M` calls) + `10+` bounds checks per non-literal:** clobbers
     `r8`, `r9`, and all `xmm` registers, forcing reloads of `page.as_ptr()` (`[rsp+0xb0]`),
     `dst.as_mut_ptr()` (`[rsp+0xc0]`), `dst.len()` (`[rsp+0xc8]`), and both `.rodata` XMM mask
     constants on every group / `LONG` word, plus `pos` spills (`[rsp+0x28]`, `[rsp+0x10]`).

2. **Track T (`t0_spell_direct_no_settle`: `580` insns, `152 B` frame, `128` `rsp` refs, `20` calls):**
   - **`ChunkHit::Long` exit/re-entry tax (`1.44M` times):** every `LONG` pair exits the inlined
     `spell_codes_until_long` via pointer-diff + shift (`add r12, 0x200; shr r12, 1`), reloads
     `cnt` (`[rsp]`), bounds-checks `slots[w]` and `long_word`, subtracts/re-adds `out_ptr`
     (`r8`), clobbers `slots`/`widths` (`rbx`/`rbp`) in `copy_long_slice` and reloads them from
     `[rsp+0xd8]`/`[rsp+0xe8]` plus `p_base` from `[rsp+0x60]`, and recomputes `pair_end`.
   - **Dead `len < 16` `memcpy@PLT` branch inside `copy_long_slice`:** `LONG` words are always
     `> 16 B`, yet the inlined `else { dst.copy_from_slice(src); }` emits a `call memcpy@PLT`
     that forces LLVM to spill `r8`, `r10`, `r11`, `rdx`, `rsi` across the outer loop.
   - **SSE2 16B copy on `81.29%` of output bytes:** `copy_long_slice` runs at `16 B/cyc` (32B
     loop of two 16B `movups`) instead of AVX2's `32 B/cyc` (64B loop of two 32B `vmovups`).
   - **Inner pair loop:** clean (`0` `rsp` refs), `20` insns, `3.7` cyc RThroughput, but carries
     3 redundant loop-end instructions (`lea rcx, [r12+r13]; add rcx, 4; cmp rcx, rax`).

## 2. Dead-ends check (`frontier/dead-ends.tsv`)

- **Row 177 (`deferred-tour-writer-cost`):** Killed `Program::spell` rewrites `A` (safe 2x),
  `B` (`spell_codes_until_long` with `ChunkHit::Long` exit/re-entry + SSE2 `copy_long_slice`),
  `C` (8 KiB L1 tile), `D` (NT stores), and `R` (SSE2 pack+mask with `if i > prev` adding ~10M
  branch mispredicts). **What is new here:** we never add `if i > prev`; `P3`–`P5` fix `low` STLF
  in-register via `pshufb` without changing control flow; and `P6`/`P7` eliminate `ChunkHit::Long`
  exit/re-entry completely with in-loop single-block `LONG` handling + AVX2 32B/64B copying,
  beating 32B-aligned `P0` by `14.3%` (where row 177's arm B lost by `1.5%`).
- **Row 188 (`zero-outq-transfer`):** Killed replacing `Program::spell`'s `memcpy@PLT` with SSE2
  16B `copy_long_slice` alone (`arm_l`, `+0.78%/+1.08%` Ir) and `SelfDesc16` (`arm_ls`). **What is
  new here:** `P6`/`T5` use AVX2 32B/64B `vmovups` (matching GLIBC AVX2 `memcpy` throughput with
  zero PLT call clobbers) combined with removing the `while mask != 0` loop and `ChunkHit::Long`
  re-entry.
- **Row 185 (`#3696`, `S1`/`S2`/`S3`):** Paper-screened `S1` (in-loop `LONG` in `out_tail_tour`)
  without compiling/measuring it; `S3` (literal-pair branch) is dead on row 34/177 and skipped.

## 3. Concrete variants, exactness, and paired-median measurements

**Frozen contract (before timing):** every variant must be 100% byte-exact against verbatim `P0`
(Track P) or `T0` (Track T) on all `233` Open Wikidata blocks (`209,691,304` B / `209,697,662` B).
Timed over `15` interleaved, rotated rounds in both default and 32B-aligned
(`-C llvm-args=-x86-branches-within-32B-boundaries`) release builds. **Keep rule:** paired median
`<= 0.92` (`>= 8%` speedup) vs verbatim in **both** builds and clean spill audit; otherwise **KILL**.

### Track P (`Program::spell`, 15 interleaved rotated rounds, 233 Open Wikidata blocks)

| Arm | Mechanism | Default ms (GB/s) | Default paired vs P0 (min–max) | 32B ms (GB/s) | 32B paired vs P0 (min–max) | Spills: insns / frame / `rsp` / calls (def) | Verdict |
|---|---|--:|--:|--:|--:|---|---|
| **P0** | Verbatim `Program::spell` (safe) | 98.45 (2.13) | 1.0000 | 86.97 (2.41) | 1.0000 | 303 / 120 B / 41 / 14 | Baseline |
| **P1** | Safe `u128` shift `low` + no `codes` spill + cold `LONG` | 127.65 (1.64) | 1.2974 (1.238–1.306) | 118.51 (1.77) | 1.3631 (1.355–1.383) | 493 / 136 B / 83 / 15 | **KILL** (scalarised pack) |
| **P2** | B5-unsafe `P1` (hoisted bounds, raw ptrs) | 105.02 (2.00) | 1.0668 (1.025–1.090) | 103.16 (2.03) | 1.1884 (1.180–1.228) | 340 / 72 B / 46 / 8 | **KILL** (GPR `u128` slower) |
| **P3** | SSSE3 `pshufb` XMM `low` + no `codes` + cold `memcpy` | 88.41 (2.37) | 0.8995 (0.860–0.943) | 83.40 (2.51) | 0.9595 (0.953–0.984) | 261 / 88 B / 36 / 8 | **KILL** (fails `<= 0.92` 32B) |
| **P4** | AVX2 pack+mask + `pshufb` + inline AVX2 32B `LONG` | 88.90 (2.36) | 0.9040 (0.862–0.954) | 83.75 (2.50) | 0.9657 (0.955–0.987) | 314 / 104 B / 44 / 8 | **KILL** (fails `<= 0.92` 32B) |
| **P5** | SSSE3 `pshufb` + inline SSE2 32B/16B `LONG` | 88.56 (2.37) | 0.9002 (0.877–0.922) | 82.86 (2.53) | 0.9524 (0.944–0.962) | 282 / 104 B / 38 / 8 | **KILL** (fails `<= 0.92` 32B) |
| **P6** | **2x in-loop `LONG` + inline AVX2 32B/64B `LONG`** | **80.10 (2.62)** | **0.8139 (0.777–0.851)** | **74.52 (2.81)** | **0.8570 (0.838–0.866)** | **252 / 56 B / 37 / 8** | **KEEP** (primary) |
| **P7** | **2x in-loop `LONG` + inline SSE2 32B/16B `LONG`** | **82.07 (2.55)** | **0.8313 (0.813–0.843)** | **76.41 (2.74)** | **0.8776 (0.874–0.937)** | **233 / 56 B / 34 / 8** | **KEEP** (portable fallback) |

### Track T (`out_tail_tour` + `evacuate_to_edges_u16`, 15 interleaved rotated rounds, 233 Open Wikidata blocks)

| Arm | Mechanism | Default ms (GB/s) | Default paired vs T0 (min–max) | 32B ms (GB/s) | 32B paired vs T0 (min–max) | Spills: insns / frame / `rsp` / calls (def) | Verdict |
|---|---|--:|--:|--:|--:|---|---|
| **T0** | Verbatim `spell_direct_no_settle` + `evac` | 92.61 (2.26) | 1.0000 | 84.99 (2.47) | 1.0000 | 580 / 152 B / 128 / 20 | Baseline |
| **T1** | In-loop `LONG` (2x, inlined, SSE2, cold `<16 B`) | 82.31 (2.55) | 0.8892 (0.839–0.903) | 79.13 (2.65) | 0.9336 (0.901–0.950) | 515 / 152 B / 105 / 12 | **KILL** (fails `<= 0.92` 32B) |
| **T2** | 4x-unrolled `T1` (`(l0\|l1\|l2\|l3) & 0x80`) | 98.16 (2.14) | 1.0503 (0.995–1.073) | 88.32 (2.37) | 1.0432 (1.006–1.061) | 662 / 168 B / 142 / 14 | **KILL** (spills & bloat) |
| **T3** | SSSE3 16-code `pshufb` + `evac` | 88.47 (2.37) | 0.9514 (0.905–1.097) | 81.38 (2.58) | 0.9600 (0.928–0.975) | 225 / 88 B / 62 / 10 | **KILL** (mask-loop mispredicts) |
| **T4** | AVX2 16-code `pshufb` + inline AVX2 `LONG` | 88.65 (2.37) | 0.9580 (0.891–1.049) | 84.12 (2.49) | 0.9855 (0.956–1.017) | 490 / 152 B / 96 / 11 | **KILL** (mask-loop mispredicts) |
| **T5** | **Outlined single-`LONG` 2x + AVX2 32B/64B `LONG`** | **79.16 (2.65)** | **0.8550 (0.811–0.866)** | **75.08 (2.79)** | **0.8831 (0.856–0.905)** | **235 / 56 B / 24 / 2** | **KEEP** (primary) |
| **T6** | Outlined single-`LONG` 2x + SSE2 32B/16B `LONG` | 89.20 (2.35) | 0.9552 (0.905–0.970) | 80.03 (2.62) | 0.9427 (0.911–0.998) | 219 / 56 B / 26 / 2 | **KILL** (fails `<= 0.92` both) |

### Why each arm landed where it did

- **Removing `low` STLF + `codes` spill alone (`P3`–`P5`)** recovers **`~4–5%`** in 32B-aligned
  and **`~10%`** in default (neutralising `P0`'s JCC-32B trap), but stays pinned near `83 ms` by
  the unpredictable `while mask != 0` trip count (`1..8` uniform) and the `6`-cycle `tzcnt`/`blsr`
  chain.
- **Removing `ChunkHit::Long` exit/re-entry + dead `memcpy` spills (`T1`, `T6`, `P7`)** cuts
  `t0_spell_direct_no_settle`'s `152 B` frame / `128` `rsp` refs / `20` calls down to `56 B` /
  `24` `rsp` refs / `2` cold calls in the outlined leaf, winning `5.7–6.6%` (32B) with SSE2 and
  `12.2%` (32B) / `16.9%` (default) in `P7` vs `P0`.
- **Adding AVX2 32B/64B inline `LONG` copying (`P6`, `T5`)** doubles `LONG` copy throughput
  (`16 -> 32 B/cyc` on `81.29%` of output bytes) with zero PLT register clobbers, landing
  **`74.52 ms` (`2.81 GB/s`, `-14.3%` 32B / `-18.6%` default)** in Track P and
  **`75.08 ms` (`2.79 GB/s`, `-11.7%` 32B / `-14.5%` default)** in Track T.
- **Unrolling 4x (`T2`)** regresses `+4.3% / +5.0%` because `4` codes/iter doubles the probability
  of hitting a `LONG` word (`~23%` of quads vs `10.86%` of pairs) and inflates the frame to
  `168 B` / `142` `rsp` refs.

## 4. Whole-decode effect estimate

- From the 17 December i9 profile (`docs/journal/2026-12-18-performance-interface-and-ideation.md`),
  spelling and evacuation take **17% of single-thread i9 decode time** on Wikidata.
- A **11.7–14.5% reduction (`T5`)** on that 17% share projects **`~2.0–2.5%` whole-decode speedup**
  at `1T` on `wikidata.bz2`.
- In parallel whole-output decode (`decode_parallel` / `Program::emit` at `6T–10T`), `Program::spell`
  carries a larger share of the consumer-side work (and `P6` cuts it by **14.3–18.6%** with zero
  `Program` memory overhead and zero JCC-32B alignment sensitivity), projecting **`~2.0–3.2%`
  whole-decode speedup** where spelling is on the critical path (`1T` and `6T–10T`), well above
  the i9 `1T` noise floor (`~1.0%`) and unified under a single `~235`-instruction leaf function
  shared by both `out_tail_tour` and `Program::spell`.

## 5. i9 confirmation test

Registered as open production-port claim `hot-loop-chain-spelling-production`:

1. **Prototype:** Port the unified `P6`/`T5` leaf (`spell_page_2x_avx2`, runtime-dispatched on
   `k.avx2` with portable `P7`/`T6` `spell_page_2x_sse2` fallback; B5-verified `unsafe` with
   explicit precondition proof that `w < widths.len() == slots.len()`, `end <= dst.len()`, and
   non-`LONG` widths `<= INLINE`) into both `src/open/out_tail_tour.rs` (replacing
   `spell_codes_until_long` + `ChunkHit::Long` re-entry in `spell_direct_settle`,
   `spell_direct_no_settle`, `spell_evac_u16_settle`, `spell_evac_u16_no_settle`) and
   `src/open/out_tail_tour/program.rs` (replacing `Program::spell`, passing `k.avx2` from
   `Program::emit`). Guard with Miri (on the portable path), `cargo test --release`, malformed
   parity, and `431/431` Wikidata + `text_x4` byte-exactness against `libbzip2` SHA-256.
2. **Builds:** Two distinct release binaries (`base` at `master`, `cand` with unified `P6`/`T5`),
   compiled in both default and `-C llvm-args=-x86-branches-within-32B-boundaries` (JCC-32B)
   configurations.
3. **Cells and protocol (`examples/ab.rs`):**
   - Primary corpus: `wikidata.bz2` (Wikidata x4, `431` blocks, `209.7 MB`) at `1T` (pinned),
     `6T` (pinned), and `10T` (unpinned), `16` order-balanced paired rounds per cell, `--settle 0`
     (busy-process check active).
   - Guard corpus: `text.bz2` at `1T` and `10T` (`12` paired rounds) to confirm zero regression on
     non-Open / `Cells` blocks.
   - Hardware counters (`perf stat`): record `cycles`, `instructions`, `ld_blocks.store_forward`,
     `branch-misses`, and `L1-dcache-load-misses` at `1T` and `10T` to confirm `branch-misses` and
     `ld_blocks.store_forward` drop alongside wall time.
4. **Decision rule:**
   - **Confirm** if `cand/base` paired median wall time is `<= 0.985` (`>= 1.5%` whole-decode gain)
     at `wikidata/1T` or `wikidata/10T` in **both** default and JCC-32B builds, `<= 1.005` on all
     other `wikidata` (`1T`/`6T`/`10T`) and `text` guard cells, with 100% SHA-256 parity and zero
     RSS increase.
   - **Stop** if neither `wikidata/1T` nor `wikidata/10T` clears `0.988` in both builds, or if any
     guard cell exceeds `1.005`.
