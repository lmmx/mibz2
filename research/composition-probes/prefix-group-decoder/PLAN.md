# An executable decoder for minimum prefix groups: frozen plan

Investigation `decoder-composition--prefix-group-decoder`. Written and committed before any timed run.

## Question

[#4020](https://github.com/lmmx/mibz2/pull/4020) (`run-text-fold`, §O and §P of its METHODS.md) defines a BWT
inverse that is not Open. From the maximal L runs alone it chooses predicted letters by a dynamic
programme (λ = 8), lifts the minimum set of rank cuts for those predictions, links each cell to the one
cell its predicted rows map to, cuts a least-mass link on every cell cycle, and routes origin ranges down
the resulting forest with an ordered queue. Every row that is not a live prediction is a terminal. The
tour then makes one visit per terminal and spells a reversed prefix of a per-origin book before the
terminal letter. On the 233 Open Wikidata blocks it needs 17,633,145 terminal visits against Open's
26,567,581 retained rows.

#4020 never built this decoder. Its stop rests on a price for the ordered queue (7.40 ns a run × cell
contact, a medium-confidence transfer from ordered band intersections). With that price it loses 7.07 ms
on the fresh Wikidata ×4 call; at 3.46 ns a contact it would make its 20 ms gate.

Asked here: built as a real program from runs and origPtr to the pre-RLE1 bytes, is it exact, and what do
its construction and emission cost against Open's own `invert_runs` on the same blocks and the same core?

## Contract

- Input: one block's run records (`Runs::records`), n and origPtr. Output: the n pre-RLE1 bytes, the
  same buffer Open's `invert_runs` writes. RLE1, CRC and the front are identical in both arms and are
  outside the timed span; they are charged separately in the planner terms below.
- Exact: byte-identical to Open on every one of the 233 primary Open blocks, and to the plain inverse on
  every binary column through length 10 and ternary through 6, every origPtr, λ in {1, 2, 4, 8}.
- Safe Rust, `#![forbid(unsafe_code)]`. Scratch reused across blocks, as Open's is.
- λ = 8, #4020's training choice, fixed. The cuts come from #4020's `lift.rs` minimum sweep only (its two
  diagnostic sweeps are not run in the timed span).
- Emission: eight interleaved lanes from evenly spaced rulers on the dense terminal ids, each lane
  writing its segments to scratch, then one ordered copy into the output. The copy is charged.

## Measurement

- One worker on this VM (4 vCPU Xeon), release build, `target-cpu` default, the same binary for both arms.
- Per round: every block once in each arm, the arm order alternating by block. 11 rounds, the first a
  warm-up that is discarded. Report the median over rounds of total P / total Open, with the range.
- Components of P timed in a separate instrumented pass: choose + lift, contacts, links + forest, queue
  (the zipper), book, command writing, emission and the ordered copy. The queue's ns per contact is
  reported beside #4020's 7.40 proxy and its 3.46 and 6.82 break-evens, labelled a VM price.
- Peak scratch bytes of P per block reported beside Open's.

## Decision rule

- **CONTINUE** (a production-shaped build and an i9 request become worth registering) if the paid ratio
  is at most 0.85.
- **STOP** if it is above 0.95 after at most one rescue. A rescue must change a mechanism, not retune.
- Between the two: scoped, recorded, no i9 request.
- A VM ratio is a development screen. It decides only whether i9 time is worth asking for.

## Budget

About three hours of building and checking, and at most ten minutes of timed runs. No `src/`, queue,
default or release change.
