# Select the Cells word representation before writing it

Investigation: `grothendieckian-synthesis--cells-selective-word-materialisation`.
Baseline: unmodified `examples/rauzy.rs`, SHA-256
`eff14da07eef398780c7d95fe1b0cb0612715b0136b77dc98c8ed3f12fdf8545`.

## Pre-data contract (9 December 2026)

Question: does the exact Cells induction need to materialise both candidate word
representations before selecting one? The original loop copies two 16-byte factors
into the byte arena and stores two eight-byte grammar factors on every step.
It retains the byte representation iff the marked length is at most SMALL=16.
The candidate performs only the retained operation, preserving coordinates,
allocation, marked lengths, induction order and emitter. Added work: one branch
per cell. No interning, changed induction scheduler, duplicate-join coalescing,
production change, or queue action is in scope.

Implement the comparison using checked safe Rust accesses in two new functions:
all representations versus selected representation. The original Cells function
and emitter remain byte-for-byte included. This separates a safe model's access
cost from representation selection; a model timing is never a raw-kernel speedup.

Freeze before data: exhaustive arbitrary columns (binary lengths 1..10, ternary
1..7, every primary row), deterministic constant/periodic/random guards through
8192 rows, then the existing compressed text/runs/pattern/random/records panel.
Every output must equal unmodified Cells byte for byte and the independent LF
walk, with identical root word/marked length/cell count and rule end. Count exact
small and long operations; any mismatch refutes the transformation as implemented.
Empty/invalid-column validation is at the wrapper boundary and tested; no scanner
or malformed compressed input behavior changes. The source kernel assumes valid
columns and records. Memory allocation must stay identical.

At most 90 minutes, no workstation run. First establish exact operation removal.
No elapsed-time screen or speedup gate is authorised by this registration; timing
requires a distinct pre-data amendment if the evidence and remaining budget
justify it. Stop at a reproducible exact operation and quantified workload scope,
or a counterexample. Any unsafe optimisation requires its separate B5 review.

## Prior evidence and scope

The g2 labelled constructor (#2927, `0ca2ebf958c2`) and readiness receipt
`research/permutation-constructor-probes/rauzy-ready-dedup/README.md` eliminate
repeat event evaluation and coalesce notifications; initial sweeps remove initial
scheduler work. Their exactness is established; their full shared-VM timing
screens are UNRESOLVED, and neither establishes a Cells speedup. Their scheduler
and grammar differ from original Cells. The November rauzy-census induction
prefetch/interleaving/layout STOPs remain; the present operation removes discarded
materialisation and does not retry those mechanisms.

The existing `cells-step-counters` registration and ready pin are untouched. At
entry its physical receipt was unavailable; no bottleneck class is inferred from
scorer unit tests, VM results, or absent evidence. This investigation is independent
of its pending counter readback and of the live birth-interning work.
