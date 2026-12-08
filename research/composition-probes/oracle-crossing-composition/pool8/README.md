# Eight pool workers against nine

Part of investigation `decoder-composition--oracle-crossing-composition`. Registered 7 December
2026, **before any timing** (owner, 09:49). Diagnostic only: no production path, adoption or
release gate changes.

## Question

The pool's timeline (`../pooltrace/findings.tsv`) cleared buffers, the window and delivery, and
found its nine workers nearly saturated: the same per-block decode costing about 27% more than the
stream decoder's workers do, beside 1.6 GB more memory traffic. That comparison was across runs
and layouts, and its traced interval was wide, so it is a lead, not an attribution. One change,
paired against the pool: **eight pool workers instead of nine, the delivering thread unchanged.**
The result looked for is eight doing the same decode faster despite one fewer worker, with less
traffic. Eight moving less traffic with flat or worse wall time would say the memory relief did not
repay the lost parallelism.

| arm | pool workers | timeline |
|---|---|---|
| `PCa0nL` | 9 (**the paired control**, `../pool/`'s and `../pooltrace/`'s pool) | off |
| `P8Ca0nL` | 8 | off |
| `PCa0nLt` | 9 | level 2, with the buffer counters |
| `P8Ca0nLt` | 8 | level 2, with the buffer counters |

All four: construction and codes and order supplied, MTF/RLE2 real without the per-byte count,
the calling thread verifying the chain, delivering and folding every byte, ten requested threads.
The pool's window is four blocks a worker, so eight workers also hold 32 in flight rather than 36:
that is part of what "eight workers" means in this design, not a second change.

## Implementation

The root crate is the pool timeline's (`../pooltrace/`, ba6faa7d), unchanged. `src/main.rs` is its
child with these four arms; the eight-worker arms pass `workers = 8` to
`mibz2::pooled::decode_pooled_with`, and every child records its layout and timed path.

VM smoke (smoke corpus, no `perf`; not evidence of time): all four arms libbzip2-identical, both
traced timelines complete. Five scorer tests pass.

## Frozen contract

As the pool timeline run: i9-10900K, baseline codegen environment, Rust 1.99.1,
`--locked --release`, clean checkout at the ready pin; Wikidata x4 against libbzip2; a fresh
process per child; memory-controller bytes and system-wide cycles and reference cycles around the
timed decode. 12 complete paired rounds, arm order from `random.Random(20261217 + round)`,
per-child timeout 180 s. One attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the pool timeline run, plus a pool arm whose timed path names the wrong worker count.

**The verdict uses the untraced arms only.** `P8Ca0nL` against `PCa0nL`: **EIGHT-FASTER** if the
paired 95% wall interval lies wholly below 1, **EIGHT-SLOWER** if wholly above, else
**WALL-UNRESOLVED**; and the paired memory-controller byte difference: **LESS-TRAFFIC** if its 95%
interval lies wholly below 0, **MORE-TRAFFIC** if wholly above, else **TRAFFIC-UNRESOLVED**
(**TRAFFIC-UNMEASURED** without readings).

**Explanation only, never the verdict:** traced eight against traced nine (summed decode and Huffman
reading time, the median block's decode, finished blocks held, window waits, the delivering thread's
busy time), and each traced arm's overhead against its untraced twin. No comparison is made with the
earlier stream run.

## Running it

Workstation: `just submit bench-oracle-crossing-pool8` at the ready pin. Local smoke:
`python3 research/composition-probes/oracle-crossing-composition/pool8/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/pool8/test_physical.py`.

## Result (i9, 7 December 10:36Z)

Bundle `oracle-crossing-pool8/run-20261207T103622Z.tar.gz` on the evidence branch (sha256
3b123857…d323d4; pin 7e477d58, Test and Miri green there before the ready tag, so the run is
eligible). The frozen scorer, re-run from the bundle, reproduces its outcome:
**VALID: WALL-UNRESOLVED, LESS-TRAFFIC** (`findings.tsv`).

- Eight workers against nine, untraced: 101.32 against 99.80 ms, paired ratio 1.0032
  [0.9776, 1.0295]. Neither arm reaches 83.88 ms in any round.
- Memory-controller bytes fall by 0.502 GB per decode [0.381, 0.622] (2.190 against 2.649 GB).
  Eight move less traffic with flat wall time, which the registration names as memory relief that
  did not repay the lost parallelism.
- Explanation only (traced arms): the summed decode falls from 720.0 to 649.1 core-ms and the
  median block's decode from 0.557 to 0.533 ms, but each worker's own decode stays near 80 ms
  (80.0 against 81.1) and its total work near 97 to 99 ms of a 102 to 104 ms traced wall. The
  ninth decoder does inflate the others, by about 11% of summed decode, yet every worker is
  saturated either way, so the wall stays where it is.
- The nine-worker arms replicate the pool (99.97 ms) and pool timeline (99.70 ms; decode 718.4,
  Huffman reading 149.7 core-ms) results at an eligible pin: 99.80 ms; 720.0 and 149.6 core-ms.
  This re-measures the pool's own wall and timeline. It contains no serial or supplied arm, so the
  pool registration's comparison with them stays an observation.

Contention from a ninth co-resident decoder explains a minority of the pool's per-block inflation:
eight workers still spend 649.1 core-ms on the rest of the decode against the stream decoder's
564.2 (+15%, across runs and layouts, so a lead, not an attribution).
