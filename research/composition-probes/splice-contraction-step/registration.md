# Registration: a one-pass splice step for Open's elimination

- **Investigation:** `decoder-composition--splice-contraction-step`, mechanism
  `single-pass-index-order-splice-contraction`. Owner line III, the route left open by #2810:
  a cheaper per-row elimination step. Frozen before any timing on branch
  `claude/project-thread-v2ikst`, base `origin/master` `86870dd6`.
- **Kind:** exact list-ranking kernel with an exhaustive exactness proof, a diagnostic VM screen,
  then an i9 run of the same binary's arms through the workstation queue at a CI-green pin.
  No `src/`, root `Cargo.*` or catalogue edit.

## The step and what is new

#2800 priced Open's endpoint elimination step at the width-1 margin at 36.7 ns on its VM and set
the bar: a step must cost at most **9.1 ns** for eliminating the residual to break even at that
margin. The residual's rows are single rows (width-1 strips, 1.20 endpoint steps each), so the
general step's interval machinery is not needed there: removing a single row `d` from the
retained cycle is a doubly linked splice, `nx[pv[d]] = nx[d]`, `pv[nx[d]] = pv[d]`, plus a word
append `W(pv[d]) := W(pv[d]) W(d)`.

The candidate, `splice1`, removes **every** non-head row in **one pass in index order** and records
for each removed `d` its predecessor at removal `par[d]` and that predecessor's accumulated
length `lp[d]`. A doubly linked list admits removal in any order, so no independent-set rounds are
needed. One reverse index pass then places every row: `off[d] = off[par[d]] + lp[d]`, valid
because `par[d]` is the head or a row removed later (larger index), already placed. Both passes
read and write `d`'s own records sequentially; the random accesses (the predecessor's node, the
successor's back pointer, the parent's offset) are independent across iterations, so neither pass
carries a dependent load chain. That is the operation the walk spends its dependent load on.

Closest prior attempts and what changed:
- `sort-gather-vs-chase-prescreen` (7 December, this kernel harness): independent-set removal
  (`isr`, Anderson-Miller rounds: coin flips, a decide pass, a splice pass, a compaction pass per
  round, about log m rounds) took 69 to 77 ns per row at Open's size, 14x chase-4. `splice1` is the
  serial form: one splice per row and two passes in total, no rounds, coins or compaction.
- `residual-elimination-margin-price` (#2800): Open's own endpoint step, 36.7 ns at the margin.
- `interval-first-elimination-bound` (#2810): no elimination order widens residual pieces; this
  does not try to widen pieces, it cheapens the per-row step.

## Arms (one cycle, weights 1..=15, harness and instances of the prescreen, unchanged)

- `chase-4-full`, `chase-16-full`, `chase-256-full`: the prescreen's sparse-ruling-set chase
  (control; chase-4 is Open's lane count).
- `splice1`: pred built inside the clock from `succ` (one scatter), then the two passes, with
  16-byte nodes `[nx, pv, w, pad]` so the predecessor's `w` and `nx` share a line.
- `splice1-pred`: the same with `pv` supplied outside the clock (an oracle for a wiring that
  emits predecessors as it emits successors).
- `isr` (base case 256): the prescreen's round-based form, re-timed as an anchor.

Sizes: 16,384; 65,536; 116,600 (Open's mean retained visits per held-out Wikidata block);
262,144; 1,048,576. Seven rounds, methods rotated, batched to at least 2^24 elements per sample,
one pinned thread; thread-CPU ns per element. A cell is VALID if its max/min over rounds is at
most 1.25, otherwise retried once; VOID cells are reported and not used.

## Exactness

Every arm produces the identical `off` on every single cycle with m <= 7 and every head (the
prescreen's exhaustive test, extended to the new arms) and on random cycles up to 116,600; every
timed sample is checked against the serial chase after the clock stops.

## Frozen decision rule (m = 116,600, VALID cells, medians)

Let `S` = `splice1` ns per row, `T4` = `chase-4-full`.

- **STOP** (line III through a splice step): `S > 9.1` (fails #2800's margin bar on the VM), or
  `S >= T4` (a removed row costs at least as much as the four-lane chase that would place it, so
  no residual elimination with this step can pay against the production walk).
- **GO to a real-map arm** (Open's retained map and words from the #2800 harness at `LIMIT 16`,
  splice contraction plus direct word scatter against the harness walk A7): `S <= 0.9 T4`.
- **MARGINAL**: otherwise; reported, and the real-map arm is named as the next step.

`splice1-pred` is reported beside it as the ceiling for a wiring that supplies predecessors; it
does not decide the verdict.

The VM verdict is a screen. Per the owner's validation rule it becomes final only after the i9
run of the same arms at a CI-green pin agrees; if the i9 disagrees, the i9 decides.

## Budget

This session until the custody deadline (06:50Z, 8 December), one VM thread; one i9 queue run of
at most 15 minutes. No spending beyond that.
