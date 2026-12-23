# Shortening the critical path in Open's Narrow elimination step

*19 December 2026. Hands-on speedup screen on `#3696`'s copied-kernel harness (`233` Open blocks of
Wikidata x4, `2,668,970` elimination steps). Variants, harness, spill audit and raw `llvm-mca` /
timing outputs are on branch `research/elimination-chain` (`d06cfb99a`,
`research/explorations/elimination-chain/`). Measured on a 4-vCPU Intel Xeon @ 2.00 GHz
(Skylake-SP, family 6 model 85, 32 KiB L1d / 1 MiB L2 per core), `rustc 1.99.1`, `llvm-mca 18.1.3`
(`-mcpu=skylake`).*

In `#3696` (`docs/journal/2026-12-18-instruction-count-ideation-round3.md`), removing bounds checks
from `FlatSliceElim::<Narrow>::eliminate::<false>` cut instructions by 35.6% (136.1 -> 87.7 Ir/step)
without moving wall time on that VM (`0.999` / `0.994` vs the verbatim copy). Disassembling the
compiled hot loop and running `llvm-mca` on the real instructions shows why: the loop is pinned by
four interacting microarchitectural bottlenecks on its loop-carried state, not by instruction count
alone. Breaking those chains cuts step time by **29–31% against the verbatim copy** (and **18–20%
against the unchecked `#3696` baseline**) across both default and 32-byte-aligned builds, while
remaining exact on all 233 Open Wikidata blocks.

## 1. The critical path (`llvm-mca` and real assembly)

Across the 233 Open Wikidata blocks, the node arena holds a median of `7,996` nodes (`124.9 KiB` at
`16 B/node`, range `22.3–200.6 KiB`, L2-resident) and the word tape spans a median of `558.9 KiB`
(L2-resident). On this Skylake-SP core, the verbatim copy (`A`) runs at `22.18 ns/step` (`~44.4`
cycles/step) in the default build and `20.07 ns/step` (`~40.1` cycles/step) in the 32B-aligned
build; the unchecked copy (`B`) runs at `18.84 ns/step` (`~37.7` cycles/step) and `17.91 ns/step`
(`~35.8` cycles/step).

Extracting the straight-line Type 0 strict hot path (`aw < bw`, 39.3% of steps, non-empty inline
words) and equal-width path (`aw == bw`, 37.0% of steps) from `b::Elim::eliminate` and running
`llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis` exposes two layers of bottleneck:

1. **Store-port saturation (Port 4) from stack spills (`llvm-mca`, `-noalias=true`):**
   - Type 0 strict (`85` instructions, `90` uOps): `Block RThroughput = 17.0` cycles/iteration,
     `SKLPort4` pressure `54.06%`. Equal-width (`96` instructions, `101` uOps):
     `Block RThroughput = 20.0` cycles/iteration, `SKLPort4` pressure `71.64%`.
   - Because `FlatSlice::put`'s cold `memmove` path is inlined inside the loop, LLVM spills `w`,
     `rsi`, `tape.v`, `tape.stop`, `tape.limit`, `next_stop`, and even `xmm0` (`movaps [rsp+0x80],
     xmm0`) across every iteration (`54` static `rsp` references in `B`, `89` in `A`), pushing the
     hot path to `17–20` stores/iteration on Skylake's single Port 4 store-data port.

