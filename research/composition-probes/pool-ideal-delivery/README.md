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

## Reproduction and audit

The pre-data registration above is commit `13e720c12`. Run from the repository root at the
recorded pin with Git, Rust 1.99.1 and Python 3.11 or later. Start with an empty output
directory name. A fresh target tree is sufficient. The crate copies have only a local
dependency. The build validates the selected source objects, rejects code generation
overrides, applies the overlays with Git inside temporary copies and records the executable
digests. There is no change to the root decoder or its features.

```sh
d=research/composition-probes/pool-ideal-delivery
python3 "$d/test_analyse.py"
bash "$d/physical.sh" --smoke
python3 "$d/study.py" vm target/pool-ideal-vm --input corpora/wikidata.bz2
python3 "$d/analyse.py" vm target/pool-ideal-vm
```

The smoke command builds all three executables, compares the two paid pool implementations
with the streaming reader on 11 fixtures and exercises every arm. For the VM command, omit
`--input` to use the SHA-verified corpus materialiser from `bench/ideal_screen.py`. With no
cached file this also needs the bench-data branch, the windows example and lbzip2.
`--budget-seconds` can shorten an engineering collection. An incomplete grid has no score.

For a separately authorised, reviewed exact pin, the physical command is
`just submit bench-pool-ideal-delivery`. This atomic diagnostic retains every arm and its
timed perf counters in the same process order. Its runner needs the SHA-verified single
Wikidata corpus in the workstation cache or `corpora/`. The wrapper reserves the end of
the 1800-second cap for cleanup and bundling. It bundles failures too. Check the receipt
and archive SHA-256 before unpacking. At the attempt pin, with the extracted directory
in `$run` and the receipt pin in `$pin`, reproduce the score with

```sh
python3 "$d/analyse.py" i9 "$run/cell" --expect-head "$pin" > target/pool-score.json
python3 -c 'import json,sys; a,b=map(open,sys.argv[1:]); assert json.load(a)==json.load(b)' \
  target/pool-score.json "$run/score.json"
```

Each worker writes progress once per block and pass. The instrumented process checks
candidate bit positions, levels, ends, admission and walk routes by ordinal. The recording
pass has to decode and the timed and checked passes have to cover the same tickets. A
missing, duplicate or stray candidate, chain fallback or skipped Open crossing fails the
arm. Both outside-clock passes compare all bytes to a read-only libbzip2 reference whose
digest is checked before and after the grid. The timed reader observes each slice and
charges copying into its 4 MiB buffer on the Read path. A whole vector is observed after
the clock stops. `user_s + sys_s` covers the process including the two checked passes.
Peak RSS is also process-wide. Compare these metrics only within matching control pairs.

Raw vector order in `raw_runs.jsonl` is fixed.

| Field | Entries, in order |
| --- | --- |
| `stores` | S, C, M, R retained bytes and E recorded bytes |
| `distinct` | S, C, M and R distinct store entries |
| `record_routes`, `routes` | tour, four lanes, scalar, supplied |
| `real_smr`, `replay_smr` | S, M, R executions |
| `record_c`, `construction` | real attempts, replayed admissions, replayed refusals, real admissions, real refusals |
| `locks_scm` | S, C and M replay lock acquisitions |
| `phase_ns` | summed worker times for admitted construction, refused construction, walk or emission copy, edge copy |

Phase timings describe worker spans and include descheduling. They do not sum to wall
time. An Open emission replay still reads one recorded byte and writes one worker byte
for every emitted byte, even in CE. The C-only replay also copies the edges. R replaces
the post-inversion result with the recorded decoded bytes. D preserves chain processing,
CRC validation, lending and recycling. Reported model values are log savings, with pair
names in lexicographic order for the first and second conditional. Ratios are geometric
candidate/control. Each interval is ordered estimate, lower bound, upper bound.

### Wakeup invariant

The reader waits on the current base index only. Under the shared mutex it advances
the base and checks the result slot before sleeping. A worker completing that index
publishes into the slot under the same mutex and then signals the reader. Any earlier
completion at a future index is already visible when the reader reaches it. No other
waiter can take this signal. Workers count themselves as waiting before releasing the
mutex in `space.wait` and recheck the window and stop conditions after waking. A move
of the base wakes **all** workers waiting for space because an arbitrary single worker
can own a later, still-ineligible ticket. Shutdown still wakes all waiters under the
state lock. The candidate retains every window, buffer, recycle, error and fallback rule.

Stress tests exercise streams shorter than the worker count, 48-stream chains longer
than the largest window, empty streams, partial input, bad CRCs, trailing junk and
dense data. Each fixture gets 1, 2 and 9 workers, three Read sizes and partial lending,
plus repeated drops before and after the first loan. The process timeout is a liveness
check. An ordinary production proposal still needs the full independent adoption path.
