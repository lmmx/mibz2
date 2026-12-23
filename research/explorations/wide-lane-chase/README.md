# wide-lane-chase: twelve to sixteen chase lanes in the deferred tour

Claim `wide-lane-chase` (owner direction, 18 December 2026, tier 2; Neon round 1 idea A6).
Exploratory record under the claim's prototype rules R1–R8: no `src/` change on master.
Verdict: **STOP on the VM.** The scalar arms at 12 and 16 lanes spill in the hot loop in both
builds, which the frozen kill rule ends at once. The spill-free vector-state arm is exact but
makes the walk slower by more than the 8.5% floor at one worker in both builds, which the rule's
early-kill clause also ends.

- Code: branch `research/wide-lane-chase` at `f14caa093d11` (base master `2e84279f`); the same
  diff is in [research-branch.patch](research-branch.patch).
- Prediction and decision rule: [FROZEN.md](FROZEN.md), committed at `8eae740a` before the spill
  audit, the exactness runs or any timing.
- Machine: the research VM, an Intel Xeon at 2.30 GHz with 4 vCPUs, 48 KiB L1d and 2 MiB L2 per
  core, a 504 MiB L3 and no hardware counters. It is not affected by Gather Data Sampling
  ([lscpu](results/lscpu.txt)).

## The arms

The chase in question is `out_tail_tour::Arena::run_out_u16_v2_fast`. The shipped direct
whole-output route reaches it through `Program::record`, the deferred interval tour. The research
branch makes the lane count, the quantum and the kernel build-time constants
(`MIBZ2_CHASE_LANES`, `MIBZ2_CHASE_QUANTUM`, `MIBZ2_CHASE_GATHER`). The anchors stay at N = 96.

| arm | kernel | lanes | quantum |
|---|---|---|---|
| s8q32 | shipped scalar (control) | 8 | 32 |
| s8q16 | scalar, quantum only | 8 | 16 |
| s12q16 | scalar | 12 | 16 |
| s16q16 | scalar | 16 | 16 |
| g16q16 | `run_out_u16_gather16`: the 16 lane states live in two YMM registers and each step issues two AVX2 `vpgatherdd`; the codes go to a step-major 512 B buffer, transposed to lanes once per quantum | 16 | 16 |

g16q16 tests the opening that dead-end row 147 leaves: wider lanes with a different lane-state
layout. No lane state is held in a general-purpose register, so the GPR spilling that ended rows
35, 65, 136 and 147 cannot occur.

## 1. Spill audit (decided first; [spill-audit.txt](results/spill-audit.txt))

[tools/spill.py](tools/spill.py) disassembles each kernel and counts `(%rsp)` memory operands in
the innermost loop that holds the `links` loads. For the gather kernel,
[tools/gather_audit.sh](tools/gather_audit.sh) does the same for the straight-line region holding
the gathers, since rustc unrolls its 16 steps fully.

| arm | step-loop instructions | `%rsp` ops in the step loop (default / 32-byte-aligned) |
|---|---|---|
| s8q32 | 43 | 0 / 0 |
| s8q16 | 43 | 0 / 0 |
| s12q16 | 85 | **24 / 24** |
| s16q16 | 125–126 | **42 / 42** |
| g16q16 | 241 (16 steps, 32 gathers) | 18 / 18: 17 are the designed 32-byte step-buffer and state stores, 1 is a `lea`; no reloads |

This matches prediction 1 exactly. The scalar kernel cannot keep 12 `u32` lane states, the
`links` base, the mask, the shift count and the batch address in 16 GPRs. Decoupling the chase
from spelling does not change that. Under the frozen rule, **s12q16 and s16q16 are killed** at
the lane counts tested; their timings below are information only.

## 2. Exactness ([exactness.txt](results/exactness.txt), [reference.txt](results/reference.txt))

- **Wikidata ×4** (838,800,784 B): every arm in both builds gives the libbzip2 (`bzip2 -dc`)
  digest through the direct route, with the tour engaged: 932 chase calls and 106,270,324 codes,
  matching the deferred-tour census of 17 December.
- **Text ×4**: the direct route's budget refuses it, and the stream route never calls the chase
  on this VM (0 calls at 1 and 4 workers). The kernel does not run on text here, so text cannot
  regress, and it stays exact.
- **Malformed input** ([malformed-s8q32.txt](results/malformed-s8q32.txt),
  [malformed-g16q16.txt](results/malformed-g16q16.txt)): 30 mutants of Wikidata ×1 (10
  truncations, 10 single-bit flips, 10 corrupted stored CRCs) give identical lines for the control
  and the gather arm, for both the direct route (all refused) and the public `decode_parallel`
  (identical error values).

## 3. Timing ([timing.txt](results/timing.txt), [summary.txt](results/summary.txt))