2. **Loop-carried memory and pointer-chase chains (`-noalias=false` and assembly audit):**
   - **16-bit/32-bit partial store-to-load forwarding (STLF) stall (`~12–15` cycles):**
     In both `A` and `B`, `set_next(px, 0, 0)` compiles to a **16-bit store**
     (`mov WORD PTR [rbp+rsi+2], 0`) to the upper half of `px`'s side-0 link word, while `prev(x, 0)`
     compiles to a **32-bit load** (`mov edx, DWORD PTR [rbp+rsi*4+0]`) of bytes `+0..+4`. On the
     very next strict iteration, `x` *is* `px`, so the 32-bit load overlaps the younger 16-bit store
     still in the store buffer, failing Skylake STLF and stalling until the store drains. The exact
     same hazard occurs inside every equal-width step (`37.0%` of steps): `insert(y, x, 0)` writes
     `mov WORD PTR [rbp+r8*4+2], r12w` and `cut(y, 0)` immediately loads
     `mov ecx, DWORD PTR [rbp+r8*4+0]`.
   - **Sentinel tail-pointer round-trip (`~11` cycles L1 / `~18` cycles L2):**
     Each iteration writes the new tail to `[rbp+0]` or `[rbp+4]` (`mov WORD PTR [rbp], dx`) and the
     next iteration immediately reloads it (`movzx r12d, WORD PTR [rbp]`, `5` cyc STLF), shifts it
     (`lea`/`shl`, `1` cyc), and chases `prev(x, 0)` (`5` cyc L1 / `12–14` cyc L2) to produce the
     next tail. Moreover, `tape.put` executes *before* `pop_tail`, delaying the sentinel write behind
     all of `put`'s branches and stack spills.
   - **Surviving-tail width round-trip (`~6` cycles STLF):**
     Across a strict run (`47%` of strict steps sit in runs of `>= 5`), the wider node (`y` in Type
     0, `x` in Type 1) writes `set_width(y, bw - w)` (`mov [rbp+r8*4+8], r13d`) and reloads it on
     the next step (`mov r13d, [rbp+rax+8]`, `5` cyc STLF + `1` cyc `sub`), feeding the next step's
     `cmp aw, bw` branch.

## 2. Dead-ends check (`frontier/dead-ends.tsv`)

Before writing code, every candidate mechanism was checked against `frontier/dead-ends.tsv`:

- **Row 185 (`#3696`):** Zorich batching (`Z`, slower from re-walk/exit mispredicts) and branchless
  type/equality/empty-word selection (`L`, slower because control dependence becomes data
  dependence on link writes) are dead and skipped. Arm `T` carried `(x, y)` in registers while
  keeping sentinel writes, width/word reloads, 32-bit `prev()` loads, and `54` stack refs.
- **Row 70 (`elim_aos` layouts):** `16 B/node` AoS is already the shipped `Narrow` arena layout; no
  layout change or extra memory traffic is introduced.
- **Row 122 (`a6b-overlay-dict`):** Register-cached elimination won `1.5%` wall on i9 (stopped for
  failing the C6 threshold, not because register caching regressed).
- **Rows 158, 159, 172 (`endpoint-direct-tie` / `endpoint-packed-tie`):** Safe-Rust tie rewrites
  regressed codegen/stores in the full constructor; here direct equal-width replacement is tested
  only inside a spill-free 16-bit-link kernel where it specifically removes the `insert -> cut`
  partial STLF hazard on `y`.

## 3. Concrete variants and measurements

Every variant was verified exact against verbatim `A` on all 233 Open Wikidata blocks (`2,668,970`
steps, identical final side-0 and side-1 live lists, identical node widths and words for every node,
and byte-identical tape output) before timing. Timings are paired medians over `15` interleaved,
rotated rounds across all 233 blocks, in both the default release build and the 32-byte-aligned build
(`-C llvm-args=-x86-branches-within-32B-boundaries`).

- **V1a (16-bit link loads only):** Replaces `prev`/`next` with true 16-bit loads (`*const u16`) on
  top of `B`, isolating the partial STLF stall.
- **V1 (V1a + outlined cold `put_slow`):** Adds a `#[cold] #[inline(never)]` `put_slow` for words
  `> 16 B`, escapes, or tape-limit failure, keeping `tape` local so `memmove` leaves the hot loop.
- **V2 (V1 + link updates hoisted before `put_fast`):** Loads `(wx, wy)` early and performs
  `pop_tail`/`insert`/`cut`/`set_width` *before* `tape.put_fast`, publishing the next iteration's
  sentinel address earlier.
