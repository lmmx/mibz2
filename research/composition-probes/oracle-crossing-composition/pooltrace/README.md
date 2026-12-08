# Where does the pool's time and memory traffic go?

Part of investigation `decoder-composition--oracle-crossing-composition`. Registered 7 December
2026, **before any timing**, with the counters and rule frozen first (owner and Dot, 09:33-09:35).
Diagnostic only: no production path, adoption or release gate changes; no added cores.

## Question

The whole-block pool recovered 70% of the restored scanning cost in the faithful lending cell
(99.97 ms against 150.41 ms serial and 78.53 ms supplied; `../pool/findings.tsv`) but moved
1.65 GB more per decode than the serial scanner. The optimistic screen said 73.08 ms; about 27 ms is
the gap to an ideal division of the work in a different layout, not all overhead. Before any
change, this run counts what happens to the pool's output and symbol buffers and how long its
finished blocks wait for in-order delivery, so that the next test changes one thing and is paired
against the pool itself:

- finished blocks piling up behind a slow one point to a tighter in-flight window, with the same
  nine workers;
- fresh allocation or growth points to reusing the buffer named (output or symbols, counted
  separately);
- the memory-controller counters, not these counts, decide whether such a change cuts DRAM
  traffic.

| arm | the pool's timed decode |
|---|---|
| `PCa0nL` | untraced (**the paired control**, `../pool/`'s pool arm) |
| `PCa0nLt` | the decoder's level-2 timeline over the timed decode, and the pool's buffer counters |

Both: construction and codes and order supplied, MTF/RLE2 real without the per-byte count, nine
workers finding, reading and decoding whole blocks, the calling thread verifying the chain,
delivering and folding every byte, ten threads.

## Counters

In `src/pooled.rs`, behind the research `trace` feature and counted only while the trace is on (the
control's build pays one relaxed load per mark): each worker marks its wait for a window slot
(`SlotWait` to `SlotGot`), its candidate (`JobGot`), its decode (`DecodeStart`, `DecodeEnd`, with
thread CPU time at level 2) and its result (`Ready`); the delivering thread marks its wait for the
next block in order (`ReadWait` to `Taken`). Workers are named `pool-N`. Counted beside them:
output buffers taken fresh or reused, bytes of output capacity freshly allocated or grown, buffers
recycled or dropped past the window, the most finished blocks (and bytes) held at once for in-order
delivery, results the chain passed, and **separately** symbol-buffer growths and their bytes.

From the timeline, per block: how long each finished block **waits** for delivery (`Ready` to
`Taken`): median, 90th percentile, maximum, the time-integral (mean blocks held over the decode) and
the time half the window or more stayed held, so that a short pile-up at the end and a queue full
for half the decode are told apart; decode duration percentiles; the workers' summed window wait;
the delivering thread's busy and waiting time; when the workers started (after discovery).

VM smoke (2 vCPU, smoke corpus, no `perf`; not evidence of time): both arms libbzip2-identical, the
traced timeline complete (every block taken, ready and delivered). Six scorer tests pass.

## Frozen contract

As the pool run: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`, clean
checkout at the ready pin; Wikidata x4 against libbzip2; a fresh process per child, ten threads,
record pass, timed decode, hashed check pass; memory-controller bytes and system-wide cycles and
reference cycles around the timed decode. 12 complete paired rounds, arm order from
`random.Random(20261216 + round)`, per-child timeout 180 s. One attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the pool run, plus: a traced child whose timeline misses any block's take, ready or
delivery mark, or whose pool counters are missing.

On `PCa0nLt`, medians over rounds (blocks = 1,724):

- **ALLOCATION-OUTPUT** if fresh output buffers are at least 10% of blocks;
- **ALLOCATION-SYMBOLS** if symbol-buffer growths are at least 10% of blocks;
- **PILE-UP** if on average at least half the window (18 blocks) is held finished, or the workers'
  summed window wait is at least 10% of (nine workers x wall);
- **DELIVERY** if the delivering thread is busy for at least 85% of the wall.

The next single change named, in this order: reuse output buffers; reuse symbol buffers; a tighter
in-flight window; relieve the delivering thread; else none named. **Timeline overhead:**
`PCa0nLt`/`PCa0nL` by paired ratio, **PERTURBED** if its upper bound exceeds 1.03 (reported, not
void). Each arm's wall and memory-controller bytes are reported beside.

## Running it

Workstation: `just submit bench-oracle-crossing-pooltrace` at the ready pin. Local smoke:
`python3 research/composition-probes/oracle-crossing-composition/pooltrace/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/pooltrace/test_physical.py`.
