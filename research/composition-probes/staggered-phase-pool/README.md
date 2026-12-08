# Does gating the pool's decode phase, with scan-ahead, make the same nine workers faster?

Investigation `decoder-composition--staggered-phase-pool` (mechanism `pool-decode-phase-gate`,
lease `hold/decoder-composition--staggered-phase-pool`), owner line I of
`frontier/claims/decoder-composition.toml` lead 0 (8 December 03:19Z). Registered 8 December
2026, **before any timing**. Diagnostic only: no production path, adoption or release gate
changes. Built on `research/oracle-crossing-pool8` at `e3707869` (its research copy of
`src/pooled.rs`, not master's, which the `pooled-buffer-affinity-i9` claim owns).

## Question

In the faithful lending cell with real scanning on the whole-block pool (`PCa0nL`: construction,
codes and order supplied, MTF/RLE2 real without the per-byte count, nine workers finding, reading
and decoding whole blocks, the calling thread verifying the chain and folding every byte), the
pool sits at about 100 ms on Wikidata x4 against the 83.88 ms destination. Its timeline
(`../oracle-crossing-composition/pooltrace/`, `pool8/`) found every worker saturated, the
per-block decode after Huffman reading costing 720 core-ms against the stream decoder's 564, and
2.6 GB of memory-controller traffic against 1.0 GB. Eight workers moved 0.5 GB less and did not
finish sooner: dropping a worker gave away the parallelism the relief would have repaid.

This keeps all nine workers busy and instead limits how many are in the decode phase at once.
**At most `k` of the nine workers decode at the same time; a worker that cannot have a decode
permit Huffman-reads the next candidate instead (up to `d` blocks ahead), and decodes them when a
permit comes back.** If the per-block inflation is concurrent residency of the decode phase,
fewer concurrent decoders should each run faster while the others do the lighter, sequential
Huffman reading, and the extra symbol buffers (up to `d + 1` per worker, about 1.8 MB each at
level 9) are the price. If the inflation is not residency, the gate only adds waits.

The arithmetic that sets `k`: Huffman reading is about 150 of 870 summed core-ms, so with nine
workers saturated the decode phase already averages about 7.5 concurrent workers. A gate at 7
binds mildly; a gate at 6 binds hard and only breaks even if each decode gets about 17% cheaper.
To reach 83.88 ms with nine workers the summed work has to fall by about 115 core-ms, roughly
the whole gap between the pool's decode (720) and the stream's (564).

| arm | pool | decode gate `k` | read ahead `d` |
|---|---|---:|---:|
| `PCa0nL` | nine workers, ungated (**the paired control**, `pool8`'s) | none | 0 |
| `PG7Ca0nL` | nine workers, gated (**primary**) | 7 | 1 |
| `PG6Ca0nL` | nine workers, gated (secondary) | 6 | 2 |

## Prior attempts (searched by operation)

- `oracle-crossing-composition/pool8` (7 Dec): eight workers against nine, WALL-UNRESOLVED,
  LESS-TRAFFIC. Fewer workers is not the same operation: here the worker count, the window and
  the threads stay, and only the phase mix changes.
- `oracle-crossing-composition/pooltrace` (7 Dec): no allocation, pile-up or delivery flag;
  named no buffer or window change. Nothing there tested phase concurrency.
- frontier/dead-ends.tsv, `tighter READY_BYTES / SLOTS_PER_THREAD (delivery-l3-working-set)`:
  capping the ready queue of the stream decoder never bound and only added slot waits. That cap
  limited finished blocks waiting for delivery; this gate limits blocks being decoded, in the pool.
- `pooled-buffer-affinity-i9` (live, owner patch): which worker last wrote a recycled output
  buffer. Independent of this gate, built on master's `src/pooled.rs`; neither run includes the
  other's change.
- 24 November pooled-scan K1 (`docs/journal/2026-11-24-algorithm-level/`): named a slack-only
  hybrid scan-ahead as a next step for the stream decoder's scanner; never built. This is a
  scan-ahead inside the pool's workers, not a scanner thread.

## Implementation

- `src/pooled.rs` (on this research branch only) gains `decode_pooled_gated(data, threads,
  workers, gate, ahead, sink)`. Gate 0 runs the original worker loop unchanged
  (`decode_pooled_with` now calls it with gate 0), so the control is byte-for-byte the pool8
  control. A gated worker (`worker_gated`) splits the loop into a read step (`read_one`: Huffman
  symbols into a block it holds, or the candidate's `None` posted at once, exactly as before) and
  a decode step (`decode_one`: production's `decode_owned` with the worker's `OpenCells`, the
  output buffer popped from the shared free list at decode time, the symbol buffer kept for the
  next read). Permits are a counter under a mutex with a condition variable.
- Progress: a worker holding read blocks never waits for the window; it reads ahead only a
  candidate already inside the window, and otherwise waits for a permit. Permits are held only
  across a decode, which waits on nothing, so the base block always reaches a decoder.
  `halt` wakes permit waiters as well.
- Exactness: the gated path shares the original's chain, fallback and false-candidate handling.
  The library test `false_candidates_stay_exact` runs every false magic case (a magic every 97th
  bit) and a truncated input against `decode_parallel` for gates 0, 1, 2 and 3 with read-ahead 0
  to 8, and checks that no gate was ever exceeded.
- The child (`src/main.rs`) is `pool8`'s with its arms replaced by the table above and no traced
  arms; `physical.py`, `physical.sh` and `test_physical.py` are `pool8`'s with these arms, a new
  recipe name and seed, and the decision rule below.

## Frozen contract

As `pool8`: i9-10900K, 10 cores / 20 CPUs unrestricted, baseline codegen environment, Rust
1.99.1, `--locked --release`, fat LTO, one codegen unit, clean checkout at the ready pin;
Wikidata x4 (838,800,784 B out) compared with an independent libbzip2 decode; a fresh process per
child, ten threads, record pass, timed decode, hashed check pass; memory-controller bytes and
system-wide cycles and reference cycles around the timed decode. 12 complete paired rounds, arm
order from `random.Random(20261208 + round)`, per-child timeout 180 s. One attempt; measurement
cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as `pool8`, plus a pool arm whose timed path does not name its own gate.

Per gated arm against `PCa0nL`, untraced, medians over 12 paired rounds:

- wall: **FASTER** if the paired 95% ratio interval lies wholly below 1, **SLOWER** if wholly
  above, else **WALL-UNRESOLVED**;
- memory-controller bytes: **LESS-TRAFFIC** / **MORE-TRAFFIC** / **TRAFFIC-UNRESOLVED** by the
  paired difference's 95% interval against 0 (**TRAFFIC-UNMEASURED** without readings);
- rounds at or below 83.88 ms, counted.

`PG7Ca0nL` is the primary: the investigation's verdict is its wall class. `PG6Ca0nL` is reported
beside it and never promoted. Peak RSS (each child's `maxrss_kib`) is reported for the price of
the extra symbol buffers.

**What follows.** Primary FASTER: residency of the decode phase is a lever worth a paid
production design (a gate in the default pool, then real construction). Primary
WALL-UNRESOLVED or SLOWER with LESS-TRAFFIC: phase concurrency moves bytes, not time, as `pool8`
found for worker count, and the +27% per-block inflation is not residency; the next question
is then lead 0's diagnose (a) by counters, not another schedule. SLOWER without less traffic:
the gate only adds waits.

## Running it

Workstation: `just submit bench-staggered-phase-pool` at the ready pin. Local smoke:
`python3 research/composition-probes/staggered-phase-pool/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/staggered-phase-pool/test_physical.py`
and `cargo test --release --features pooled-division --lib pooled`.

## Result (i9, 8 December 04:48Z)

Bundle `staggered-phase-pool/run-20261208T044811Z.tar.gz` on the evidence branch (sha256
050abd0a…dd1147d, evidence 8d7049e0; pin 63e6b219, Test and Miri green there before the ready
tag). The frozen scorer, re-run from the bundle, reproduces its outcome:
**VALID: primary PG7Ca0nL SLOWER, MORE-TRAFFIC** (`findings.tsv`).

- Gate 7, one block ahead: 115.31 ms against 99.29 ms, paired ratio 1.1223 [1.0638, 1.1840];
  memory-controller bytes up 0.421 GB per decode [0.184, 0.658] (3.209 against 2.619 GB).
- Gate 6, two ahead (secondary): 125.40 ms, 1.2183 [1.1597, 1.2798]; up 0.323 GB [0.094, 0.551].
- No round of any arm at or below 83.88 ms. Clock 4.905 GHz and package 32 C in every arm.
- Price of the extra symbol buffers: peak RSS 650.5 MiB ungated, 661.9 at gate 7, 666.0 at gate 6
  (median `maxrss_kib`). Whole-process user CPU is flat (7.86, 7.83, 7.78 s, every pass
  included), so the gate removed no work: the wall rose because workers waited at the gate.

**Reading.** Limiting how many workers decode at once does not make each decode cheap enough to
repay the waiting, and it adds traffic rather than removing it: symbols read ahead are written,
evicted and read back before their decode. Together with `pool8` (one worker fewer: less traffic,
flat wall), schedule changes at the pool's phase boundary have not touched the +27% per-block
decode inflation. The next question is lead 0's diagnose (a): per-block counters, pool against
stream at equal workers, before another schedule.
