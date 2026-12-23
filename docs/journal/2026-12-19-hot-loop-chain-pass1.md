# Construction pass 1 has no chain to break

*19 December 2026. Claim `hot-loop-chain-pass1`: the elimination-chain method
([2026-12-19-elimination-chain.md](2026-12-19-elimination-chain.md)) applied to Open's
construction pass 1. Research only: no `src/` change. Harness, verbatim copy, variants, raw
`llvm-mca` and timing outputs are in
[research/explorations/hot-loop-chain-pass1/](../../research/explorations/hot-loop-chain-pass1/README.md).
Measured on a 4-vCPU Intel Xeon @ 2.30 GHz (Skylake-SP class, AVX2/AVX-512), pinned to one core,
`rustc 1.99.1`, `llvm-mca 18.1.3` (`-mcpu=skylake`).*

Open, mibz2's fast route for ordinary text, rebuilds each block's inverse Burrows–Wheeler
transform as a small program. Its *pass 1* walks the block's run records once, appending each
short ("thin") run's ranks to a per-byte queue that lives in the block's own output buffer and
listing each long ("thick") run as a strip for the induction. On the i9 it takes about 10% of
single-thread decode time; here it takes 29.6 ms of a 350–380 ms single-core decode of the
Wikidata corpus (about 8%).

The elimination step yielded 29–31% to the screen because its compiled loop carried three
hazards: stack spills forced by an inlined cold path, partial store-to-load forwarding, and loop
state reloaded from memory. **Pass 1 carries none of them.** Its thin-run path is already
spill-free, its stores and loads match in width, and its state stays in registers; it runs at
its issue rate. Ten exact variants moved it between +4.7% and −10.8%, and none cleared the
frozen 8.5% bar in both builds, so there is no keeper. The best arm would be worth under 1% of a
whole decode.

## 1. What the compiled loop is bound by

The shipped path is `construct_first_slot8` with the AVX2 batch kernel
`process_chunk_slot8_avx2` (`src/open.rs`), the outlined `take_thick` for runs wider than 16
rows, and the outlined `OutQMeta::push_slow` (`src/open/outq.rs`) when a queue chunk is full.
The harness copies them verbatim, and the copy compiles to the same instructions as the shipped
binary, apart from RIP-relative constant addresses.

The inputs are every Open block's real pass-1 input, dumped at master `a3dff72abe`: 233 blocks
of `corpora/wikidata.bz2`, 16,320,934 records and 15,141,602 loop iterations. 95.0% of
iterations are thin runs: 75.3% of them one row wide, 11.1% two, a mean of 1.86 rows. The other
5.0% (755,015) call `take_thick`, which also absorbs the 1,179,332 width-127 continuation
records. The generated text corpus (`examples/ab.rs gen DIR 16`) has no block that reaches this
first pass, so it gives the kernel no input.

The thin path is 20 instructions:

```
movzx r10d,WORD [rsi+rcx*2] ; movzx ebx,r10b ; mov eax,r10d ; shr eax,8 ; inc rcx
cmp bx,0x11 ; jae thick
mov r10d,[r14+rax*8] ; lea r11d,[r10+rbx*2] ; cmp r11d,[r14+rax*8+4] ; ja slow
vmovd xmm0,r15d ; vpbroadcastw ymm0,xmm0 ; vpaddw ymm0,ymm0,ymm1
vmovdqu [r13+r10],ymm0 ; mov [r14+rax*8],r11d ; add r15d,ebx ; add r12d,ebx ; cmp rcx,r8 ; jb top
```

`llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis` gives 22 µops and a Block
RThroughput of 3.7 cycles. With `-noalias=true` it simulates 4.28 cycles an iteration; the
pressure is spread over ports 0, 1, 5 and 6 (53–57% each) and the store port is nearly idle
(1.9%). Measured, the loop takes 1.82 ns a record, about 4.2 cycles at 2.3 GHz, so it runs at
the simulated issue bound. `-noalias=false` simulates 20 cycles an iteration because it makes
every load wait for every older store. The measurement shows the hardware does not do this: the
32-byte queue store and the slot-cursor store go to different lines from the next record's
loads, and the memory disambiguator lets those loads run ahead.

