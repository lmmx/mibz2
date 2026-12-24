# What the two old limits buy now

**Scope.** All tests on this page use the proposed writer at c92ce3b1.
The [separate compatibility check](SMALL_RESULTS.md) found a large
regression on a level-2 stream absent here and priced the replacement at
3e28f5db. The old transfer registration was withdrawn before dispatch.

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
   1.005 guard on the two baseline medians. Repricing the old 1.02 factor on these same
   calls would allow 8.60 / 9.03 ms. The default median excess is
   28.26 ms, so even the looser factor would miss on this endpoint.
   The first layout misses the registered test.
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

## Repair 2. Paid Wikidata gain, one auxiliary guard miss

[Full table](results/lazy-summary.tsv), [6,464 raw fresh-process calls](results/lazy.tsv),
[checks](results/lazy-checks.txt). The reference is the separately linked
unmodified decoder. Each number is the median ratio over complete four-call
brackets, not the ratio of the two timing columns. Negative margin means an
overrun of the local budget. The decision uses API wall without a correction
for steal. Whole-process user time and memory are diagnostic.

| Input | Groups per layout | Default [95%] | Aligned [95%] | Margin in ms, default / aligned |
|---|---:|---:|---:|---:|
| Wikidata x1 | 32 | 0.9140 [0.8938, 0.9577] | 0.9159 [0.8640, 0.9659] | +25.81 / +26.00 |
| Distinct prefix | 8 | 0.9280 [0.9092, 1.0532] | 0.9442 [0.8707, 0.9700] | +352.40 / +212.54 |
| text | 128 | 0.9880 [0.9669, 1.0054] | 0.9901 [0.9692, 1.0049] | +5.35 / +4.35 |
| records | 128 | 1.0064 [0.9720, 1.0181] | 1.0116 [0.9910, 1.0300] | +7.08 / +2.60 |
| random | 128 | 1.0086 [0.9749, 1.0255] | 1.0021 [0.9801, 1.0254] | +4.43 / +8.48 |
| runs | 128 | 1.0035 [0.9893, 1.0194] | 0.9963 [0.9833, 1.0138] | +0.47 / +0.77 |
| onebyte | 128 | 0.9886 [0.9743, 1.0018] | 0.9970 [0.9830, 1.0191] | +1.58 / +1.04 |
| pattern | 128 | 1.0131 [0.9967, 1.0303] | **1.0156** [0.9973, 1.0288] | +0.30 / **−0.095** |

Both x1 results clear the cost bound with the constructor, allocation,
delivery and scratch destruction inside the clock. Process user time ratios
0.911 / 0.900 move in the same direction. Peak ratios are 1.014 / 1.014
on x1, 1.001 / 1.001 on distinct. The default distinct interval still includes
a tie. Both distinct points meet the registered median test. Across all
cells, CPU 4 reported 29,338 / 28,775 steal ticks during stock / trial
processes (100 ticks/s). The count covers process startup and input too.

The lazy field replaces 4,248 inline bytes with eight. Neither runs, onebyte,
pattern, records nor random acquired it. Both Wikidata and text did.
Onebyte required 13,141 minor faults against 13,135 in stock in both builds.
The expanded-buffer penalty of X is absent. The reader, including the
fallback, passed 336 library tests with seven ignored, both byte checks and
both 1,024-edit error-transcript checks.

**Local screen verdict** remains a miss. One of 12 guard points is over
the registered 1.015 limit. Every guard interval spans one. No evidence of
a resolved guard regression and no claim of equivalence. This is the second
and last repair. It does not change the STOPs above. The standing
[policy](../../../docs/team/PERFORMANCE-POLICY.md) distinguishes auxiliary
targets from production criteria. Neither a local win nor a missed local
point threshold can decide adoption.

### Pattern diagnostics

[Counter test](PATTERN.md), [results for the original executables](results/pattern-ir.txt).
All four profiles reached the same AVX2 stock front, fill, reverse copy and
RLE1 kernels and the carry-less multiply CRC. None entered the rank writer.
The instruction-count ratios were 1.0000734 / 1.0000722. This is well
inside the predicted half percent. It rules out an extra pass of substantial
instruction cost on this input. It cannot rule out code placement, cache
effects or a regression in elapsed time. No new timing or score substituted.

## Matched control. How much does finishing in the reader add?

[Question](MARGINAL.md), [checks](results/matched-checks.txt),
[raw groups](results/matched.tsv), [summary](results/matched-summary.tsv).
This compares two finishes in the same binary, with the same constructor
and literal test, on the same public reader. The control walks ranks into
scratch, then separately expands, checks and writes the output. Ratios
are in-place / plain. Savings and margins are medians of paired differences
per call, so subtracting the two marginal times does not reproduce them.

| Input and layout | Groups | Ratio [95%] | Saved, ms | Margin at 0.97, ms |
|---|---:|---:|---:|---:|
| x1 default | 32 | 0.9571 [0.9085, 1.0227] | 17.10 | +4.95 |
| x1 aligned | 32 | 0.9424 [0.9111, 1.0128] | 21.57 | +10.32 |
| Distinct default | 12 | 0.9952 [0.9638, 1.0403] | 35.52 | −185.42 |
| Distinct aligned | 12 | 0.9479 [0.9042, 0.9868] | 452.56 | +197.56 |

**Increment unresolved** by the registered rule. All four points favour
in-place settlement. Only the last interval excludes one. Peak and minor
fault ratios are within 0.1% of one. This comparison cannot apportion the
whole stock gain between the producer and consumer. There is no measurable
page-count advantage to explain the difference on these two inputs. The expanded-allocation saving above applies to
onebyte and the rejected X implementation.

Both modes in both layouts agreed with bzip2 on mixed members, x1 and
distinct and with the stock reader on all 1,024 edits and the source fault.
The [two producer microtests](CONTRACT.md) also passed Miri with the lazy
box. No changes to the candidate or earlier verdicts.

### Direct coverage check

[Registered diagnostic](COVERAGE.md) on the final [lazy reader](results/lazy-coverage.txt)
and both matched arms, [plain](results/plain-coverage.txt) and
[in-place](results/direct-coverage.txt). All three agree on counts and bytes.
On x1, 232 of 431 blocks settle, accounting for 208,791,323 bytes. On the
distinct prefix, 2,928 of 3,532 settle for 2,635,182,791 bytes. Of the
604 remaining blocks, 18 started queueing and later refused. Neither
consumer lost a block after successful admission. The lazy reader confirms
the scale-16 prediction on every guard. A single text block reached
queueing, all 52 returned by the stock path. No secondary queued.

The instrumented builds report events only. They were never used for
the costs or their intervals. The [read-api fuzz run](results/read-api.txt)
also returned zero failures in 2,041 cases, with the usual exception for
two old-style randomised streams. See [scope and commands](CONTRACT.md).