- **V3 (V1 + register-hoisted tails/widths/words + direct equal-width replacement + link updates
  before `put_fast`):** Keeps `(x, y, aw, bw, wx, wy)` in registers across iterations; eliminates
  sentinel `prev` reads/writes inside the loop (flushed once at exit); decrements the surviving
  tail's width in-register without per-step memory store/reload; replaces `insert(y, x, 0);
  cut(y, 0)` on `aw == bw` with direct slot replacement.
- **V4 (V3 + lookahead prefetch & hoisted next-node loads):** Prefetches `arena[prev(px, 0)]` /
  `arena[prev(py, 1)]` and loads `next_aw, next_wx` before `put_fast` (handling the `py1 == old_x`
  aliasing case on equal-width steps).
- **V5 (V3 + in-register 16-byte word payload cache):** Caches the 16-byte inline tape payloads
  `(ux, uy)` for the two live tails in `xmm` registers to avoid reloading the surviving tail's word
  from the L2 tape during strict runs.
- **V6 (Spill-minimal single-callsite V3):** Same register-hoisted 16-bit algorithm as `V3`, but
  with a single inline `put_fast` callsite and a by-value cold helper `put_slow_val -> (u32, usize,
  bool)` so `tape.stop` never has its address taken.

### Paired medians (15 rounds, 233 Open Wikidata blocks, 2,668,970 steps)

| Arm | Default ms (ns/step) | Default paired vs A (min–max) | Default paired vs B | 32B ms (ns/step) | 32B paired vs A (min–max) | 32B paired vs B | Spills: insns / frame / `rsp` refs / calls (def) | Verdict |
|---|--:|--:|--:|--:|--:|--:|--:|---|
| **A** (verbatim) | 59.19 (22.18) | 1.0000 | — | 53.56 (20.07) | 1.0000 | — | 488 / 184 B / 89 / 24 | Baseline |
| **B** (#3696 unchecked) | 50.28 (18.84) | 0.8518 (0.758–0.901) | 1.0000 | 47.81 (17.91) | 0.8905 (0.635–0.919) | 1.0000 | 244 / 152 B / 54 / 2 | Baseline |
| **V1a** (16-bit loads) | 49.33 (18.48) | 0.8355 (0.740–0.911) | 0.9788 | 45.08 (16.89) | 0.8423 (0.606–0.890) | 0.9456 | 256 / 168 B / 49 / 2 | Ablation (subsumed) |
| **V1** (V1a + cold `put_slow`) | 43.38 (16.25) | 0.7304 (0.652–0.750) | 0.8617 | 41.11 (15.40) | 0.7674 (0.548–0.783) | 0.8622 | 201 / 120 B / 27 / 1 | **KEEP** (simpler floor) |
| **V2** (V1 + hoisted links) | 45.53 (17.06) | 0.7712 (0.692–0.834) | 0.9072 | 40.62 (15.22) | 0.7588 (0.542–0.805) | 0.8529 | 218 / 72 B / 26 / 2 | **KILL** (loses to V1 in default) |
| **V3** (reg-hoisted + direct eq + early links) | **41.09 (15.39)** | **0.6891 (0.622–0.732)** | **0.8192** | **37.99 (14.23)** | **0.7108 (0.508–0.897)** | **0.7961** | 384 / 120 B / 79 / 4 | **KEEP** (fastest; high spills) |
| **V4** (V3 + lookahead prefetch) | 43.70 (16.37) | 0.7378 (0.664–0.866) | 0.8676 | 38.57 (14.45) | 0.7170 (0.545–0.731) | 0.8065 | 577 / 120 B / 118 / 11 | **KILL** (code bloat & 118 spills) |
| **V5** (V3 + 16B `xmm` word cache) | 48.65 (18.23) | 0.8234 (0.805–0.960) | 0.9663 | 43.60 (16.34) | 0.8156 (0.585–0.849) | 0.9123 | 410 / 152 B / 72 / 1 | **KILL** (register pressure & reload overhead) |
| **V6** (spill-minimal single-callsite V3) | **41.66 (15.61)** | **0.7011 (0.682–0.752)** | **0.8295** | **38.65 (14.48)** | **0.7232 (0.518–0.751)** | **0.8080** | **260 / 72 B / 26 / 1** | **KEEP** (primary candidate) |

### Why each arm landed where it did

- **V1a** isolates the 16-bit/32-bit partial STLF stall: `-2.1%` default and `-5.4%` 32B-aligned
  over `B` from changing nothing except load width.
- **V1** adds outlining the cold `memmove` path, cutting `rsp` references in half (`54 -> 27`) and
  dropping `B -> V1` by **`-13.8%` in both builds** (`-27.0%` / `-23.3%` vs `A`).
- **V3** and **V6** then break the sentinel and surviving-width STLF chains plus the equal-width
  `insert -> cut` round-trip, winning another `~6–8%` on top of `V1` for **`-31.1%` / `-28.9%` vs
  `A`** (`V3`) and **`-29.9%` / `-27.7%` vs `A`** (`V6`), or **`-18.1%` to `-20.4%` vs `B`**.
  In `llvm-mca` on `V6`'s Type 0 strict path, instructions fall `85 -> 63`, uOps `90 -> 67`, and
  `Block RThroughput` drops `17.0 -> 13.0` cycles/iteration (with zero partial STLF, zero sentinel
  STLF, and zero surviving-width STLF). **V6** is the preferred production candidate over `V3`:
  within `1.2–1.7%` of `V3`'s wall time, but with `260` vs `384` instructions, `72 B` vs `120 B`
  stack frame, `26` vs `79` `rsp` references, and `1` vs `4` cold calls.
- **V4** and **V5** are killed: duplicating `put_fast` across prefetch sub-branches in `V4`
  exploded code size to `577` instructions and `118` stack refs (`+6%` slower than `V3` default),
  and maintaining live 16-byte `xmm` word payloads in `V5` added branches and reloads on every
  equal-width and short-run step (`+15–18%` slower than `V3`).

## 4. Whole-decode effect estimate

Both `V3` and `V6` beat the `8.5%` step-level bar by more than `3x` and survive both builds.
Translating to whole-decode throughput:

- From the 17 December i9 profile (`docs/journal/2026-12-18-performance-interface-and-ideation.md`),
  all of Open's induction takes `17%` of single-thread decode time. From `#3696`'s block-85 stage
  profile, elimination steps account for `59.5%` of induction instructions (`1,667,359 / 2,801,991`),
  putting elimination at **`~10.1%`** of i9 single-thread decode time (consistent with `#3696`'s VM
  measurement of `~11%`, `45 ms / 400 ms`).
