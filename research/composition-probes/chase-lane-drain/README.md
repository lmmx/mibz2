# Lanes that walk nothing: the drain of Open's twelve-lane chase

Claim: `decoder-composition--chase-lane-drain`. Mechanism: `anchor-surplus-against-lane-drain`.
Base: `origin/master` at `c7ba0e54` (0.5.35 kernels). No `src/` change on this branch.

## 1. Question and paper estimate (written before any count or timing)

`Arena::run_out_u16_const_bits::<BITS, 12>` cuts the tour at `N = 96` rows, starts twelve segments
and hands a finished lane the next one, in quanta of `Q = 32` steps. Two kinds of lane-step do no
work:

- **drain:** when no segment is left, a lane whose segment ends stays idle until the longest
  residual finishes;
- **overrun:** a segment that ends inside a quantum spins on its sentinel to the quantum's end.

The anchors sit at evenly spaced *rows*, so along the *tour* the segment lengths are close to
exponential with mean `m/N`. The residual at the moment the supply runs out is again exponential,
so the drain lasts `H_L * m/N` rounds where a full load would need `m/N`. With `W` lane-steps per
visit:

    W(L, N, Q) - 1  =  L (H_L - 1) / N  +  Q N / (2 m)

For `L = 12`, `N = 96`, `Q = 32`, `m = 114,024` that is `0.263 + 0.013 = 0.276`. At `L = 8` it was
0.157: widening the chase from 8 to 12 lanes raised the waste it did not price.

Ceiling: chase is 11.5% of the fresh ten-thread CPU (`10t_direct`, 0.5.33 stage counters). Removing
all of the waste is worth at most `0.115 * 0.276 / 1.276 = 2.5%` of the call. The realisable part
is smaller, because each extra anchor also pays a refill, a page tail and a spelling boundary.

**Why this is not the December anchor test.** `2026-12-10-anchor-cost-claude.md` closed extra
anchors for the four-lane walk because its packed tails were stitched by `memcpy`, and said it
would reopen if tails were joined without copying. The deferred tour does that: segments are read
in tour order straight from their pages. That record also had 16 anchors for 4 lanes.

## 2. Frozen rules

- **Inputs.** Training: the first 117 Open blocks of the Wikidata windows. Held out: the other 116,
  and the distinct prefix chunk `c07`. Only training chooses `(N, Q)`.
- **Arms.** `N` in {96 (shipped), 144, 192, 288, 384}; `Q` in {32 (shipped), 16}. `L = 12` fixed.
- **Step 1, count.** Exact lane-steps for each arm. Stop if the shipped waste is under 10%.
- **Step 2, constructor.** Cycles of `Program::record` (planting, chase, refill, page chain),
  then of `Program::emit` (which pays the extra boundaries), on the real route.
- **Step 3, decision.** The chosen arm continues only if, on both held-out inputs and in both the
  default and the JCC-32B build, the paired ratio of `record + emit` cycles has its 95% interval
  below 1 and a median of at most 0.97. Anything less is a STOP for this mechanism on the VM.
- **Exactness.** Output bytes equal the shipped arm's and libbzip2's; damaged input gives the same
  error.
- **Budget.** This session, local VM only, no workstation run without a separate reviewed recipe.

## 3. Predictions

- P1: shipped waste 24 to 30% on training blocks.
- P2: the best arm brings it to 10 to 14%.
- P3: `record` falls 5 to 10% at the best arm, `emit` rises 1 to 3%.
- P4: the whole call moves by less than 1.5%, below what the VM can resolve by wall time.
