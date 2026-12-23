# wide-lane-chase: frozen prediction, contract and decision rule

Frozen before any timing, spill audit or exactness run of the arms below (claim
`wide-lane-chase`, owner registration #3663, 18 December 2026). Base: origin/master 2e84279f
(shipped `out_tail_tour::run_out_u16_v2_fast`, LANES = 8, QUANTUM = 32, N = 96 anchors).

## Arms (research branch `research/wide-lane-chase`; one source, build-time constants)

| arm | kernel | lanes | quantum | batch |
|---|---|---|---|---|
| s8q32 | shipped scalar (control) | 8 | 32 | 512 B |
| s8q16 | scalar, quantum alone changed (isolates Q) | 8 | 16 | 256 B |
| s12q16 | scalar | 12 | 16 | 384 B |
| s16q16 | scalar | 16 | 16 | 512 B |
| g16q16 | AVX2: lane state in two YMM registers, two `vpgatherdd` per step, step-major 512 B buffer transposed to lanes per quantum | 16 | 16 | 512 B (+512 B step buffer) |

`g16q16` is the "different lane-state layout" that dead-end row 147 leaves open: no lane state is
in a general-purpose register, so the 15-GPR spilling that killed rows 35, 65, 136 and 147 cannot
occur by construction. Its cost is the gather's own issue cost and a per-quantum transpose.

## Prediction (written before measuring)

Projector note: the cache/latency projectors replay recorded logs and cannot re-order a recorded
walk into a different lane count without a new recording; the Neon round 1 A6 projection (block
85, i9 model, -26.7% chase at 12 lanes, -40.1% at 16) is the i9 reference. The research VM differs
in the way that matters: a Wikidata block's `links` (about 114k entries, about 446 KiB) fits its
2 MiB L2, so the VM chase is L2-latency bound (roughly 14-16 cycles per dependent load), not L3.

1. **Spills (decides first).** s8q32 and s8q16: no %rsp loads or stores in the step loop (the
   shipped kernel). s12q16: 12 lane states + links base + mask + shift count + batch addressing is
   at or above 16 GPRs; predict **spills** (>= 1 %rsp op in the step loop) in at least one build.
   s16q16: **spills** in both builds. g16q16: **no spills** in both builds.
2. **VM chase time per code** (summed Phase-1 chase ns / chase codes, Wikidata x4, 1 worker):
   s8q16/s8q32 within +-5%; s12q16 0.85-1.00 if spill-free, else >= 0.95; s16q16 >= 0.95;
   g16q16 0.75-1.05 (wide interval: gather issue cost on the VM's Xeon is not projected).
3. **VM walk and whole call:** the chase is about 8% of a call (qbase-wall-budget), so no arm moves
   the whole call by more than 3% on the VM. Predict **no arm clears the 8.5% walk floor in both
   builds on the VM**, i.e. the most likely outcome is a scoped VM stop, with the i9 (L3 regime,
   where Neon projects -18..-22% walk at 10 workers) left as the only place the idea could pay.

## Contract and decision rule (the claim's frozen kill rule, applied)

- Exactness (R3): every arm's output digest equals the libbzip2 (`bzip2 -dc`) digest on
  Wikidata x4 and text x4; malformed-input classes (truncated, bit-flipped, CRC-corrupted) equal
  the shipped decoder's. A failure stops that arm.
- Spill audit: objdump of `run_out_u16_v2_fast` / `run_out_u16_gather16` in each arm, both builds
  (default; `-C llvm-args=-x86-branches-within-32B-boundaries`). Count `(%rsp)` memory operands
  inside the innermost step loop. **Kill an arm on any spill in the hot loop.**
- Timing: `examples/wide_lane_chase.rs`, `decode_parallel` on Wikidata x4 and text x4, threads 1
  and 4, n = 7 interleaved rounds per arm (arm order rotated each round), first round of each
  process discarded as warm-up. Report median walk, chase and wall ratios to s8q32 of the same build
  with the min-max range. **Kill if the walk gain is under 8.5% in either build**, and early-kill on
  a VM regression beyond 8.5% at 1 or 4 workers; text x4 is the guard (no regression beyond 5%).
- R5: Cachegrind Ir per output byte on one Wikidata block for each surviving arm (VM has no
  hardware counters).
- If an arm clears the rule on the VM: an i9 recipe under R6. If none does: a dead-ends row scoped
  to the VM's L2 regime, naming whether the i9 L3 regime remains open.
- Budget: one session; at most 2 hours of VM time for timing.
