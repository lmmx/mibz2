# What limits the in-memory reader?

Investigation `decoder-composition--pool-ideal-delivery`. Diagnostic registration, 15 December
2026, before comparing times. The experiment prices the public whole-block reader and its
consumer on the compact-symbol decoder. It does not update the streaming receipt or qualify
a production change. The compiler, inputs, bytes and worker plan are part of the measurement.

## Which decision this changes

The five-part streaming receipt (#2828) priced a serial scanner, separate workers and a
four-lane walk. The in-memory reader (#3364) instead scans on each worker. The shipped
out-tail tour (#3253) returns before the old walk counters and its old construction replay
still selects the four-lane walk. The compact handover (#3399) also changed what the workers
receive. Repeating that screen would neither measure the pool nor verify the current walk.
The separate streaming renewal retains its own registration and receipt.

Which operations still matter together in the production pool, and how much wall time is
left after supplying their outputs? Use measured direct, conditional and pairwise room to
select the next *paid* consumer. Price lending and whole output separately. In particular,
the current pool wakes everyone on every result and on every movement of the window. A
distinct paid candidate separates the one chain waiter from workers waiting for room, wakes
the chain only when its exact result arrives, and signals workers only while someone is
waiting. The question is whether that removes enough synchronization cost to merit a
production comparison. The earlier #2499 termination-wakeup failure makes early drop,
fallback and smaller-than-worker-count corpora mandatory stress tests.

Prior evidence considered includes #1943 (consumer fidelity), #2828 (paired controls and
edge-copy handover), #3200 and #3253 (tour), #3364 (public pool), #3366 (whole output),
#3399 (compact scanner), and the separate-allocation counterexample in the scoped
`compact-flat-production-port` verdict. The diagnostic reuses the existing frozen stores,
paired runner and model contrasts. The consumer patch changes neither kernels nor placement.
No previous verdict is superseded.

## Pre-data contract

- Baseline `a17830b731fa80436a289085ddf49e9849e1b2a2`, `src` tree
  `9747fed2cff1fe6110ac5ec6b416f1c0be1de68d`, Rust 1.99.1, release profile, baseline
  target. The independent control has the crate's default features and no oracle code.
  Apply the two overlays separately to private build trees. Keep production files intact.
- All runs compare the same compressed input and independently verified decoded length
  and SHA-256 from libbzip2. Check an untimed warm or recording decode, one timed decode,
  then a separate complete verified decode through the same consumer. Charge construction,
  scheduling, output and end-of-stream on every pass. The whole-output arm stops at
  API return with the complete vector alive. Verification and destruction of that vector
  are outside the clock. Report lifetime peak RSS and process CPU separately.
- Use all-real, each single and every pair of S, C, M, E, R and D. S supplies the exact
  compact Huffman symbols, sparse high symbols and block end offset. Magic discovery,
  candidate admission, CRC chain and ordering remain real. M supplies MTF/RLE2 output.
  C supplies admitted Open constructions and recorded refusals, charging the mutable edge
  copy and running the same tour, four-lane or scalar walk. E supplies the bytes after
  Open emission, copying them into the worker buffer. CE needs no mutable edges. C and E
  leave other kernels real. R supplies decoded bytes in place of RLE1 and block CRC,
  paying the existing replay copy. D uses the public lent `fill_buf` and `consume`
  instead of copying through `Read`. The consumer observes every slice. Every oracle
  process records the same stores even for unused factors.
- Controls interleaved in every round are the default public in-memory reader via
  `Read` and lending, the default streaming reader via `Read`, and
  `decode_parallel` returning a fresh vector. Also compare the separately compiled,
  fully paid wakeup change via `Read` and lending. Only compare like API contracts for
  candidate speedups. The cross-contract ratios describe costs. They cannot substitute
  for a same-contract comparison or be added to a factor's measured gain.
- Physical target, after ordinary independent review, validation and queue authority,
  is the unrestricted i9-10900K, unpinned 10-thread request, public 9-worker pool with
  the shipped 36-slot window. Use Wikidata x4, compressed SHA-256
  `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`,
  1,724 blocks, 838,800,784 decoded bytes. Twelve complete paired rounds. Deterministic
  shuffle in each round using seed 20261215 times 1000 plus the round number. No gap
  between invocations. Fresh process per arm, 180-second child timeout. One attempt
  capped at 1800 seconds including setup. Timed perf counters for cycles, reference
  cycles, instructions and LLC load misses. Physical work requires its own queue authority.
- Engineering checks on the shared VM are distinct. Use forced pool plans on the smoke
  fixture and Wikidata x1 (431 blocks, 209,700,196 decoded bytes), two workers for
  exploratory matched timing, eight paired rounds with the same seed. The forced plan
  applies only to pool arms. Timing here is exploratory, cannot set the physical verdict
  and supplies no ranking across machines. Smoke runs and route checks are correctness
  tests. Effort ends no later than 11:46 UTC. Up to two additional distinct paid
  variants may be registered in this log before measurement, preserving earlier results.

## Interpretation fixed before measurement

An unsuccessful process, incomplete or duplicate arm, wrong pin, unexpected dispatch,
invalid candidate chain, inconsistent store or route, non-finite/non-positive time, or
byte mismatch voids the corresponding cell. Reject missing or non-timed physical counters,
multiplexed events below 99.9%, more than 5% inter-arm median clock spread, or an
instrumented all-real/default geometric wall ratio outside [0.95, 1.05] for physical
model use. Retain all results including a failure. Replay counters must cover every
target block. Compare the recorded and replayed Open route per admitted block.
Report edge and emission copy bytes and summed time to expose handover costs.

Use `frontier/tools/model_pressure.py` paired log-wall contrasts and its existing
95% Student intervals. A supported direct opportunity has a positive lower bound.
A complementary pair also needs positive lower bounds for its joint and both
conditional gains and a negative interaction upper bound. Prioritise the largest
supported joint saving or individual saving when no pair qualifies. A masked or
unresolved result is not proof of zero cost. No oracle crossing is a paid speedup.

For the paid wakeup experiment, report the geometric candidate/control wall ratio
and paired 95% interval for each matching API. Advance to a production comparison
only with exactness and liveness intact, at least one physical upper bound below
one, neither lower bound above one and no unexplained peak-memory increase above
5%. Otherwise retain the scoped negative or unresolved finding and pursue an
independently supported mechanism if budget remains. Any adoption needs its own
existing safety, statistical and release gates.
