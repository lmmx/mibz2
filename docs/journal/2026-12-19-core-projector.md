# A core projector: seeing inside the CPU core beside memory

*19 December 2026. Claim `core-projector`, research tooling only (no `src/` changes, no gates). Code in
`research/projectors/` (`core` and `combine` modes, `tools/`); validation records in
`research/explorations/core-projector/`. Research VM: `llvm-mca 18.1.3`, Valgrind 3.22, `rustc 1.99.1`.*

The projectors in `research/projectors/` answer questions about a recorded memory-access log:
footprint, cache misses, the latency of dependent loads and an instruction-count floor. They could
not say why Open's elimination step was slow. The elimination-chain screen
(`2026-12-19-elimination-chain.md`) found the cause only by reading the compiled loop: register spills
forced by a cold `memmove` path inlined into the hot loop; a 16-bit store read back the next iteration
by a 32-bit load of the same word, which cannot be forwarded; and loop state reloaded from memory every
iteration. Fixing those made the step 28–31% faster. This entry makes that reading a standing tool,
measures it against that screen, then tests it on two screens it had not seen.

## What it predicts

`projectors core BINARY SYMBOL...` takes a compiled binary and function names, and knows nothing
else about the program. Per function, it disassembles, finds the natural loops and keeps the hot
ones. Each path through a loop becomes an `llvm-mca` region. Per loop it reports:

- **cycles per iteration**: the largest of three estimates over a sequence of the loop's paths in
  their profiled proportions:
  - `llvm-mca`, at Skylake's real 4-wide allocation;
  - a recurrence model, which is the dependency chain with unlimited resources and store forwarding
    priced;
  - an interval model, with a 4-wide front end and a 224-entry window, where each mispredicted
    branch stalls dispatch until it resolves.
- **the bottleneck**: mispredicts, a dependency chain through registers or store forwarding, the
  front end or dispatch width, or ports.
- **the critical chain**: instruction by instruction.
- **an assembly check**, each finding with its addresses:
  - stack loads and stores, which are spills;
  - calls in the loop, which is how an inlined cold path shows;
  - narrow stores read back by a wider or offset load in the same or the next iteration;
  - values stored and reloaded across iterations.

The check is a small symbolic execution: addresses are linear expressions over the loop's registers,
so `[rsp+0x27]` written as 2 bytes is matched against `[rsp+0x1d]` read as 4 bytes in the next
iteration without any knowledge of the source. A branch profile from Callgrind's branch simulation
(`tools/branch_profile.py`) supplies branch probabilities, trip counts, call counts and mispredict
rates. `projectors combine` joins core cycles with the latency projector's memory stalls for the same
stage of a distillate.

## Retrospective: the elimination step (in sample)

On `research/elimination-chain`'s copied-kernel harness, profiled on its own input
(`research/explorations/core-projector/retro/`):

- **Spills.** The function's stack references are A 89, B 54, V1 27, V3 79 and V6 26. That is the
  screen's spill audit exactly, `lea` included.
- **Forwarding hazard.** It is flagged in A (store `22598`, 2 bytes, then load `2257f`, 4 bytes, next
  iteration) and in B (store `23534` 2B then load `23524` 4B next iteration, and five more sites). It is
  flagged in none of V1, V3 or V6.
- **Inlined `memmove`.** Calls in the loop are flagged at `2276e`/`227b7` in A and `23660`/`2367e` in B,
  on paths carrying 11% of trips.
- **Loop state in memory.** The step's sentinel is stored and reloaded across iterations
  (`23416` → `233d0` in B), and the width makes a round trip (`23715` → `233e8`).
