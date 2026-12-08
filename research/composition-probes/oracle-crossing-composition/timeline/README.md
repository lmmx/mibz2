# Scanner work or late delivery? The timeline of the real-scanning cell

Part of investigation `decoder-composition--oracle-crossing-composition` (decoder-composition
leads 1 and 10). Registered 7 December 2026, **before any timing**, with the counters and the rule
frozen first (owner and Dot, 08:35). Diagnostic only: no production path, adoption or release gate
changes, and no scanner swarm.

## Question

Restoring the real scanner into lead 10's faithful lending cell cost 71.35 ms: 149.87 ms against
78.52 ms, every round between 149.3 and 150.8 ms (`../realscan/findings.tsv`). That is the
wall-time cost of restoring scanning in this setup, not a stopwatch on Huffman decoding. Two
explanations point to different fixes:

- **scanner work**: the one scanner thread is busy for nearly the whole decode and workers wait
  because it has not finished their blocks; the lever is less or parallel scanning work;
- **late delivery**: the scanner is not the limit on its own; workers are starved while the
  scanner waits on something else (a free slot, input, its handoff), so the lever is the
  handoff.

Low scanner busy time does not by itself prove the second: what the scanner waited on, and
whether workers were starved at the same time, does. A pooled scan (the 26 November prototype,
#942, killed only because workers were then the binding station) is the mechanism this run
screens. Its screen here is optimistic, not a forecast: a pool still owes block discovery,
handoff and the tail from uneven blocks, which this run does not price.

## Arms

| arm | scanning | timeline over the timed decode |
|---|---|---|
| `SCa0nL` | supplied (lead 10's floor) | off |
| `SCa0nLt` | supplied | **level 2** |
| `Ca0nL` | real | off |
| `Ca0nLt` | real | **level 2** |

All four: construction and codes and order supplied, MTF/RLE2 real without the per-byte count,
the scratch copy skipped, blocks lent through `fill_buf` to a consumer that reads every byte. The
untraced twins price the timeline's own cost.

## Counters

The decoder's own timeline (`src/trace.rs`, feature `trace`), turned on only for the timed decode
of a traced arm (level 2: every mark timestamped on its own thread's buffer, and each worker's
thread CPU time and scheduler run-queue wait at its blocks' start and end). Kept marks, per thread:

- the scanner (`mibz2-scan`): `SlotWait`, `SlotGot`, `InputWait`, `InputGot`, `InputEnd`,
  `Issued`, `Enqueued`; its states are **scan** (SlotGot to Issued, input waits excluded),
  **send** (Issued to Enqueued), **slot** wait, **input** wait and other;
- each worker: `JobLock`, `JobGot`, `DecodeStart`, `DecodeEnd`, `Ready`; its states are
  **wait** for a job (JobLock to JobGot) and **work** (JobGot to Ready), with decode CPU time and
  run-queue wait from the level-2 fields;
- the reader (the consuming thread): `ReadWait` to `Taken` is waiting, the rest folding.

On the same timeline, per block: when the scanner issued it, when a worker took it, when it was
ready and when the reader took it. Effective clocks: system-wide `cycles` and `ref-cycles` around
the timed decode (perf, beside the memory-controller counters), as cycles / ref-cycles x 3.7 GHz.

The child is the real-scanning child (`../realscan/`, c5ebbad4) with these four arms; the root
crate is unchanged apart from enabling the existing `trace` feature in this probe's build.

VM smoke at the registering head (smoke corpus, no `perf`; not evidence of time): all four arms
libbzip2-identical, both traced arms' timelines complete (every block issued, taken, ready and
read). Eight scorer tests pass, including synthetic scanner-work and delivery timelines.

## Frozen contract

As lead 10's and the real-scanning run's: i9-10900K, baseline codegen environment, Rust 1.99.1,
`--locked --release`, clean checkout at the ready pin; Wikidata x4 against libbzip2; fresh
process per child, `BzReader::parallel(data, 10)` unpinned (8 lazy workers), record pass, timed
decode, hashed check pass. 12 complete paired rounds, arm order from
`random.Random(20261214 + round)`, per-child timeout 180 s. One attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the real-scanning run, plus: a child whose traced flag is wrong for its arm, or a
traced child whose timeline is unreadable or misses any block's issue, take or ready mark.
Missing perf readings leave bytes and clocks unmeasured, not void.

On `Ca0nLt`, medians over rounds. Worker starvation is the workers' summed job-wait time before
the scanner's last block was issued; each part of it is attributed to what the scanner was doing
at that moment.

- **SCANNER-WORK** if the scanner is scanning or sending for at least 0.85 of the wall and at most
  0.2 of worker starvation falls while it was doing anything else;
- **DELIVERY (… naming the scanner state)** if at least half of worker starvation falls while the
  scanner was not scanning or sending, and that time is at least 0.05 of (workers x wall);
- **MIXED** otherwise.

**Timeline overhead:** each traced arm against its twin by paired ratio; **PERTURBED** if either
upper bound exceeds 1.03 (reported, not void).

**Pool screen, optimistic:** the scanner's busy time plus the workers' summed work plus the
reader's folding time, in core-ms, over 10 cores. **FITS-OPTIMISTICALLY** if that is at most
83.88 ms, else **DOES-NOT-FIT**. Not a forecast; if it fits, discovery, handoff and the last
straggler must be priced before porting the pool.

Reported beside the class: the scanner's time per state, the workers' work, wait, decode CPU and
run-queue wait, the reader's busy and wait time, the median issue-to-take, take-to-ready and
ready-to-read lags, the tail after the last issue, the same decomposition for `SCa0nLt` (what the
workers do when every block is available at once), the four arms' walls and effective clocks.

## Running it

Workstation: `just submit bench-oracle-crossing-timeline` at the ready pin. Local smoke:
`python3 research/composition-probes/oracle-crossing-composition/timeline/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/timeline/test_physical.py`.
