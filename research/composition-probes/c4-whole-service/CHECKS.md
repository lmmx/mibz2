# Coverage, memory and review

## Controls and guards

A stock call returns a fresh Vec from the released C4 measurement entry.
These are medians in VM ms of the raw API timers. Each entry covers eight
new processes per layout, except for 12 at W4 ×4. Inputs use the
[compressed and independent raw hashes](data/inputs.tsv). The disjoint
h06 guard uses a separate prefix window. No guard was used to tune a
selector, forecast or implementation.

| Input | W | D | J |
| --- | ---: | ---: | ---: |
| Wikidata ×4 | 4 | 1638.73 | 1773.92 |
| Wikidata ×4 | 10 | 1926.37 | 1912.71 |
| Wikidata ×1 | 4 | 394.55 | 300.90 |
| Wikidata ×1 | 10 | 431.45 | 479.69 |
| Wikidata h06 | 4 | 283.83 | 295.63 |
| text | 4 | 67.90 | 74.41 |
| runs | 4 | 8.13 | 4.95 |
| pattern | 4 | 40.81 | 39.54 |
| records | 4 | 64.65 | 60.33 |
| random | 4 | 67.53 | 67.03 |
| onebyte | 4 | 7.99 | 7.08 |

The [raw stock summary](data/stock.tsv) includes min, max, CPU ticks
converted to ms, faults, maximum and median KiB. W4 stock ×4 D ranges
from 1.245 to 3.952 seconds. These data put a scale on noise and guard
cost. There is no speed or RSS non-regression claim for an optimization.

## Exactness and failures

* The [window build](data/corpus.txt) verified every block CRC and all
  431 primary blocks with multiple decoders including libbzip2 and
  lbzip2. Independent bz2 decompression supplies each full reference.
  Every valid call digests every byte. Each timing cell's first round
  compares the entire output by chunks, including EOF. The hash in the
  harness is its own word-at-a-time checksum, distinct from the historical
  release harness's digest. Exact comparisons and SHA-256 input pins
  connect them.
* [Valid checks](data/checks.tsv) exercise one and two workers, forced
  C4 and the public selector, including four and ten requested workers.
  Tests with the existing shared-machine override run only on this VM.
  [Pressure](data/verify.tsv) covers both layouts on text, runs and h06,
  stock and the extra-traversal diagnostic. A 32 KiB reservation grows
  successfully in all 12 cases. The 1 MiB hard limit forces recovery in
  12 more. Zero skips the attempt and invokes the normal shaped fallback
  in the final 12. These rows are functional checks under build load.
* [errors.py](errors.py) makes a valid three-block member with its own
  combined CRC, mutates markers, headers, selectors, data, primary
  pointers, block and combined CRCs, cuts streams at multiple positions,
  combines bad and short streams and inserts false markers. It includes
  candidate-cap overflow, bit-unaligned members, mixed levels, short
  cycles, uniform and expansion boundaries. Every success has an
  independent exact reference. Failure requires the same complete Debug
  result including kind, block and bit as stock with the attempt disabled.
  Across 93 cases, 30 successes and 63 errors, all 1,302 results agree.
  [Base results](data/errors-base.tsv) include normal fallback, public
  selection, forced direct and both diagnostic counts in D/J.
  [Amplified results](data/errors-dose.tsv) cover both counts in D/J.
  These samples exercise parity. They do not prove equivalence on
  arbitrary malformed inputs.

## Bounds and ownership

No shipped source, feature, dependency, scheduler, constructor or API
changed. In the tag, speculative metadata is capped at 16,384 candidates,
workers at ten and outstanding plan distance at 4W. The initial budget
sums per-level shares capped at 1 MiB each, and is bounded by 24 times
compressed length. At ×4 it reserves 962,315,200 bytes and returns
838,800,784. The 1 GiB production reserve is a fallback on allocation
failure. It is not a universal cap on a successful returned vector.
Growth depends on known block lengths. A refused attempt is discarded.

For the joined route, the tape frame pool has at most
min(blocks, 5W) × (floor(243000/1024) + 98) frames of 2,048 bytes,
13,721,600 bytes at W4 and 34,304,000 at W10. For the other route add
W × (floor(900016/2048) + 257) frames. Per-worker scratch, bounded
pending buffers, compressed input and output are additional. The slab
is not an RSS bound. The stock peak KiB medians and maxima follow.

| W | D median | D max | J median | J max |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 888,998 | 890,612 | 888,556 | 890,300 |
| 10 | 913,192 | 914,504 | 913,022 | 914,280 |

The second visit and amplified control reuse the same tape and links,
retaining a fixed-size result for comparison. The read-only census uses
scalar counters, a block ID and a fixed 96-anchor rule. Extra trace
space scales with events and threads. A worker initially reserves 8,192
events. Each event stores clocks, a static name, one argument and three
CRC counters. This is research instrumentation, used only on the finite
series, with no per-visit event, second output or stored graph. Off-clock
byte verification reads at most 1 MiB per chunk. No tracing is suggested
for production.

## Review of the evidence

The [source audit](data/sources.txt) regenerated all four pinned exports
and compared every source file with the builds, excluding Cargo build
outputs. The initial audit also counted a diagnostic debug target directory.
Excluding that directory made the source comparison exact. All added
Rust files forbid unsafe code. The audit compares the pre-existing
unsafe lines and the required hot kernel families. Decoder changes exist
only in the disposable exports.

A separate ledger check reconstructs every scheduled arm and its output,
balances the stage and worker clocks, tests replay ordering, confirms the
pre-edit count agreement and recalculates the core work required for the
target. The raw archives round-trip every event against SHA-256 digests.
A review of failed calibration transfers is in [SHAPES.md](SHAPES.md).
This is an internal evidence audit. There is no independently reviewed
product candidate or hardware qualification.
