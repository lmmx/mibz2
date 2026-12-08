# The fully paid pool on Wikidata x4

Investigation `decoder-composition--fully-paid-pool-x4`. Registered 8 December 2026, **before any
timing**, on the owner's request in
[recovering the broader research direction](../../../docs/journal/2026-12-08-recovering-the-broader-research-direction.md)
(section 8): establish the matched, fully paid performance of the pooled, lent architecture on
Wikidata x4, with construction and traversal information restored, beside the partially idealised
cells and the shipped control. Diagnostic only: no production path, adoption or release gate
changes.

## Question

The whole-block pool's 99.97 ms cell (`../oracle-crossing-composition/pool/`) and every pool
diagnostic since had **construction and codes and order supplied**; only scanning, MTF/RLE2,
RLE1, CRC and delivery were real. The one fully paid pool measurement (#2793,
`bench-pooled-division-i9`) was on Wikidata x1, through a different consumer. So nobody knows the
fully real pool's wall on the primary workload, nor how it compares with the fully real stream
decoder under the same lent-output contract. This run measures it, and prices what restoring
construction and codes and order costs each architecture.

## Arms

Ten requested threads everywhere; every arm folds every delivered byte with the same consumer
(a wrapping sum of 8-byte words). "Lent" means the consumer reads each block where the decoder
holds it (`BufRead::fill_buf` on the stream decoder; the pool's sink by reference); nothing is
copied out.

| arm | decoder source | scanning | construction, codes and order | timed path |
|---|---|---|---|---|
| `SCa0nL` | pin, research oracle build | supplied | supplied | stream, lent (lead 10's 78.4 ms floor) |
| `PCa0nL` | pin, research oracle build | real, on the pool | supplied | pool, 9 workers, lent (the 99.97 ms cell) |
| `RL` | pin, no oracle | real | real | stream, lent |
| `PRL` | pin, no oracle | real, on the pool | real | pool, 9 workers, lent |
| `SH` | v0.5.24 | real | real | stream, `Read` into a 256 KiB buffer (the shipped default) |
| `SHL` | v0.5.24 | real | real | stream, lent |
| `PSHL` | v0.5.24 | real, on the pool | real | pool, 9 workers, lent |

The oracle arms run MTF/RLE2 real without the per-byte count and skip the unread scratch copy,
exactly as in the pool and pool8 runs. The real arms have **no research oracle compiled in**
(`real/Cargo.toml`: only `pooled-division`), so their scanning, construction, codes and order,
MTF/RLE2, RLE1 and CRC are the decoder's own work inside the clock.

**Why two decoder sources.** The partially idealised cells ran on a research branch whose root
crate (the pin, `research/oracle-crossing-pool8` 7e477d58) predates v0.5.24's guarded A6a V2 output
stage. `RL` and `PRL` share that source with `SCa0nL` and `PCa0nL`, so restoring construction and
codes and order is the only difference within each architecture. v0.5.24 (a62c6de6, the shipped
release, which also carries the pool under `pooled-division`) gives the shipped default and the
same pool-against-stream comparison on today's decoder. The harness extracts v0.5.24 unmodified
with `git archive` under `target/` and builds the same real child against it (`Cargo.shipped.lock`).

## Proof that the pool ran as the pool

The pool's chain hands the whole input to the stream decoder on anything it does not accept, so a
fallback would silently time the stream decoder. The oracle pool arm keeps pool8's guards (the
oracle's scan and construction counts). Each real pool child, outside the clock, walks every
stream's items to find the exact block starts and requires the pool finder's candidates to equal
them; with the candidates exactly the blocks, every block the chain meets is a candidate. Every
real child also hashes its own arm's path in an untimed check pass and requires its fold to equal
the timed fold.

## Frozen contract

As the pool8 run: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`,
clean checkout at the ready pin; Wikidata x4 (838,800,784 decoded bytes) against libbzip2; a fresh
process per child; an untimed hashed record pass, the timed decode, an untimed hashed check pass;
memory-controller bytes and system-wide cycles and reference cycles around the timed decode only.
12 complete paired rounds, arm order from `random.Random(20261208 + round)`, per-child timeout
180 s. One attempt; measurement cap 2,400 s.

## Frozen decision rule (`physical.py score`)

**VOID** on an incomplete grid, a failed or timed-out child, output different from libbzip2, an
invalid wall, a pool arm whose timed path is not nine pool workers or whose candidates are not the
blocks, a reader copy-out count wrong for the arm, an oracle arm whose supplied information is
missing, replayed with fallback or not skipped as registered, a real arm built from the wrong
source, differing decoder plans within one build, arms disagreeing on the block count, an
unreadable package temperature, or an arm whose median package temperature differs from `PRL`'s
by more than 5 C.

**Primary verdict, on the pin (matched to the partially idealised cells):** `PRL` against `RL`,
paired ratio of walls with its 95% interval: **POOL-FASTER** if wholly below 1, **POOL-SLOWER** if
wholly above, else **POOL-UNRESOLVED**. **Secondary verdict, on v0.5.24:** the same rule on `PSHL`
against `SHL`. Beside each, the pool arm **CROSSES** if its median is at most 83.88 ms and at
least 8 of 12 rounds are; otherwise **NO-CROSSING**.

**Reported, never a verdict:** every arm's median, range, throughput, margin to 83.88 ms, rounds at
or under it, effective clock, process CPU and peak RSS, and memory-controller bytes per decode;
paired ratios and millisecond and DRAM differences for `PRL/RL`, `PSHL/SHL`, `PRL/PCa0nL` and
`RL/SCa0nL` (the cost of restoring construction and codes and order on each architecture),
`PCa0nL/SCa0nL`, `SH/SHL` (lending's gain on the shipped decoder), `RL/SHL` and `PRL/PSHL` (the pin
against v0.5.24), `PRL/SH` and `PSHL/SH` (the fully real pool against the shipped default).

## Running it

Workstation: `just submit bench-fully-paid-pool-x4` at the ready pin. Local smoke:
`python3 research/composition-probes/fully-paid-pool-x4/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/fully-paid-pool-x4/test_physical.py`.
