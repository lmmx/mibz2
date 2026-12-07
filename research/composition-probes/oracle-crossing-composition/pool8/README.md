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