The three audits:

- **(a) Cold paths forcing spills:** none in the thin path, which has no `rsp` reference.
  `take_thick` and `push_slow` are already outlined. The cost is the call boundary itself. Each
  thick iteration saves the caller-saved loop state, pushes nine stack arguments, runs
  `vzeroupper`, reloads five registers and the `iota` constant, and probably mispredicts the
  `w <= 16` branch. That is 44 static `rsp` references in the kernel, all on the thick and slow
  paths.
- **(b) Partial store-to-load forwarding:** none. A slot's cursor is stored as a `u32` and
  reloaded as a `u32`; its end is a separate `u32` load. Records are only loaded, never stored.
  The 32-byte queue stores overlap later stores to the same queue but are never reloaded in pass
  1. A tempting change, one 8-byte load of the whole `Slot8`, would create exactly the
  elimination step's hazard: an 8-byte load over a younger 4-byte store.
- **(c) Loop state reloaded every iteration:** none. `m`, `pos`, `i`, the batch end, `out` and
  `slots` stay in registers.

**The critical path, with cycles a link:** the loop-carried chains are short. `i`, `m` and `pos`
each cost one cycle an iteration (`inc`/`add`). A byte's slot cursor forms a memory chain: a
4–5 cycle forwarded load, a 1-cycle `lea`, then the store the next record of that byte reloads,
about 6 cycles a recurrence. The same byte recurs after two records 13.1% of the time, after
three 6.7%, and after 20 or more 33.1%. At the shortest distance the chain allows 3 cycles a
record, under the 4.2-cycle issue bound, so on average it does not bind. **The loop is
issue-bound at about 17–18 fused-domain µops a record, plus the thick-run call boundary on 5%
of iterations.** No dependency chain gates it.

## 2. Dead-ends check

- **Row 102 (`default-a5a6a-fast-build`):** the Slot8 / guarded-OutQ16 / batch-hoisted first
  pass it stopped is, in substance, what now ships. Nothing here re-tests it.
- **Round 3 P1 (two records an iteration from one 32-bit load):** killed by the projector as
  under the floor, never timed. Timed here as `V6`.
- **Round 3 P2 / row 141 (run descriptors instead of iota stores):** moves the work to wiring.
  Not repeated.
- **Rows 57–58, 99 (`mtf-fold`, OutQ32, residual A5+A6a micro-optimisations including SWAR and
  16-byte store narrowing for small `w`):** the store-narrowing idea is re-checked only as the
  diagnostic `D16`, a 16-byte store when `w <= 8`. Not exact in the guard zone, it was 15% slower
  in the pilot: the extra branch costs more than any line-split stores it avoids.
- **Elimination-chain V1 (outline the cold path):** the opposite applies here. Pass 1's cold
  paths are already outlined; what remains to test is pulling the *common* thick case back
  inline without spilling the thin path (`V3`, `V11`, `V12`, `V14`).

## 3. Variants and measurements

Every arm matched the verbatim copy `A` exactly on all 233 blocks before timing. The check
covers the `First` record (four 256-entry arrays, `m`, mark, mark byte, runs), strip count,
queue heads, chunk counts, the overflow flag, the written strips, the spill's chunk links,
overflow chunks and epoch cuts, and **every byte of the output buffer**. It ran on a zeroed and
on a dirty buffer, with fresh and with reused scratch. `C` is the verbatim kernel run through
the variants' driver, as a control. Timings are paired medians of 15 interleaved rounds, with
the arm order rotated each round, over all 233 blocks, pinned to one core. The keep rule was
frozen before any variant was timed
([FROZEN.md](../../research/explorations/hot-loop-chain-pass1/FROZEN.md)): paired median
≤ 0.915 in **both** builds and no stack reference in the thin path.