[tools/timing.sh](tools/timing.sh) runs 7 interleaved rounds. Each round covers every arm, with
the arm order rotated, at 1 and 4 workers in both builds. Each process decodes twice and the
first decode is discarded. Ratios are paired per round against s8q32 in the same build and cell
and are given as median [min, max]. "Walk" is the summed `Program::record` chase plus
`Program::finish` emission (spelling and CRC) across workers.

| build, workers | arm | chase | walk | call wall |
|---|---|---|---|---|
| default, 1 | s8q16 | 0.979 [0.845, 1.311] | 0.951 [0.821, 1.148] | 0.935 |
| default, 1 | s12q16 † | 1.025 [0.924, 1.139] | 0.942 [0.811, 1.017] | 0.924 |
| default, 1 | s16q16 † | 1.174 [1.028, 1.509] | 1.000 [0.892, 1.157] | 0.969 |
| default, 1 | **g16q16** | **1.710 [1.284, 2.017]** | **1.116 [0.862, 1.259]** | 1.048 |
| default, 4 | s8q16 | 1.058 | 0.985 | 0.972 |
| default, 4 | s12q16 † | 1.217 | 1.004 | 1.004 |
| default, 4 | s16q16 † | 1.223 | 1.007 | 0.997 |
| default, 4 | **g16q16** | **1.505 [1.269, 1.785]** | 1.052 [0.909, 1.165] | 1.010 |
| aligned, 1 | s8q16 | 1.074 | 1.044 | 1.031 |
| aligned, 1 | s12q16 † | 1.128 | 1.037 | 1.027 |
| aligned, 1 | s16q16 † | 1.339 | 1.087 | 1.102 |
| aligned, 1 | **g16q16** | **1.753 [1.689, 2.343]** | **1.150 [1.094, 1.449]** | 1.102 |
| aligned, 4 | s8q16 | 1.060 | 0.990 | 0.988 |
| aligned, 4 | s12q16 † | 1.266 | 1.045 | 1.027 |
| aligned, 4 | s16q16 † | 1.215 | 0.989 | 0.974 |
| aligned, 4 | **g16q16** | **1.577 [1.391, 1.712]** | 1.071 [0.998, 1.136] | 1.023 |

† killed by the spill audit. Control absolutes, as medians: the chase takes 0.91–1.13 ns a code.
At 1 worker the walk is 600–657 ms and the call 1.40–1.54 s; at 4 workers the call is 402–417 ms.

- **No arm makes the walk faster by 8.5% in either build.** The gather arm makes it slower by
  11.6% (default) and 15.0% (aligned) at one worker, beyond the floor in both builds, so the frozen
  rule's early-kill clause ends it. Its chase is slower in every paired round, by at least 1.27×.
- The VM is noisy at one worker; whole-call ranges run from 0.75 to 1.19. Only the gather arm's
  chase separates cleanly from the control.

## 4. Why: instructions per code are unchanged, micro-ops are not ([cachegrind-*.txt](results/))

Cachegrind measured Wikidata ×1 at 1 worker through the direct route (233 calls, 26,567,581
codes):

| arm | chase kernel Ir | Ir per code | whole decode Ir | Ir per output byte |
|---|---|---|---|---|
| s8q32 | 225,046,155 | 8.47 | 3,536,481,371 | 16.86 |
| g16q16 | 225,694,720 | 8.49 | 3,538,807,303 | 16.88 |

The gather kernel retires the same instructions, but each `vpgatherdd ymm` decodes into many
micro-ops and eight load-port uses. The shipped 8-lane chase already runs at about 2.3 cycles a
code at 2.3 GHz. That is roughly both the L2 latency spread over 8 lanes and the issue cost of its
5.4 instructions a code. On this VM `links` (about 446 KiB a block) sits in the 2 MiB L2, so there
is no latency left for extra lanes to hide. This is prediction 3: the VM cannot show the
memory-level-parallelism gain that Neon projects for the i9's L3 regime.

## What this leaves open

- **Not closed: the i9 L3 regime with scalar lanes that do not spill.** Neon projects −18 to −22%
  walk at 10 workers there, where `links` exceeds the 256 KiB L2. Reaching it needs a scalar
  layout that holds more than 8 lane states without spilling. Row 136 found broadword packing
  saved no register at K = 8, so this needs a new idea, not a retry.
- **Closed here: vector lane state using gathers.** It adds micro-ops even at an unchanged
  instruction count. The i9-10900K is a Skylake-derived core and, unlike this VM, falls within
  Gather Data Sampling's scope, where the microcode mitigation is reported to make gathers
  slower still. Its prospects there are worse, not better, so no i9 recipe follows (R6 requires a
  VM pass).

## Reproduce

Build each arm with [tools/research_build.sh](tools/research_build.sh) `ARM BUILD` from the
research branch (`EXAMPLE=wide_lane_chase`). Build the corpora with `bench/moonshot/corpus.sh`;
the ×4 inputs are four concatenated copies, and text comes from `examples/ab gen DIR 16`. The
tools hold the absolute paths of the run (`/home/user/...`) as provenance.
