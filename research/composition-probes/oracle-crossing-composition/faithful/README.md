# The production-faithful lending floor with MTF/RLE2 real

Part of investigation `decoder-composition--oracle-crossing-composition`; lead 10 of the
decoder-composition brief (owner-requested, 7 December night). Registered 7 December 2026,
**before any timing**. Diagnostic oracle screen: no production path, adoption or release gate
changes, and no public API decision.

## Question

The lowest composed cell with MTF/RLE2 real is copy-free supplied codes with lent delivery
(`SCa0L`, 80.81 ms in `../lend/`, replicated at 80.82 ms as lead 9's `AL`). Every such cell was
built with the `ideal-mtf` feature, whose AVX2 run fronts count each byte's run records
(`Runs::per`) after writing them. Production never makes that pass; it exists for the MTF/RLE2
oracle's record mode. Lead 6a's per-pass run priced it at 2.51 ms in the copying cell
(`SCa0n`/`SCa0` 0.970 [0.950, 0.990]; `research/composition-probes/mtf-rle2-handoff-split/perpass/`).
So 83.88 − 80.8 ms is only a lower bound on the time left for restoring real codes and order,
construction and scanning. This run measures the lending cell without the count:

| arm | ideal parts | per-byte count | timed consumer |
|---|---|---|---|
| `SCa0L` | S, C | yes, as every earlier cell (**control**) | `fill_buf`, fold every byte |
| `SCa0nL` | S, C | **no** (production-faithful MTF/RLE2) | the same |
| `SCMa0L` | S, C, M | not executed (records supplied) | the same |

All three skip the construction oracle's unread scratch copy and walk the supplied codes and
order. The hypothesis under test is that the count's cost transfers to lending, putting
`SCa0nL` near 78.3 ms; the run can say otherwise.

## Implementation

The root crate is the lending pin (`cf8801d3`) plus lead 6a's per-pass switch, ported verbatim
from `research/mtf-rle2-handoff-split` at `639bce20` (`ideal::mtf::set_per_pass`, and the gate on
`Runs::per` in `runs::front_avx2`); nothing else in the library changes. The switch defaults on,
so every existing build behaves as before. `src/main.rs` is the lending child with these three
arms; it turns the count off after the record pass, only for `SCa0nL`, so the record pass (which
reads `Runs::per`) is unchanged and the timed and check decodes run without it. Each child reports
its count setting.

VM smoke at the registering head (2 vCPU with AVX2, smoke corpus, Rust stable offline, no `perf`;
not evidence of time): three rounds, every arm libbzip2-identical, no reader copy, no scratch copy,
the count off in `SCa0nL` only. Seven scorer tests pass.

## Frozen contract

As the lending run's: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`,
clean checkout at the ready pin; Wikidata x4 against libbzip2; fresh process per child,
`BzReader::parallel(data, 10)` unpinned (8 lazy workers), record pass, timed decode, hashed check
pass; memory-controller bytes around the timed decode with per-child idle correction. 12 complete
paired rounds, arm order from `random.Random(20261212 + round)`, per-child timeout 180 s. One
attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the lending run (failed child, output differing from libbzip2, incomplete grid,
reader copying any byte, scratch copy not skipped, plan differing, temperature more than 5 °C
from the control's median), plus any child whose reported count setting is wrong for its arm.
Missing or multiplexed memory-controller readings leave bytes unmeasured, not void.

`SCa0nL` against `SCa0L`: **COUNT-INFLATES** if the paired 95% wall interval lies wholly below 1,
**REMOVAL-HURTS** if wholly above, otherwise **COUNT-UNRESOLVED**; the milliseconds saved and the
byte difference are reported. Each arm **crosses** if its median is at most 83.88 ms and at least
8 of 12 rounds are; its margin is 83.88 ms less its median. The outcome leads with `SCa0nL`'s
median, rounds, crossing and margin (the faithful floor), then the class, then faithful real
MTF/RLE2's median cost over `SCMa0L` under lending.

## Running it

Workstation: `just submit bench-oracle-crossing-faithful` at the ready pin. Local smoke:
`python3 research/composition-probes/oracle-crossing-composition/faithful/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/faithful/test_physical.py`.
