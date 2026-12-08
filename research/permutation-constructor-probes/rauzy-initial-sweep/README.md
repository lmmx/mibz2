# Exact initial sweeps before the labelled g2 constructor

One or two descending free sweeps are executable, byte-exact replacements for
the initial moves' scheduler work. Both miss the frozen all-family timing screen:
the runs development case does not improve consistently. Text, random and records
show useful paired reductions, but this contended VM screen establishes no overall
gain and makes no i9, production, or decoder-throughput claim. A separately frozen
composition with the immutable readiness primitive passes the observed ratio bars,
but its control spread fails validity; that screen is UNRESOLVED (below).

## Mechanism and boundary

`src/reference.rs` is the byte-for-byte #2927 library at
`0ca2ebf958c25d2d22cdefc32ad289240b5e8157`. `src/lib.rs` changes initial
execution only. After run discovery and geometry construction, visit row
coordinates from n down to 1 and immediately execute any free corner. A newly
created corner to the left is encountered later in this scan. One to the right
waits for the second scan or the ordinary scheduler. Stop the fixed sweep budget
early if a scan makes no moves.

The ready stacks, paid heaps, n-row waiter vectors and tick-conflict metadata do
not exist during those moves. Afterwards the original n-row bootstrap and g2
scheduler run unchanged. They retain #2914's participant-end and landing-waiter
wakes. Each step uses #2927's original grammar concatenation and marked-row
transport, and the original iterative consumer produces the output. There is no
new allocation in the sweeps, no sorted endpoint list, no bitmap, no oracle
decision, no readiness deduplication, and no unsafe code. The source still
re-evaluates a successful corner in `step`; removing that is an independent held
mechanism.

#2897's prior sweep census is the closest operation. It used a heap to emulate
descending sparse coordinates and did not build the labelled product or charge
its consumer. This implementation scans the dense coordinate arrays already paid
for by #2927 and includes the complete resulting C+E. The sweep changes induction
order, so grammar shape, later paid moves, and emission cost can change; exact
issue traces are deliberately not the contract. `ticks` counts remaining g2
ticks, not the earlier serial sweep work, and must not be read as total span.

## Frozen comparison and exactness

`PROTOCOL.md` was pushed at `27af538a` before implementation or measurement.
Implemented source and environment pins were pushed at `cb6d1fd5` before timing.
`data/environment.json` records all three source hashes, binary hash, input hashes,
Rust version, default build and CPU affinity. The reference library hash equals
the original #2927 hash. All code is local research; no root dependency, production,
queue, frozen earlier verdict, or endpoint/waiter implementation changes.

Release tests pass: 79,516 exhaustive column/primary/lane cases for each sweep
count (159,032 candidate outputs), plus 79,516 reference outputs. Binary columns
through length 10 and ternary through 7 include every marker at lanes 1 and 8.
The deterministic constant/periodic/runs/random panel adds 336 candidate and 168
reference checks through length 8,192, including multicycle columns. Empty input,
out-of-range markers and zero lanes are rejected. All 880 timed outputs and all
176 separate-process RSS outputs match shipped Plain bytes on 44 corpus blocks.

Timing uses five alternating arm orders, one process per family, pinned to vCPU 2
on a five-vCPU Xeon Platinum 8573C VM with other independent peers active. Both
candidates and the unchanged reference share a binary and the same in-memory
column/oracle inputs. Every construction includes run discovery, endpoint setup,
sweeps, ordinary handoff, full residual scheduling, product validation and scratch
destruction. C+E additionally includes actual grammar expansion, inverse emission,
statistics retrieval and product destruction. Scanning, MTF, oracle creation and
the byte comparison occur outside the equal C+E scope. Acquisition time is in each
log. Wikidata was unavailable.

## Results: no established overall gain

Median paired family C+E ratios against reference g2-8:

