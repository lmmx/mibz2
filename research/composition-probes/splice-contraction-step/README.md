# A one-pass splice step for Open's elimination (owner line III)

- **Investigation:** `decoder-composition--splice-contraction-step`, mechanism
  `single-pass-index-order-splice-contraction`.
- **Registration:** [`registration.md`](registration.md), frozen at `a7874170` before any data.
- **Verdict (i9, frozen rule): STOP.** At m = 116,600 `splice1` costs 7.20 ns per row against
  5.10 ns for the four-lane chase (1.41x), every cell VALID. Line III does not continue through a
  splice step. Recipe `bench-splice-contraction-step` ([`physical.sh`](physical.sh)) at
  `61b96e4d`; bundle `splice-contraction-step/run-20261208T053303Z.tar.gz` on `evidence` at
  `48dc2793`, SHA-256 `f0a65d61…b821`; copies in [`data/i9/`](data/i9/).

## The question

#2810 closed interval-first elimination by an exact count. Line III stays open only through a
cheaper per-row elimination step: #2800 priced Open's endpoint step at the width-1 margin at
36.7 ns and the break-even at 9.1 ns (its VM). The residual consists of single rows, so removing
one is a doubly linked splice plus a word append. `splice1` removes every non-head row of the
retained cycle in **one index-order pass** (no independent-set rounds), recording each row's
predecessor at removal and that predecessor's accumulated length, then places every row in one
reverse pass: `off[d] = off[par[d]] + lp[d]`. Neither pass carries a dependent load chain; the
random accesses are independent across rows.

Closest prior: `sort-gather-vs-chase-prescreen` (7 December) timed round-based independent-set
removal (`isr`) at 69–77 ns per row at Open's size, 14x the four-lane chase. `splice1` is its
serial form with the rounds removed.

## Exactness (PASS)

`splice1` and `splice1-pred` give the identical `off` to the serial chase on every single cycle
with m <= 7 and every head, and on random cycles of 8 to 116,600 rows (`cargo test --release`);
every timed sample was checked after the clock (0 mismatches).

## VM screen (diagnostic only; ns per row, thread CPU, medians)

4-vCPU Intel Xeon at 2.10 GHz, KVM, one pinned thread, rustc 1.99.1. Two complete attempts, each a
run plus its one retry (`data/summary.txt`, `data/vm2/summary.txt`):

| m = 116,600 | attempt 1 | attempt 2 |
|---|---:|---:|
| chase-4-full | 8.69 VOID | 5.49 VOID |
| chase-256-full | 4.55 VOID | 5.04 VOID |
| **splice1** | **8.39 VOID** | **8.46 VOID** |
| splice1-pred (predecessors supplied) | 6.47 VOID | 5.76 VALID |
| isr (prescreen's rounds, anchor) | 70.96 VOID | 69.83 VALID |

Under the frozen rule both attempts are **VOID**: the chase cells' spreads (1.5–2.1) exceed 1.25
on this shared VM, as they did in the prescreen. No VM verdict is taken.

Observations outside the verdict:
- Removing the rounds is worth about 8x: `splice1` is 8.4 ns against `isr`'s 70 ns, the first
  non-chasing ranker in this harness within reach of the chase at Open's size.
- `splice1` sits at or just under #2800's 9.1 ns margin bar in both attempts, and at 0.97x and
  1.54x chase-4. Building predecessors costs about 2–3 ns of it (`splice1-pred`).
- Beyond the inner cache (262,144 and 1,048,576 rows) `splice1` is about 0.5x chase-4, but chase-256
  is faster than both, as in the prescreen.

## i9 result (decides)

i9-10900K, one pinned core (CPU 2), rustc 1.99.1, the binary built at the pin; every one of the
30 cells VALID in the first run (spreads 1.000–1.107), so the retry was not used.

| m | chase-4-full | chase-256-full | splice1 | splice1-pred | isr | splice1 / chase-4 |
|---:|---:|---:|---:|---:|---:|---:|
| 16,384 | 3.76 | 3.81 | 4.77 | 4.05 | 42.14 | 1.27 |
| 65,536 | 4.71 | 5.13 | 6.62 | 5.48 | 44.88 | 1.41 |
| **116,600** | **5.10** | 5.52 | **7.20** | 6.06 | 45.70 | **1.41** |
| 262,144 | 6.62 | 5.90 | 7.87 | 6.68 | 46.79 | 1.19 |
| 1,048,576 | 11.92 | 7.99 | 11.92 | 9.78 | 55.07 | 1.00 |

**STOP** under the frozen rule: `S = 7.20 >= T4 = 5.10`. (`S` is below 9.1 ns, so it would pass
#2800's margin bar, but the margin bar was the weaker of the two clauses.) Even with predecessors
supplied free (`splice1-pred`, 6.06 ns) it stays 1.19x the chase. `splice1` never beats chase-4 at
any size; it only ties at 2^20 rows, and chase-256 beats it there. The VM's apparent tie was noise:
on the i9 the chase's latency is hidden well enough that a pass with about four independent
random accesses per row cannot match one dependent load per row.

What it settles: through any single-row splice, eliminating Open's residual costs more per row
than walking it, so line III has no remaining per-row-step route on this evidence. Removing
independent-set rounds is still worth 6.3x (`isr` 45.7 ns), the record for a non-chasing ranker
in this harness.

## What the i9 decided (as registered)

The VM cannot separate `splice1` from chase-4 at the decision size. The i9 run applies the same
rule to the same arms: STOP if `S > 9.1` or `S >= T4`; GO to a real-map arm (Open's `LIMIT 16`
retained map and words, splice contraction with direct word scatter against the walk) if
`S <= 0.9 T4`; MARGINAL otherwise. A STOP there closes line III through a splice step; a GO is a
kernel result only and earns the real-map arm, which must also charge emission.

## Limits

- Uniform random cycles with weights 1..=15: no locality, worst case for both chase and splice.
  Open's real maps and emission are not in this kernel.
- The 9.1 ns bar is #2800's VM figure; on the i9 the comparison that decides is against chase-4
  on the same machine.