- **Cycles.** These are on the screen's Skylake-SP VM at 2.0 GHz. The predictions were made after
  the measurements and the model was tuned on them, so this is not a test.

  | arm | predicted cycles/step | measured | error |
  |---|--:|--:|--:|
  | A | 48.5 | 44.4 | +9% |
  | B | 32.6 | 37.7 | −14% |
  | V1 | 29.2 | 32.5 | −10% |
  | V3 | 30.0 | 30.8 | −3% |
  | V6 | 29.1 | 31.2 | −7% |

  At the projectors' 8.5% resolution, the ranking is A > B > {V1, V3, V6}, which is the measured
  order at that resolution. The journal's `llvm-mca` gave 17–20 cycles against about 40 measured.
  The gap closes on the core side, not the memory side. The model calls every arm
  **mispredict-bound**, at 0.68–0.89 mispredicts a step, each stalling the front end until the
  branch resolves. Raw `llvm-mca` assumes a perfect predictor. Without the profile the estimates
  fall back to 14–21 cycles, and in V6 the static heuristics pick a cold inner loop. The profile
  is not optional.
- **Memory.** Cachegrind with the VM's L1 geometry gives the elimination step 0.29 L1 read misses a
  step in A and none in B, V1, V3 or V6, and every miss hits L2
  (`retro/memory-side.txt`). Charged in full, they would add at most 4–5 cycles to A. Combining
  in the memory side therefore cannot close B's −14% or V1's −10%. Those residuals are in the core
  model.
- **Attribution.** With the failed-forward penalty set to zero, B moves only from 32.6 to 32.4
  cycles. The model attributes the B → V1 gain to fewer instructions and spills, not to the
  forwarding hazard. The screen did not isolate the hazard either, so this is not settled.

## Out of sample: two screens from the hot-loop sweep

Of the seven sweep claims (#3715), two had their variants on origin before their timings: Huffman
(`16b13edcbb`) and the MTF front (`b5cd3c6405`). Spelling, pass 1 and settle/CRC landed variants and
timings in one commit, and the others had not pushed variants. Both harnesses were profiled on their
own inputs, and the predicted rankings were frozen in `9b10511` before any timing was read
(`oos/FREEZE.md`, `oos/PREDICTIONS.txt`). The freeze stated two things in advance: the score uses
the CPU model matching the host, and it passes if the measured best arm is in the predicted first
class and no pair the model separates is measured in the opposite order beyond the resolution.

Both screens were measured on the same kind of host: an Emerald Rapids VM with Raptor Cove cores.
That made LLVM's Golden Cove model (`emeraldrapids`, dispatch 6) the scored one, and **it missed
both** (`oos/SCORE.md`):

- **Huffman.** The model predicted a 52% spread across seven arms. The measured spread is 2%, every
  arm ties, and the measured best (V1) was in predicted class 3.
- **MTF front.** The model put V3, V3b and V13 about 11% ahead. They measured +0.2% to +3.9%, and
  the measured best (V0) was in predicted class 2.

The Skylake model was frozen alongside it. It ranked the MTF arms into the three measured classes,
{V0, A, V3b, V3} < {V13, V1} < {V4, V1234}, with no inversion and a Spearman correlation of +0.76.
On Huffman it passes only the letter of the rule: it separated V2 by +14% where the hardware shows
nothing, and its Spearman correlation is +0.07. Both models overstate spreads. On Huffman's
mispredict-and-chain-bound loop, the throughput terms add differences that the hardware hides.

The honest reading is that the out-of-sample record is **two misses for the pre-registered model**.
The better model was the one that was not scored, and choosing it now would be a revision after a
miss. Choosing the CPU model by host family is not supported by this evidence. The README now says
so.

## Calibration: the i9's per-stage counters

Against bench-stage-counters-i9 (v0.5.33, 1 thread, default build), the core projector's per-stage
cycles were compared per output byte (`calibration/README.md`):

| stage | i9 cyc/B | core cyc/B | coverage-adjusted ratio | i9 IPC | core IPC | i9 backend-bound |
|---|--:|--:|--:|--:|--:|--:|
| mtf_rle2 | 0.693 | 0.651 | 0.97 | 2.92 | 3.03 | 5% |
| induction | 1.072 | 0.952 | 0.92 | 2.67 | 2.92 | 12% |
| wiring | 0.263 | 0.083 | 0.89 | 1.65 | 1.84 | 13% |
| spelling | 0.954 | 0.629 | 0.88 | 2.19 | 2.49 | 10% |
| huffman_scan | 0.801 | 0.539 | 0.84 | 2.00 | 2.37 | 32% |
| crc | 0.259 | 0.188 | 0.73 | 1.90 | 2.58 | 52% |
| chase_or_walk | 0.905 | 0.343 | 0.51 | 1.21 | 2.40 | 55% |
| rle1 | 1.209 | 0.130 | 0.37 | 1.26 | 3.49 | 41% |
| pass1 | 0.759 | 0.791 | 1.41 | 2.66 | 1.89 | 15% |

- **Core-bound stages agree to 3–16%.** The shortfall elsewhere follows the i9's backend-bound share:
  the chase is 55% backend-bound and comes out at 0.51, CRC is 52% and comes out at 0.73. Those
  cycles are memory, which the core model assumes away.
- **Pass 1 is overpredicted.** The recurrence model makes `process_chunk_slot8_avx2`'s loop
  register-chain-bound, and the i9 overlaps more of it than the model allows.
- **rle1's time is invisible.** It is in libc's `memset`/`memcpy`, outside the binary.
- **Callgrind's mispredicts are close to the i9's.** Its simulated predictor's mispredicts per byte
  are within 10% of the i9's `br_misses` on five of seven stages. They are 35% low on Huffman and
  39% high on spelling.

## Combining with memory: Open's walk

On block 85's distillate of Open's settled walk, `combine` was run with the core cycles of the walk's
functions on the same block (`combine/walk-block85.txt`). The measured times are from
`research/distillate/results/walktime-vm.tsv`, which predates this work, so the comparison is post
hoc.

| estimate | µs | vs min 310.6 | vs p25 381.0 | vs median 405.3 |
|---|--:|--:|--:|--:|
| memory only (latency projector) | 254.0 | −18% | −33% | −37% |
| core only (Skylake model) | 282.9 | −9% | −26% | −30% |
| core + memory stall (Skylake model) | 381.9 | +23% | 0% | −6% |
| core + memory stall (Golden Cove model) | 306.5 | −1% | −20% | −24% |

On the core side, the chase loop's own instructions are bound by port 6 (Skylake's branch and
shift port), at 17 cycles an iteration. In the replay, 63 µs of the chase's 98 µs
is miss stall. The core side names the spelling loops as mispredict-bound, at 0.13–0.28 a code. The serial sum, core plus the misses that are not hidden, brackets the measured range: one
model lands on the minimum and the other on the 25th percentile. Neither side alone reaches it.
Combining closes the walk's gap where the memory side alone could not. On the elimination step,
the gap was the core's, and the memory side has nothing to add.

