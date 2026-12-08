# Real scanning restored in the faithful lending cell

Part of investigation `decoder-composition--oracle-crossing-composition` (decoder-composition
leads 1 and 10). Registered 7 December 2026, **before any timing**. Diagnostic oracle screen: no
production path, adoption or release gate changes, and no public API decision.

## Question

Lead 10 measured the lowest production-faithful composed cell with MTF/RLE2 real: scanning and
Open construction ideal, codes and order supplied to the walk, the construction oracle's unread
scratch copy skipped, no `ideal-mtf` per-byte count, decoded blocks lent through
`BufRead::fill_buf` to a consumer that reads every byte. It ran at 78.39 ms, 12 of 12 rounds, a
measured margin of 5.49 ms (`../faithful/findings.tsv`). The method restores real work one handoff
at a time. Real codes and order have no producer yet (lead 8), and construction produces the codes,
so scanning is the one stage that can be restored now. The ideal-parts matrix found that scanning
and construction mask each other, so its cost here must be measured, not assumed:

| arm | ideal parts | scanning | timed consumer |
|---|---|---|---|
| `SCa0nL` | S, C | supplied (**control**, lead 10's faithful floor) | `fill_buf`, fold every byte |
| `Ca0nL` | C | **real** (the serial Huffman scanner) | the same |

Both arms walk the supplied codes and order, skip the scratch copy, run without the per-byte count
and consume through `fill_buf`.

## Implementation

The root crate is unchanged from the faithful pin `4203df92` (Test and Miri passed there).
`src/main.rs` is the faithful child with these two arms; the scanner's mode is set from the arm's
factors as in every earlier child, and the child asserts that the timed decode scanned every block
for real (`Ca0nL`) or replayed every one (`SCa0nL`).

VM smoke at the registering head (2 vCPU, smoke corpus, Rust stable offline, no `perf`; not
evidence of time): three rounds, both arms libbzip2-identical, `Ca0nL` scanning all four blocks
and `SCa0nL` replaying them, no reader or scratch copy, the count off in both. Seven scorer tests
pass.

## Frozen contract

As lead 10's: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`, clean
checkout at the ready pin; Wikidata x4 against libbzip2; fresh process per child,
`BzReader::parallel(data, 10)` unpinned (8 lazy workers), record pass, timed decode, hashed check
pass; memory-controller bytes around the timed decode with per-child idle correction. 12 complete
paired rounds, arm order from `random.Random(20261213 + round)`, per-child timeout 180 s. One
attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as lead 10 (failed child, output differing from libbzip2, incomplete grid, reader copying
any byte, scratch copy not skipped, plan differing, temperature more than 5 °C from the control's
median, a count setting wrong for the arm). Missing or multiplexed memory-controller readings
leave bytes unmeasured, not void.

`Ca0nL` against `SCa0nL`: **SCAN-COSTS** if the paired 95% wall interval lies wholly above 1,
**SCAN-FASTER** if wholly below, otherwise **SCAN-UNRESOLVED**; the median cost in milliseconds and
the byte difference are reported. Each arm **crosses** if its median is at most 83.88 ms and at
least 8 of 12 rounds are; its margin is 83.88 ms less its median. The outcome leads with the class
and cost, then `Ca0nL`'s median, rounds, crossing and margin, then whether the control replicated
its crossing. A control that does not cross makes the run uninformative about the margin, though
not void.

## Running it

Workstation: `just submit bench-oracle-crossing-realscan` at the ready pin. Local smoke:
`python3 research/composition-probes/oracle-crossing-composition/realscan/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/realscan/test_physical.py`.
