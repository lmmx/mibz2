# Competitor comparison

How fast does each bzip2 decoder unpack the same file, given the same number of workers?

## On the i9

mibz2 0.5.42 beside pbz2 0.2.0, lbzip2 2.5, indexed\_bzip2 1.7.0, fbz 0.1.13, lbzip2-rs 0.5.13, libbzip2 1.0.8, libbz2-rs 0.2.5, bz2ngrs 6a92590, bz2ng 517948e · Intel Core i9-10900K, 10 cores, 20 threads · 31 December 2026 · records: [1](<https://github.com/lmmx/mibz2/tree/master/bench/competitors/2026-12-31-stream-pattern-onebyte-runs-0.5.42>), [2](<https://github.com/lmmx/mibz2/tree/master/bench/competitors/2026-12-31-stream-text-records-random-0.5.42>), [3](<https://github.com/lmmx/mibz2/tree/master/bench/competitors/2026-12-31-stream-wikidata-0.5.42>), [4](<https://github.com/lmmx/mibz2/tree/master/bench/competitors/2026-12-31-whole-pattern-onebyte-runs-0.5.42>), [5](<https://github.com/lmmx/mibz2/tree/master/bench/competitors/2026-12-31-whole-text-records-random-0.5.42>), [6](<https://github.com/lmmx/mibz2/tree/master/bench/competitors/2026-12-31-whole-wikidata-0.5.42>), [7](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-31-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.42>)

### Scaling against alternatives

The scaling chart needs JavaScript. Its figures are in the records above.

Test [**1 worker****10/14 clear leads**121/126 matched wins](<#i9-bars>) [**2 workers****12/14 clear leads**68/70 matched wins](<#i9-bars>) [**4 workers****11/14 clear leads**67/70 matched wins](<#i9-bars>) [**8 workers****10/14 clear leads**66/70 matched wins](<#i9-bars>) [**10 workers****10/14 clear leads**66/70 matched wins](<#i9-bars>) [**12 workers****11/14 clear leads**67/70 matched wins](<#i9-bars>) [**16 workers****11/14 clear leads**67/70 matched wins](<#i9-bars>) [**20 workers****12/14 clear leads**68/70 matched wins](<#i9-bars>)

Streaming

Wikidata JSON 210 MB [**\+293%****\#1 / 10***vs* bz2ng](<#i9-bars>) [**\+436%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+482%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+884%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+1,093%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+1,006%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+980%****\#1 / 6***vs* lbzip2](<#i9-bars>) [**\+962%****\#1 / 6***vs* lbzip2](<#i9-bars>)

Source text 16 MB [**\+84%****\#1 / 10***vs* bz2ng](<#i9-bars>) [**\+91%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+63%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+67%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+70%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+88%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+94%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+99%****\#1 / 6***vs* pbz2](<#i9-bars>)

Binary records 9.6 MB [**\+60%****\#1 / 10***vs* bz2ngrs](<#i9-bars>) [**\+88%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+63%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+27%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+35%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+28%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+30%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+31%****\#1 / 6***vs* pbz2](<#i9-bars>)

Random bytes 8.0 MB [**\+42%****\#1 / 10***vs* bz2ng](<#i9-bars>) [**\+79%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+56%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+27%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+35%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+22%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+23%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+24%****\#1 / 6***vs* pbz2](<#i9-bars>)

7-byte pattern 20 MB [**\+152%****\#1 / 10***vs* bz2ngrs](<#i9-bars>) [**\+173%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+86%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+47%****\#1 / 6***vs* lbzip2](<#i9-bars>) [**\+53%****\#1 / 6***vs* lbzip2](<#i9-bars>) [**\+48%****\#1 / 6***vs* lbzip2](<#i9-bars>) [**\+49%****\#1 / 6***vs* lbzip2](<#i9-bars>) [**\+51%****\#1 / 6***vs* fbz](<#i9-bars>)

One byte repeated 20 MB [**−20%****\#2 / 10***vs* pbz2](<#i9-bars>) [**−29%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−31%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−33%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−32%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−2%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−10%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−3%****\#2 / 6***vs* pbz2](<#i9-bars>)

Random-length runs 10 MB [**−6%****\#2 / 10***vs* pbz2](<#i9-bars>) [**−30%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−35%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−35%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−33%****\#2 / 6***vs* pbz2](<#i9-bars>) [**\+2%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+0.5%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+13%****\#1 / 6***vs* pbz2](<#i9-bars>)

Whole output

Wikidata JSON 210 MB [**\+117%****\#1 / 10***vs* bz2ng](<#i9-bars>) [**\+375%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+373%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+684%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+966%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+1,584%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+1,581%****\#1 / 6***vs* lbzip2](<#i9-bars>) [**\+1,554%****\#1 / 6***vs* lbzip2](<#i9-bars>)

Source text 16 MB [**\+61%****\#1 / 10***vs* bz2ng](<#i9-bars>) [**\+87%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+67%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+66%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+76%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+76%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+91%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+99%****\#1 / 6***vs* pbz2](<#i9-bars>)

Binary records 9.6 MB [**\+59%****\#1 / 10***vs* bz2ngrs](<#i9-bars>) [**\+88%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+53%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+24%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+34%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+38%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+33%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+33%****\#1 / 6***vs* pbz2](<#i9-bars>)

Random bytes 8.0 MB [**\+45%****\#1 / 10***vs* bz2ng](<#i9-bars>) [**\+71%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+56%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+27%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+34%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+37%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+38%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+39%****\#1 / 6***vs* pbz2](<#i9-bars>)

7-byte pattern 20 MB [**\+115%****\#1 / 10***vs* bz2ngrs](<#i9-bars>) [**\+103%****\#1 / 6***vs* lbzip2-rs](<#i9-bars>) [**\+68%****\#1 / 6***vs* lbzip2-rs](<#i9-bars>) [**\+22%****\#1 / 6***vs* lbzip2-rs](<#i9-bars>) [**\+31%****\#1 / 6***vs* lbzip2-rs](<#i9-bars>) [**\+7%****\#1 / 6***vs* lbzip2-rs](<#i9-bars>) [**\+0.4%****\#1 / 6***vs* lbzip2-rs](<#i9-bars>) [**\+6%****\#1 / 6***vs* lbzip2-rs](<#i9-bars>)

One byte repeated 20 MB [**−34%****\#3 / 10***vs* bz2ngrs](<#i9-bars>) [**\+9%****\#1 / 6***vs* pbz2](<#i9-bars>) [**−3%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−6%****\#2 / 6***vs* pbz2](<#i9-bars>) [**−6%****\#2 / 6***vs* pbz2](<#i9-bars>) [**\+59%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+68%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+67%****\#1 / 6***vs* pbz2](<#i9-bars>)

Random-length runs 10 MB [**−31%****\#2 / 10***vs* bz2ngrs](<#i9-bars>) [**\+18%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+5%****\#1 / 6***vs* pbz2](<#i9-bars>) [**−2%****\#2 / 6***vs* pbz2](<#i9-bars>) [**\+1%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+65%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+54%****\#1 / 6***vs* pbz2](<#i9-bars>) [**\+59%****\#1 / 6***vs* pbz2](<#i9-bars>)

**Streaming** reads every byte of the output through the decoder's reader, or a program's pipe, and hashes it. **Whole output** fills one buffer. The two are never compared with each other. There is no command-line comparison: mibz2 is a library and ships no program.

lbzip2, indexed\_bzip2 and bz2ng run as separate programs, and the harness adds up to 10 ms to their streaming times on Wikidata. That is at most about 2% of lbzip2's time, and always in mibz2's favour.

Up to 10 workers, each decoder is held to one CPU a worker, each on a core of its own. Above 10 it may use the whole machine. That matters most to mibz2's whole output: its fastest route needs both hardware threads of every core, so it starts only above 10 workers here. Run without that limit, mibz2 can take it at 10 workers too. Above 10 workers, its whole output is much faster on Wikidata, somewhat faster on binary records, random bytes and the one-byte file, and slower on source text, the pattern and the runs file.

In the matrix, each square is mibz2's throughput against the **fastest other decoder** in that test, given the same number of workers. Grey means that the 95% interval can't separate them. A clear lead is an interval wholly above the rival's throughput and at least 5% on average. A matched win is the same against any one decoder. Every figure is the geometric mean of the rounds, and the decoders took turns within each round.

Four decoders have one thread only: libbzip2, libbz2-rs, bz2ngrs and bz2ng. They are ranked at 1 worker and nowhere else, and the chart draws them as dashed levels.

**On CI:** all ten decoders are also compared on master's latest commit, on a shared runner at up to 4 threads. Those are separate measurements, on [CI evidence](<https://lmmx.github.io/mibz2/pr-preview/pr-4230/benchmarks/ci/#competitors-on-ci>).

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