## Regression check

`research/projectors/tools/hot_loop_audit.py [--rev REV]` builds `examples/bzcat` at any commit and
prints one row per shipped hot function: loops, `rsp` references, loop spills, calls in loops, partial
forwards, reloads and possible partials. On master `47b4dd2d91`
(`research/explorations/core-projector/audit-47b4dd2d91.md`), the elimination function still has
115 stack loads in its loops, 6 partial forwards and 74 possible partials, and Huffman has 8 partial
forwards. Inspected, Huffman's are true hazards: a 16-byte reload of a struct written as 8-, 4- and
4-byte fields, and an 8-byte store read back at an offset. All of them sit on the `refill_slow` and
`decode_entry_slow` call paths, not the hot path. The audit runs without a profile, so it counts
cold findings fully. That is the right default for spotting a regression, and the wrong one for
ranking.

A non-gating CI job that posts this table on PRs touching `src/` is proposed in the claim's
`needs_louis`, not added.

## What it can't see

- **Cache misses.** Every load is an L1 hit to the core model. `combine` adds misses from a
  distillate, which must exist for the stage.
- **Callees and shared libraries.** A call costs one instruction. libc's routines are not in the
  binary.
- **The front end beyond width.** There is no µop-cache, loop-stream-detector or JCC-erratum
  alignment model, and no move elimination or memory renaming.
- **Its own CPU model choice.** The host-matched Golden Cove model missed both out-of-sample
  screens, while the Skylake model would have passed. Which one to trust on a new host is an open
  question that a single rank test cannot settle.
- **Real mispredicts.** Rates come from Callgrind's predictor, which is close to the i9's on most
  stages but not all.
- **uiCA.** It was not available on the research VM, so its hook is untested.