| Family | One sweep | Two sweeps | One/two sweep moves |
| --- | ---: | ---: | ---: |
| text, 15 blocks | 0.808455 | 0.729332 | 1,541,048 / 1,844,537 |
| runs, 1 block | 1.081252 | 1.044823 | 6,250 / 6,372 |
| pattern, 22 blocks | 0.996592 | 1.052023 | 111 / 111 |
| random, 3 blocks | 0.254988 | 0.263153 | 1,999,605 / 1,999,873 |
| records, 3 blocks | 0.262361 | 0.255613 | 2,399,933 / 2,399,978 |

The frozen development bar required <=0.95 on text and runs, with all five paired
ratios below 1, and guard medians <=1.05. Both candidates fail runs; two sweeps
also narrowly miss pattern's guard bar. These are fixed verdicts. No unchanged
rerun or post-hoc selector was used to make them pass. One sweep's text ratios
range 0.705–0.854, random 0.252–0.314, and records 0.244–0.267; those observed
reductions motivate composition, rather than a universal dispatch rule.

Absolute control totals vary substantially: text 3.881–6.802 s, pattern
0.866–1.558 s and random 1.089–2.029 s. Per-round pairing helps but does not turn
this concurrent VM into a target-machine result. `data/ratios.tsv` contains every
round; `data/summary.tsv` retains separate C, E and complete cost, counts and
capacity. A median of paired ratios need not equal a ratio of median totals.
Even the best measured candidate remains far behind OpenCells: median total
text is 3.456 s versus 0.061 s, random 0.420 s versus 0.0135 s. These are research
constructor improvements in some regimes, not competitive decoder candidates.

The initial sweep's opportunity is small on runs and pattern: the second scan
adds only 122 and zero moves respectively. The 124,670-step runs reference has
45,652 paid steps; the sweep variants change that count to 45,668 and 45,658.
Text's reference has 1,476,092 paid steps, versus 1,476,187/1,476,153 after sweeps.
Random and records remain entirely free. Thus avoiding initial scheduling work
is materially different from eliminating the residual paid induction.

## Memory

Capacity includes geometry, grammar, current ready queues, waiters, used-band
metadata and input run vectors at termination; it is an allocation-capacity
account, not a lifetime peak. The two public sweep counters add 16 product bytes.
The largest text terminal capacity is 48,859,022 reference bytes versus
45,248,610/45,063,506; random is 84,352,800 versus 67,551,120/67,550,096.
Fresh-process VmHWM (KiB), with equal corpus/oracle acquisition included:

| Family | Reference | One sweep | Two sweeps | OpenCells |
| --- | ---: | ---: | ---: | ---: |
| text | 81,908 | 79,788 | 78,084 | 40,640 |
| runs | 14,184 | 14,480 | 14,384 | 4,124 |
| pattern | 77,120 | 77,132 | 77,120 | 52,380 |
| random | 92,136 | 69,432 | 69,192 | 14,692 |
| records | 94,020 | 70,460 | 70,328 | 16,012 |

These are one observation per arm/family, not confidence intervals or a memory
acceptance result. Full logs and exactness rows accompany `data/rss-summary.tsv`.

## Composition with the immutable readiness primitive

After preserving the first screen, Appendix A was frozen at `2bd2feee1`.
`src/dedup.rs` is byte-for-byte the independent candidate at
`9eb2b551ef09d4c98d73ec473d40d7a67f3dbea6` on
`research/rauzy-ready-dedup`. It reuses evaluated events and coalesces same-step
participant/fresh/waiter notifications. Its mechanism and files were not changed.
`src/combined.rs` adds only the initial sweeps to that fixed component; the sweep
passes its already evaluated event into that component's existing `step` API.
Code, binary and environment were pinned at `a5d57ba70` before measurement.
The separate `combined` binary compares reference, dedup-only, one/two composed
sweeps and OpenCells. It uses the same five families and charges the same complete
C+E, plus a matched dedup-only control to isolate the value of initial sweeps.
This is exploratory composition on already seen fixtures, not new held-out data.