- A **`28–30%` reduction** on that `~10.1–11.3%` share projects **`~2.8–3.4%` whole-decode speedup**
  at 1 worker on Wikidata x4, and **`~1.0–2.0%`** at 10 workers (where construction's share shrinks
  relative to scanning and L3-resident spelling).
- This is below the `8.5%` *whole-decode* floor on its own (since the entire elimination step is
  only `~10–11%` of a decode), but well above the i9 `1T` noise floor (`~1.0%`) and clean enough to
  port into `src/open/endpoint/out_scratch_flat.rs` under B5 unsafe (or safe-first with `#[cold]`
  outlining + register-hoisted state) if a `~3%` 1T / `~1.5%` 10T gain is worth shipping.

## 5. i9 confirmation test

To confirm `V6` end-to-end on the physical i9-10900K (Comet Lake, same Skylake core architecture):

1. **Prototype:** Port `V6` into `FlatSliceElim::<Narrow>::eliminate::<false>` in
   `src/open/endpoint/out_scratch_flat.rs` behind a B5-verified `unsafe` block (or test a safe
   `split_at_mut` / `u16`-slice variant first to check whether LLVM preserves the 16-bit loads and
   `26` `rsp`-ref frame). Guard with Miri, `cargo test --release`, and 431/431 Wikidata block
   byte-exactness against `libbzip2` SHA-256.
2. **Builds:** Two distinct release binaries (`base` at `master`, `cand` with `V6`), compiled in
   both default and `-C llvm-args=-x86-branches-within-32B-boundaries` (JCC-32B) configurations.
3. **Cells and protocol (`examples/ab.rs`):**
   - Primary corpus: `wikidata.bz2` (Wikidata x4, 431 blocks, 209.7 MB) at `1T` (pinned), `6T`
     (pinned), and `10T` (unpinned), `16` order-balanced paired rounds per cell, `--settle 0`
     (busy-process check active).
   - Guard corpus: `text.bz2` at `1T` and `10T` (`12` paired rounds) to confirm no regression on
     non-Open / mixed blocks.
   - Hardware counters (`perf stat`): record `cycles`, `instructions`, `ld_blocks.store_forward`,
     `branch-misses`, and `L1-dcache-load-misses` at `1T` to verify that `ld_blocks.store_forward`
     drops sharply alongside wall time.
4. **Decision rule:**
   - **Confirm** if `cand/base` paired median wall time is `<= 0.980` (`>= 2.0%` whole-decode gain)
     at `wikidata/1T` in **both** default and JCC-32B builds, `<= 1.005` on `wikidata/6T`,
     `wikidata/10T`, and `text` guards, with 100% SHA-256 parity and zero RSS increase.
   - **Stop** if `wikidata/1T` fails to clear `0.985` in either build or if `ld_blocks.store_forward`
     does not fall (indicating the production caller's surrounding codegen already masked the
     kernel's chain).
