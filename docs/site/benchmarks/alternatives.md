---
description: "A mibz2 release beside the other bzip2 decoders on one physical machine: decoded GB/s by worker count, corpus and output contract, with 95% intervals."
hide:
  - navigation
  - toc
---

# Alternatives

How fast does each bzip2 decoder unpack the same file, given the same number of workers?

## On the i9 { #i9-competitors }

--8<-- "docs/generated/competitors.md"

**Streaming** reads every byte of the output through the decoder's reader, or a program's
pipe, and hashes it. **Whole output** fills one buffer. The two are never compared with each
other. There is no command-line comparison: mibz2 is a library and ships no program.

In the matrix, each square is mibz2's throughput against the **fastest other decoder** in that
test, given the same number of workers. Grey means that the 95% interval can't separate them. A
clear lead is an interval wholly above the rival's throughput and at least 5% on average. A matched
win is the same against any one decoder. Every figure is the geometric mean of the rounds, and the
decoders took turns within each round.

Four decoders have one thread only: libbzip2, libbz2-rs, bz2ngrs and bz2ng. They are ranked at 1
worker and nowhere else, and the chart draws them as dashed levels.

## On CI runners { #competitors-on-ci }

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at
1, 2 and 4 threads. They can't be read against the i9's figures above.

<div id="alternatives-hero" data-src="../../assets/alternatives.json" markdown>
Loading the chart…
</div>

On a shared CI runner: mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the
same rounds on one runner ([methodology](index.md)). A ratio above 1× is the alternative
taking longer (or more memory) than mibz2: there, mibz2 is faster. These are
decoder-level results; end-to-end pipeline results are in
[wikidata-pq's tracker](https://lmmx.github.io/wikidata-pq/guide/bench-history/).

| decoder | what runs | threads |
|---|---|---|
| pbz2 | Soof Golan's Rust decoder: `DecoderReader`, or `ParallelDecoder::with_threads` | block-parallel |
| lbzip2 | the C program: `lbzip2 -dc -n T`, read through a pipe | block-parallel |
| indexed_bzip2 | C++, from Python: `IndexedBzip2File(path, parallelization=T)` (`bench/ib.py`; the interpreter's start left out) | block-parallel |
| fbz | Answer.AI's Rust decoder: `fbz::Reader`, `threads: T` | block-parallel |
| lbzip2-rs | the `lbzip2` crate (pure Rust): `StreamingBz2Read`, on the CPUs it may run on (it takes no thread count) | block-parallel |
| libbzip2 | the reference C library, 1.0.8: the `bzip2` crate's bundled source, `MultiBzDecoder` (as `bzip2 -dc` and Python's `bz2` decode) | single-threaded |
| libbz2-rs | libbz2-rs-sys, the pure-Rust port of libbzip2, through the `bzip2` crate 0.6 | single-threaded |
| bz2ngrs | Softleif's safe-Rust port of bz2-ng, at a pinned commit: `DecompressReader` | single-threaded (one thread a stream) |
| bz2ng | bz2-ng's C, at a pinned commit: its `bzip2 -dc`, read through a pipe (the reference bz2ngrs ports) | single-threaded |

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and
bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are
their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with
dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the
kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly
timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse
BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in
that table only, never in the chart. Its build and walk happen inside one call, so it
shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a
different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column
byte (lbzip2's packing). The table says which phase a whole-decoder difference comes
from ([the study](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm
stands for them); and bz2k, mibz2's own prototype, which it replaced.

--8<-- "docs/generated/alternatives.md"
