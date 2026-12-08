# Packed waiter storage: frozen comparison

Frozen before implementation and measurement, 8 December 2026. Investigation
`permutation-constructor-golf--rauzy-packed-waiters`.

Question: replace the #2898 scheduler's n+1 separate waiter vectors with two
u32 head/tail arrays and an 8-byte linked-node arena with recycling. Preserve
FIFO visitation, including callbacks that enqueue at the row being drained.
The held labelled grammar constructor is separate: this operation changes only
waiter storage and must preserve the complete g2 issue trace.

Baseline: `cf4f1e83b840c42bca090fcd63150dde575bfc9b`,
`research/synthesis/lane-scheduler-simulation/lanes.rs`, retained as reference.rs.
Dense and packed arms share geometry and scheduling code, compiled monomorphically.
No new unsafe code. Run arrays, upstream decoding, heap, free-stack and lane
selection are unchanged; this is not a new induction or decoder candidate.

Exactness: identical ordered (row, participant A, participant B, tick, free)
traces and final summary for g2 at 1/4/8/16 lanes on every binary column through
length 12 and ternary column through length 8, including multicyle and constant
columns (no one-cycle filter). Direct waiter tests include empty, duplicates,
row isolation and detached-list reentrant enqueue/reuse. Invalid CLI/input is
rejected; no compressed-input acceptance change is claimed.

Screen: all blocks from the tracked text/runs/pattern bz2 fixtures in
`research/composition-probes/forward-slot4-parity-rescue-i9/corpora/`.
Scanner+MTF produces real columns identically outside the scheduler timer.
For g2/8, check exact traces before timing. Seven alternating paired repeats,
one untimed warmup, no trace collection in timed arms; full scheduler allocation,
initialisation, selection, steps and deallocation charged. This operation has
no byte emitter: full decoder C+E and byte-exactness remain unestablished.
Report median ratio and control max/min; if control spread >1.25, timing INVALID.
No unchanged rerun. Peak waiter allocation-capacity bytes (not RSS) include
outer vectors, arena and detached lists; allocator headers and common scheduler
storage are separately excluded. A useful storage result requires exactness
and strictly lower peak waiter bytes on every fixture. A timing benefit requires
valid timing and median ratio <0.95 on every fixture; otherwise no timing win.
No fitting/held-out distinction: fixed existing guards, not primary Wikidata.
Finite budget: 90 minutes, at most the one screen. No workstation spending,
production changes, queue, catalogue or claim-card changes.
