# What the two old limits buy now

[Plan](PLAN.md) at 69aba5f74, input correction 14fe970a1 before any wall
samples. Branch experiment on db20935f with the queue writer from c92ce3b1.
See [implementation and replay](README.md). Single caller, Xeon 8573C KVM,
Rust 1.99.1. Ratios are paired times, below one is faster. The layouts are
release default and release with branches within 32 B. No physical acceptance.

### Which binary ran

[Disassembly check](results/machine.txt) of all eight timed binaries with
[machine.py](machine.py). In each layout the compiler, target, profile,
Rust flags, common features and the chase, long-spell and stock CRC
mnemonic sequences match. The stock front retains AVX2, BMI and BMI2
in every build. Its aligned mnemonic count varies by one. The three
experimental builds also contain the AVX2 queue writer, settling walk
and fused carry-less multiply CRC. Exact instruction counts and addresses
are recorded per symbol. The producer source stays fixed, but changing
the backing storage changes generated instructions. Presence in the
binary alone does not establish coverage. See the route counts below.

This audit used the original binaries after the screen and during the last
VM comparison (CPU 0 at low priority, reader on CPU 4). No recompilation
or dropped pairs. Earlier preliminary results preceded the audit. All VM
measurements are indicative.

## Screen 1. STOP for the swap and for rank construction alone

The [complete table](results/screen-summary.tsv) comes from
[raw samples](results/screen.tsv). X includes both changes. B is the stock
algorithm in the same binary. R changes only construction. S is the earlier
swap control. Intervals are paired bootstrap 95%. CPU 3.
No samples removed. [Current bounds](results/bounds.tsv) from
[reprice.py](reprice.py) give the required saving `control − limit × B`,
observed saving `control − trial` and headroom `limit × B − trial` for
each comparison. Each column is the median of its own paired differences.
A negative required saving is the allowed overhead. The old fold test used
worker CPU. This test has tighter guard limits on full API wall.

| Reader | X/B default | X/B aligned |
|---|---:|---:|
| Wikidata x1 | 0.945 [0.907, 0.992] | 0.945 [0.885, 1.043] |
| distinct | 0.933 [0.917, 0.963] | 0.926 [0.904, 0.963] |
| text | 1.085 [0.970, 1.592] | 0.978 [0.868, 1.068] |
| onebyte | 1.325 [1.205, 1.423] | 1.246 [1.182, 1.416] |
| runs | 1.042 [0.876, 1.331] | 0.867 [0.800, 1.089] |

1. **Late fold refusal** ([line 59](https://github.com/lmmx/mibz2/blob/db20935fbd58a85f7134feb48366f389027abe8d/frontier/dead-ends.tsv#L59)).
   The earlier 28/28 text queues were all thrown away. Today, of 52 text
   blocks only one even queues, then refuses. Neither runs block queues.
   [Scale-16 counts](results/audit-scale16.txt) distinguish entering the bitmap,
   queueing, acceptance and settlement. Compare R/B to measure the cost of
   the new producer with the old consumer. On text its medians are 1.066
   and 0.952, with an allowed increase of only 2.15 / 2.26 ms at the new
   1.005 guard on the two baseline medians. The first layout misses.
   On x1 R/B is 1.003 / 0.892. Code layout and VM noise preclude a
   transferable stand-alone saving. On onebyte the constructor is never
   invoked, yet X/B loses clearly. Even the 1.015 allowance permits only
   1.32 / 1.31 ms. The paired deficit beyond that is 25.70 / 19.23 ms.
   This isolates a cost off the rank path, where early refusal cannot help.
2. **Separate finish** ([line 243](https://github.com/lmmx/mibz2/blob/db20935fbd58a85f7134feb48366f389027abe8d/frontier/dead-ends.tsv#L243),
   [reader addenda](../../explorations/single-thread-fused-settle/PLAN.md)).
   On x1 the current incremental saving needed over S, median of S − 0.97 B,
   is 19.40 / 17.11 ms. Measured X leaves 13.26 / 13.20 ms inside the
   budget by the same paired calculation. The aligned interval misses.
   Against R, X is 0.944 / 1.056, so the extra settlement change does
   not win independently in both layouts. Peak X/B 1.005 / 1.005
   ([single processes](results/rss.tsv)). On distinct, the reader gain
   survives 18 late refusals in 3,532 blocks and 604 total fallbacks.
   [Audit](results/audit.txt) counts 208,791,323 of 209,700,196 x1 bytes and
   2,635,182,791 of 2,671,200,000 distinct bytes settled from the ranks.
   The small guards in that file are extra checks only. The distinct input is
   a prefix, useful for stressing fallback. [#3973's wider sampling](../difficult-block-fallback/README.md)
   subsequently found no full block over the 0.27 n Open cap in 9,849 blocks
   outside that dense start. A late rank refusal here need not be a cap
   refusal, and the prefix rate is not a dump-wide estimate.

**Fresh Vec is a different endpoint.** X/B x1 0.867 / 1.114 and distinct
0.987 / 0.955, all intervals include one. R/B x1 0.935 / 0.925 misses
the aligned interval and default text (1.024), among other guards. Neither
can advance, so there is no distinct R follow-up. No claim about a first-touch
saving, sequential append change or direct parallel placement.

The [parity log](results/parity.txt) lists default then aligned for each
input. Both layouts agreed in all four arms, including the 1,024 deterministic
edits and their delivered prefixes. The [library run](results/environment.txt)
first failed the topology assumption (five allowed cores against quota four),
then passed with matching affinity, 335 passed and seven ignored. The bench
processes ran after correctness work finished. Shared-host noise is large.
The original X verdict stands even if [the repair](OWNED.md) works.

## Repair 1. The direct block fixes the excess pages, misses guard medians

[Independent executable comparison](results/owned-summary.tsv) from
[raw ABBA/BAAB groups](results/owned.tsv), CPU 4. The primary reader meets
both speed and peak limits. The secondary point rule fails in four cells.
All four intervals span one. These are misses, not resolved regressions.

| Input | Default | Aligned |
|---|---:|---:|
| Wikidata x1 | 0.903 [0.826, 0.946] | 0.919 [0.872, 0.968] |
| distinct | 0.893 [0.859, 0.960] | 0.918 [0.896, 0.961] |
| text | 0.936 | 0.998 |
| records | **1.042** | 0.960 |
| random | 1.013 | 0.980 |
| runs | 0.990 | 1.002 |
| onebyte | 0.986 | **1.031** |
| pattern | **1.060** | **1.042** |

The old X reader still acquired **two** expanded buffers on onebyte although
neither block entered the queue producer. Swapping the consumed buffer with
scratch put the previous block's large allocation on the wrong side of the
next refusal. [X diagnostic](results/expansion.tsv) versus the main
measurement, median per fresh process, default / aligned:

| onebyte | peak KiB | minor faults |
|---|---:|---:|
| X | 85,188 / 85,232 | 21,244 / 21,244 |
| stock | 52,786 / 52,812 | 13,135 / 13,135 |
| direct reader block | 53,058 / 53,014 | 13,141 / 13,141 |

The repair removes about 31 MiB of peak and 8,103 minor faults. The
[check log](results/owned-checks.txt) includes unchanged error transcripts,
both layouts, and 335 passing tests. These results establish that ownership
matters even where construction never starts. They do not justify changing
the default. The [last mechanism](LAZY.md) targets remaining work on refusals.
