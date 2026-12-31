---
description: "A mibz2 release beside the other bzip2 decoders on one physical machine: decoded GB/s by worker count, corpus and output contract, with 95% intervals."
hide:
  - navigation
  - toc
---

# Competitor comparison

How fast does each bzip2 decoder unpack the same file, given the same number of workers?

## On the i9 { #i9-competitors }

--8<-- "docs/generated/competitors.md"

**Streaming** reads every byte of the output through the decoder's reader, or a program's
pipe, and hashes it. **Whole output** fills one buffer. The two are never compared with each
other. There is no command-line comparison: mibz2 is a library and ships no program.

lbzip2, indexed_bzip2 and bz2ng run as separate programs, and the harness adds up to 10 ms to their
streaming times on Wikidata. That is at most about 2% of lbzip2's time, and always in mibz2's favour.

Up to 10 workers, each decoder is held to one CPU a worker, each on a core of its own. Above 10 it may
use the whole machine. That matters most to mibz2's whole output: its fastest route needs both
hardware threads of every core, so it starts only above 10 workers here. Run without that limit,
mibz2 can take it at 10 workers too. Above 10 workers, its whole output is much faster
on Wikidata, somewhat faster on binary records, random bytes and the one-byte file, and slower on
source text, the pattern and the runs file.

In the matrix, each square is mibz2's throughput against the **fastest other decoder** in that
test, given the same number of workers. Grey means that the 95% interval can't separate them. A
clear lead is an interval wholly above the rival's throughput and at least 5% on average. A matched
win is the same against any one decoder. Every figure is the geometric mean of the rounds, and the
decoders took turns within each round.

Four decoders have one thread only: libbzip2, libbz2-rs, bz2ngrs and bz2ng. They are ranked at 1
worker and nowhere else, and the chart draws them as dashed levels.

**On CI:** all ten decoders are also compared on master's latest commit, on a shared runner at up to 4
threads. Those are separate measurements, on [CI evidence](ci.md#competitors-on-ci).

## What each decoder is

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