The additional 159,032 exhaustive and 336 deterministic composed outputs pass;
all 12 crate tests pass. All 1,100 composed-screen timed outputs and 220 separate
RSS outputs match Plain. No unsafe or root dependency changes were introduced.

| Family | Combined1 / reference | Combined2 / reference | Combined1 / dedup | Combined2 / dedup |
| --- | ---: | ---: | ---: | ---: |
| text | 0.626362 | 0.596672 | 0.772731 | 0.713883 |
| runs | 0.640509 | 0.689667 | 0.916321 | 0.917730 |
| pattern | 0.570260 | 0.595847 | 1.002364 | 1.022943 |
| random | 0.251737 | 0.227080 | 0.321285 | 0.302245 |
| records | 0.250189 | 0.236301 | 0.311195 | 0.293922 |

Both combined arms satisfy the frozen ratio conditions against the original
reference and against dedup-only. **The frozen timing verdict is UNRESOLVED for
both:** reference/dedup-only runs control max/min spreads are 1.543/1.613, and
pattern's dedup-only spread is 1.285, exceeding Appendix A's 1.25 cap. The other
seven control cells are within that cap. Exactness, execution and counts remain
valid evidence; no unchanged rerun or relaxed control bound rehabilitates timing.
The raw tables, separate C/E totals, paired ratios, capacity and controls are in
`data/combined/`. Fresh-process VmHWM (KiB) preserves the intermediate component's memory cost:

| Family | Reference | Dedup-only | Combined1 | Combined2 | OpenCells |
| --- | ---: | ---: | ---: | ---: | ---: |
| text | 81,928 | 89,652 | 78,136 | 78,100 | 40,656 |
| runs | 14,248 | 13,608 | 13,608 | 13,608 | 4,148 |
| pattern | 77,140 | 77,140 | 77,140 | 77,140 | 52,400 |
| random | 92,220 | 97,336 | 69,456 | 69,136 | 14,712 |
| records | 94,056 | 99,424 | 70,508 | 70,392 | 16,032 |

The composition reduces observed peaks on text/random/records, including the
increase seen in dedup-only. This is one fresh-child observation per cell with
common acquisition included, not repeated memory qualification. This closes the initial-sweep implementation and its
concrete composition; target qualification and production remain outside scope.

## Reproduce and continue

From the repository root:

```sh
RUSTUP_AUTO_INSTALL=0 cargo test --release --locked --manifest-path research/permutation-constructor-probes/rauzy-initial-sweep/Cargo.toml
RUSTUP_AUTO_INSTALL=0 cargo build --release --locked --manifest-path research/permutation-constructor-probes/rauzy-initial-sweep/Cargo.toml
taskset -c 2 research/permutation-constructor-probes/rauzy-initial-sweep/target/release/rauzy-initial-sweep INPUT.bz2 5
python3 research/permutation-constructor-probes/rauzy-initial-sweep/summarise.py
```

For an independent RSS observation, start a fresh process with repeat count 1
and the final argument `reference`, `sweep1`, `sweep2`, or `open`. Fixture paths
and hashes are in the environment receipt. Preserve checked-in raw observations;
write any new screen to a separate location with its own pre-data rule.

For the composed screen, build `--bin combined` with the same manifest, run
`target/release/combined INPUT.bz2 5`, and use `summarise_combined.py`. Its optional
single-arm arguments are `reference`, `dedup`, `combined1`, `combined2`, and `open`.

This bounded implementation is complete. Additional dense passes have little
remaining opportunity on the original losing regimes. Readiness composition is
now executable and measured, with the invalid timing screen preserved. The next
independent lever is the run-end bootstrap operation after its contribution and
ownership permit composition; it is not included here. A fresh stable-control or
target-machine comparison needs its own pre-data contract and ordinary authority.
No new hardware experiment or unchanged rerun was queued.