- **V1 (`TBL`):** keep `set1(m) + iota` in a ymm register and advance it by a 32-byte row
  `INC[w]`. One fused load+add replaces `vmovd` + `vpbroadcastw` + `vpaddw`.
- **V2 (`TBL` + `BYT`):** V1, and decode a record with two byte loads instead of a 16-bit load
  and `movzx`/`mov`/`shr`.
- **V3 (`INL`):** handle the thick run inside the loop (127-merge, `thin_of`, strip append);
  outline only the run that holds the marked row.
- **V4 (`TBL` + `BYT` + `INL`).**
- **V6 (`TBL` + `INL` + `UN2`):** two records an iteration from one 32-bit load when both are
  thin (round 3's P1).
- **V11 (`INL` + `DLT`):** carry `d = pos − m`, the rows in thick runs so far, instead of `pos`.
  A thin record then updates only `m`, and `d` changes only on a thick run.
- **V12 (`TBL` + `BYT` + `INL` + `DLT`).**
- **V13 (`DLT`):** the delta alone.
- **V14 (`PTR`):** `INL` + `DLT` in a kernel whose loop state arrives in six register arguments,
  with no stack-passed argument and the records walked by pointer. In the `chunk` kernels the
  output pointer is a stack-passed argument, as in `A`. `A` loads it once into a register. The
  variants, the control `C` included, re-read it from the incoming argument slot on every thin
  record ([thin-audit](../../research/explorations/hot-loop-chain-pass1/results/thin-audit-default.txt)),
  except V13.
- **V16 (`PTR` + `TBL`).**

The `cold_path()` hint on the inline thick branch or on `push_slow` (V7–V10) changed no
instruction: the toolchain merged those identical functions with V3 and V4. They are not counted as variants.

| Arm | Default ms (ns/record) | Default paired vs A (min–max) | 32B ms (ns/record) | 32B paired vs A (min–max) | Kernel insns / frame / `rsp` refs / calls (def) | `rsp` in thin path | Verdict |
|---|--:|--:|--:|--:|--:|--:|---|
| **A** (verbatim) | 29.98 (1.84) | 1.0000 | 28.30 (1.73) | 1.0000 | 111 / 72 B / 44 / 2 | 0 | Baseline |
| C (control) | 29.18 (1.79) | 0.9811 (0.694–1.084) | 28.01 (1.72) | 0.9933 (0.960–1.023) | 110 / 56 B / 32 / 2 | 1 | Control |
| V1 `TBL` | 30.11 (1.85) | 1.0195 (0.711–1.085) | 28.90 (1.77) | 1.0221 (0.975–1.065) | 123 / 88 B / 35 / 2 | 1 | KILL |
| V2 `TBL+BYT` | 28.60 (1.75) | 0.9616 (0.683–1.041) | 28.03 (1.72) | 0.9902 (0.964–1.024) | 128 / 88 B / 33 / 2 | 1 | KILL |
| V3 `INL` | 28.07 (1.72) | 0.9505 (0.667–1.015) | 28.73 (1.76) | 1.0187 (0.959–1.045) | 211 / 72 B / 46 / 4 | 1 | KILL |
| V4 `TBL+BYT+INL` | 27.97 (1.71) | 0.9583 (0.678–0.983) | 27.53 (1.69) | 0.9783 (0.959–1.005) | 225 / 120 B / 55 / 4 | 1 | KILL |
| V6 `+UN2` | 29.63 (1.82) | 1.0068 (0.722–1.081) | 29.58 (1.81) | 1.0470 (1.020–1.063) | 333 / 136 B / 84 / 6 | — | KILL |
| V11 `INL+DLT` | 27.87 (1.71) | 0.9469 (0.769–1.318) | 28.30 (1.73) | 1.0016 (0.977–1.019) | 215 / 72 B / 51 / 4 | 1 | KILL |
| V12 `TBL+BYT+INL+DLT` | 27.13 (1.66) | 0.9163 (0.750–1.050) | **26.30 (1.61)** | **0.9294 (0.900–0.959)** | 231 / 104 B / 52 / 4 | 1 | KILL (closest in both) |
| V13 `DLT` | 28.23 (1.73) | 0.9579 (0.771–1.182) | 27.64 (1.69) | 0.9794 (0.953–1.002) | 123 / 56 B / 33 / 2 | 0 | KILL |
| V14 `PTR` | **26.18 (1.60)** | **0.8917 (0.740–0.932)** | 27.39 (1.68) | 0.9739 (0.936–0.996) | 216 / 104 B / 44 / 4 | **0** | KILL (passes default only) |
| V16 `PTR+TBL` | 27.03 (1.66) | 0.9139 (0.746–1.037) | 26.83 (1.64) | 0.9549 (0.916–0.973) | 221 / 136 B / 48 / 4 | 0 | KILL |

A single slow round in the default-build run pulls every ratio's minimum to about 0.7. The
medians are unaffected, and the 32B-aligned run, with tight spreads, agrees in sign.

### Why each arm landed where it did

- **Fewer thin-path µops do not reach time on their own.** V1 swaps two ALU µops for a load, and
  LLVM rematerialises the table address (`lea` + `shl`) every record, so it is slower in both
  builds. V2's byte loads help in the default build only. V13's delta removes one `add` a
  record, 2–4%. Each is under 5% because the loop is issue-bound and each removes 1–2 of about
  18 fused µops, as the projector would predict here: unlike the elimination step, this stage
  is compute-bound, so the instruction count does track time.
- **The thick-run call boundary is the larger lever, but only when the thin path stays clean.**
  Inlining the common thick case alone (V3) gains 5% in the default build and loses 2% in the
  32B build, while still re-reading the output pointer from its stack argument slot on every
  thin record, as all the `chunk` kernels do. V14 removes that reload with a register-only signature
  and gives the best default-build result (−10.8%) with a spill-free thin path. In the
  32B-aligned build it gains only 2.6%. The likely cause, not measured, is the padding that the
  alignment flag inserts into the larger loop body.
- **V12 is the most consistent arm (−8.4% / −7.1%)** but misses the bar in both builds and
  keeps the stack re-read in its thin path.
- **V6, two records an iteration, is slower in both builds.** The pair test adds a compare and a
  mask a pair, the kernel grows to 333 instructions with 84 stack references, and pairs break on
  every thick record.

## 4. Whole-decode effect estimate

No arm is a keeper. For scale: pass 1 is 29.6 ms of a 0.35–0.38 s single-core decode of the
Wikidata corpus here (8%), and about 10% of i9 single-thread decode. The best default-build arm
(V14, −10.8%) would therefore give about 0.9–1.1% at one worker and less at ten. The most
consistent arm (V12, −7–8%) would give 0.6–0.8%. Both are at or under the i9's 1-thread noise
floor of about 1%, and an order of magnitude under the 8.5% whole-decode floor. No i9
confirmation is proposed.

## 5. What this says about pass 1

The elimination step was slow for reasons its instruction count hid. Pass 1 is slow for the
reason its instruction count shows: about 18 µops a record, issued at about 4 a cycle, on 16.3
million records. The codegen levers are spent. The best of ten changes recovers about a tenth of
the stage in one build and almost nothing in the other. What would reopen pass 1 is **fewer
records or fewer iterations**: a front that emits thin runs already grouped by byte, or a record
form in which the 75% of one-row runs cost less than a whole iteration. Those are representation
changes. Row 141 records that one of them only moves the work to wiring, and row 102 is the
measured lever that waits on an owner decision. One mechanism survives as a note for any future
production port of a thick-path change: keep the kernel's loop state in register arguments. A
stack-passed `out` pointer is re-read on every record once register pressure rises.
