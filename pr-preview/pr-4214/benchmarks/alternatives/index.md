# Competitor comparison

How fast does each bzip2 decoder unpack the same file, given the same number of workers?

## On the i9

mibz2 0.5.41 beside lbzip2 2.5 · Intel Core i9-10900K, 10 cores, 20 threads · 30 December 2026 · [records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-30-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.41>)

**Only lbzip2 has been timed beside mibz2 on this machine so far**, streaming one file at eight worker counts. The other decoders, the other files and whole output are next, at every count from 1 to 20. Until then they show as not run, and [CI's runs](<https://lmmx.github.io/mibz2/pr-preview/pr-4214/benchmarks/ci/#competitors-on-ci>) compare all ten decoders.

### Scaling against alternatives

The scaling chart needs JavaScript. Its figures are in the records above.

Test [**1 worker****1/1 clear lead**1/1 matched win](<#i9-bars>) [**2 workers****1/1 clear lead**1/1 matched win](<#i9-bars>) [**4 workers****1/1 clear lead**1/1 matched win](<#i9-bars>) [**8 workers****1/1 clear lead**1/1 matched win](<#i9-bars>) [**10 workers****1/1 clear lead**1/1 matched win](<#i9-bars>) [**12 workers****1/1 clear lead**1/1 matched win](<#i9-bars>) [**16 workers****1/1 clear lead**1/1 matched win](<#i9-bars>) [**20 workers****1/1 clear lead**1/1 matched win](<#i9-bars>)

Streaming

Wikidata JSON 210 MB [**\+1,094%****\#1 / 2***vs* lbzip2](<#i9-bars>) [**\+1,015%****\#1 / 2***vs* lbzip2](<#i9-bars>) [**\+960%****\#1 / 2***vs* lbzip2](<#i9-bars>) [**\+1,172%****\#1 / 2***vs* lbzip2](<#i9-bars>) [**\+1,190%****\#1 / 2***vs* lbzip2](<#i9-bars>) [**\+1,023%****\#1 / 2***vs* lbzip2](<#i9-bars>) [**\+986%****\#1 / 2***vs* lbzip2](<#i9-bars>) [**\+960%****\#1 / 2***vs* lbzip2](<#i9-bars>)

Source text not run

Binary records not run

Random bytes not run

7-byte pattern not run

One byte repeated not run

Random-length runs not run

Whole output

Wikidata JSON 210 MB not run

Source text not run

Binary records not run

Random bytes not run

7-byte pattern not run

One byte repeated not run

Random-length runs not run

**Streaming** reads every byte of the output through the decoder's reader, or a program's pipe, and hashes it. **Whole output** fills one buffer. The two are never compared with each other. There is no command-line comparison: mibz2 is a library and ships no program.

lbzip2, indexed\_bzip2 and bz2ng run as separate programs, and the harness adds up to 10 ms to their streaming times on Wikidata. That is at most about 2% of lbzip2's time, and always in mibz2's favour.

In the matrix, each square is mibz2's throughput against the **fastest other decoder** in that test, given the same number of workers. Grey means that the 95% interval can't separate them. A clear lead is an interval wholly above the rival's throughput and at least 5% on average. A matched win is the same against any one decoder. Every figure is the geometric mean of the rounds, and the decoders took turns within each round.

Four decoders have one thread only: libbzip2, libbz2-rs, bz2ngrs and bz2ng. They are ranked at 1 worker and nowhere else, and the chart draws them as dashed levels.

**On CI:** all ten decoders are also compared on master's latest commit, on a shared runner at up to 4 threads. Those are separate measurements, on [CI evidence](<https://lmmx.github.io/mibz2/pr-preview/pr-4214/benchmarks/ci/#competitors-on-ci>).

## What each decoder is

| decoder | what runs | threads |
| --- | --- | --- |
| pbz2 | Soof Golan's Rust decoder: `DecoderReader`, or `ParallelDecoder::with_threads` | block-parallel |
| lbzip2 | the C program: `lbzip2 -dc -n T`, read through a pipe | block-parallel |
| indexed\_bzip2 | C++, from Python: `IndexedBzip2File(path, parallelization=T)` (`bench/ib.py`; the interpreter's start left out) | block-parallel |
| fbz | Answer.AI's Rust decoder: `fbz::Reader`, `threads: T` | block-parallel |
| lbzip2-rs | the `lbzip2` crate (pure Rust): `StreamingBz2Read`, on the CPUs it may run on (it takes no thread count) | block-parallel |
| libbzip2 | the reference C library, 1.0.8: the `bzip2` crate's bundled source, `MultiBzDecoder` (as `bzip2 -dc` and Python's `bz2` decode) | single-threaded |
| libbz2-rs | libbz2-rs-sys, the pure-Rust port of libbzip2, through the `bzip2` crate 0.6 | single-threaded |
| bz2ngrs | Softleif's safe-Rust port of bz2-ng, at a pinned commit: `DecompressReader` | single-threaded (one thread a stream) |
| bz2ng | bz2-ng's C, at a pinned commit: its `bzip2 -dc`, read through a pipe (the reference bz2ngrs ports) | single-threaded |
