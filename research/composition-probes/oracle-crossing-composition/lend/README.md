# Does lending decoded blocks, instead of copying them out, widen the crossing?

Part of investigation `decoder-composition--oracle-crossing-composition`. Registered 7 December
2026, **before any timing**. Diagnostic oracle screen: no production path, adoption or release
gate changes, and no public API decision (the lending path used here is `BzReader`'s existing
`BufRead::fill_buf`, already public).

## Question

Every oracle-crossing child so far consumed its timed decode through `Read::read` into a 256 KiB
buffer, so the in-order reader copied all 838,800,784 decoded bytes out of each block, on one
thread. The older floor run measured that delivery copy at about 48 ms serial
(`docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/README.md`). `BzReader`
already lends each decoded block without copying through `BufRead::fill_buf` (`src/read.rs`,
`StreamDecoder::read_block`), and the delivery-copyout census measured lending cutting light
delivery-plus-consumer time to 0.48x warm (`docs/journal/2026-11-24-algorithm-level/delivery/README.md`).

The real-MTF run (`../mreal/`) crossed at 82.75 ms with about 1.1 ms of margin. This run asks,
with the same oracles, how much margin the copy-out costs:

| arm | ideal parts | walk | timed consumer |
|---|---|---|---|
| `SCa0` | S, C | codes and order, scratch copy skipped | `Read` into 256 KiB, fold every byte (**control**) |
| `SCa0L` | S, C | the same | `fill_buf`/`consume`, fold every byte in the lent block |
| `SCMa0` | S, C, M | codes and order, scratch copy skipped | `Read`, fold |
| `SCMa0L` | S, C, M | the same | `fill_buf`, fold |

Both consumers read every decoded byte once (a wrapping sum of 8-byte words), so both pay for
touching the output; the lending twin skips only the copy. Earlier runs discarded the bytes into
`io::sink()`, so this run's copying arms are not directly comparable with their medians.

What it measures is **delivery through the block API**, not a `Read` result: a win here is
"10 GB/s through the block API" if it crosses, and the existing measurement contract is unchanged.

## Implementation

`src/main.rs` is the real-MTF child (`../mreal/src/main.rs` at `d8425ffa`) with these four arms
and a timed decode that consumes through `Read` or `BufRead` and folds every byte; the hashed
check pass is unchanged. Each child asserts that the timed decode delivered the reference byte
count and that the reader copied every byte (copying arms) or none (lending arms). The root crate
is unchanged from `c0c818ef` (Miri and Test's rust job passed there).

VM smoke at the registering head (2 vCPU, smoke corpus, Rust 1.97 offline, no `perf`; not
evidence of time): three rounds, all four arms libbzip2-identical, copying arms' readers copying
all 1,853,616 B and lending arms' none, every arm skipping the scratch copy.

## Frozen contract

As the real-MTF run's: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`,
clean checkout at the ready pin; Wikidata x4 against libbzip2; fresh process per child,
`BzReader::parallel(data, 10)` unpinned (8 lazy workers), record pass, timed decode, hashed check
pass; memory-controller bytes around the timed decode with per-child idle correction. 12 complete
paired rounds, arm order from `random.Random(20261210 + round)`, per-child timeout 180 s. One
attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the real-MTF run, plus: a lending arm whose reader copied any byte, or a copying arm
whose reader did not copy exactly the output. Every arm must skip the scratch copy. Missing or
multiplexed memory-controller readings leave bytes unmeasured, not void.

For each pair (`SCa0L` against `SCa0`, MTF/RLE2 real; `SCMa0L` against `SCMa0`, ideal):
**LEND-HELPS** if the paired 95% wall interval lies wholly below 1, **LEND-HURTS** if wholly above,
otherwise **LEND-UNRESOLVED**; the milliseconds saved and the byte difference are reported. Each
arm **crosses** if its median is at most 83.88 ms and at least 8 of 12 rounds are; its margin is
83.88 ms less its median. The outcome leads with the real-MTF pair and `SCa0L`'s crossing and margin.

## Running it

Workstation: `just submit bench-oracle-crossing-lend` at the ready pin. Local smoke:
`python3 research/composition-probes/oracle-crossing-composition/lend/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/lend/test_physical.py`.
