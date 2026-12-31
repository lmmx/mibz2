# Compact successor experiment

**STOP.** No material public-reader gain demonstrated. Do not promote
this patch or send it to the i9. The prior investigation stays stopped.
The useful finding is a bound on the cost of handing off a compact
block and waiting for its ordered arrival.

## What was tested

Published [0.5.42](https://github.com/lmmx/mibz2/tree/139e39d32)
versus [one patch](successor.patch) to its compact stream scanner.
The six-worker i9 profile leaves only 2.8% of the sampled elapsed time
above the serial scanner. Even free output storage or free inversion
would hit that limit at constant scanner demand. The smallest experiment
with room for a material gain was to remove one serial dependency from
parsing, keeping the entire inversion, spelling, CRC and delivery path.
One helper decodes a proposed future compact block while the ordinary
scanner parses preceding items. It has no authority to advance the
stream. There is no new input queue, output pool or credit beyond the
existing window. The price includes retaining one fewer ordinary credit.

The [forecast](FORECAST.md) was pushed at 53dd670cb before implementation.
Two [review](REVIEW.md) findings adjusted which future block could be
useful before timing (42c272f51 and 8b08d04a4). The measured source was
c3e5143fb9391a8aebe7c3648642970439d7836b. Removing spaces from empty
context lines in the stored diff left the applied files byte-identical.
No test-driven parameter search or second implementation.

## Correctness

* Stock and test public file readers matched byte for byte with 10
  requested threads on all ten inputs, 3,866,839,099 bytes in total.
  Independent lbzip2 checks cover x1, h06 and all six breadth corpora.
  X4 matched four copies of x1. The 3,532-block distinct output matched
  the published SHA-256 for 2,671,200,000 bytes. See [input hashes](inputs.sha256),
  [output hashes](outputs.sha256), [comparisons](exact.txt) and [route](route.txt).
* [Fifty boundary checks](edges.txt) matched stock, including 36 results
  with length, prefix fingerprint and structured status, ten direct
  six-worker/six-slot seam cases (511–524,288 byte chunks), and four
  early drops. Prefix fingerprints supplement the full valid-output
  comparisons. [Sixteen integration tests](tests.txt) passed across five
  test targets, including twelve damaged inputs, source panic, sticky
  errors, chunking and kernel routing. These were selected tests.
* Both layouts used the release features and fat LTO. Within each
  layout the [disassembly](assembly.txt) matched in opcode sequence for
  the compact BMI2 Huffman decoder and AVX2 magic search. This check
  does not imply identical layout, operands or whole executables.

## Why accepted bytes overpredicted overlap

The isolated [one-binary scan](scan.txt) checked every compact field
and symbol against stock before timing on resident input. Ratios are
candidate over stock. Times are medians, ratios use all paired logs.

|input|hits / blocks|compact bytes transferred|stock → test ms|elapsed ratio and 95% interval|
|---|---:|---:|---:|---:|
|x1|117 / 431|49.87%|111.55 → 198.82|1.699 [1.572, 1.837]|
|x4|465 / 1,724|49.50%|484.11 → 740.56|1.606 [1.241, 2.080]|
|h06|68 / 142|49.83%|152.94 → 180.78|1.162 [0.928, 1.455]|

X1 and x4 cleared the 25% count test and missed the 0.85 elapsed gate.
Even with every byte resident, each usable result has a deadline set by
the serial parser. A large transfer says little about how often the
result arrives before that deadline. Separate [instrumentation](observe.txt)
at b0c356074's predeclared boundary gives four-run means in ms.

|input|outside helper path|magic search|receiving reply|rest of helper path|total|probed / copied MB|
|---|---:|---:|---:|---:|---:|---:|
|x1|59.07|26.22|62.85|4.93|153.07|15.39 / 6.82|
|x4|144.92|31.10|309.20|12.62|497.85|61.79 / 27.03|
|h06|32.58|2.61|60.38|2.51|98.08|8.91 / 8.87|

Receiving alone occupied 41%, 62% and 62% of the instrumented span.
This includes late work, wakeups and descheduling. Search and receive
are nested in helper-path time. They are disjoint here. These are
separate observations under variable host load. No subtraction across
the two runs estimates a saving. Only the public reader includes real
feeder seams, order, worker interference, consumption and teardown.

There is a useful conditional price for this failure. Use the
[release memory-mode magic scan](../../cost-map/calibrations/v0.5.42/calibration.json)
at .306 ns per input byte as a proxy. The x1 probes alone then cost
about 4.71 CPU-ms. This consumes most of the forecast's entire 3–6 ms
allowance for coordination, probing, copies and imbalance. Even the
optimistic [pair matching model](pairs.py) with free tiny blocks yields
only 46.63% overlap at equal cost per symbol. On 33.89 ms of scanner
demand, attaining the 15% scan gate would leave about
(0.4663 − 0.15) × 33.89 − 4.71 = 6.01 ms for all remaining costs,
or 51 microseconds per accepted helper block. This is a sensitivity
calculation using two different profiles. No VM microsecond is priced
as an i9 microsecond.

## Public file reader

All 592 original timing rows are in [samples.jsonl.gz](samples.jsonl.gz).
Each includes elapsed, CPU, EOF, hash, byte count and host counters.
The [summary](summary.txt) gives D, J and D+J for all 19 cells, including
separate post-EOF medians and throughput intervals. Each layout used eight
pairs per cell, four on distinct. Average the two layout log ratios per
round for D+J. Group adjacent opposite-order pairs into cycles and use
Student intervals across cycles (four, or only two on distinct). The
intervals quantify this screen. The host and sample size limit precision.

|requested 10T|D wall|J wall|D+J wall [95%]|D+J EOF [95%]|D+J CPU [95%]|
|---|---:|---:|---:|---:|---:|
|x1|.978|1.007|.992 [.760, 1.295]|.989 [.776, 1.261]|.920 [.747, 1.133]|
|x4|1.044|.964|1.003 [.881, 1.143]|1.019 [.881, 1.177]|.958 [.860, 1.068]|
|h06|1.083|1.065|1.074 [.883, 1.307]|1.054 [.882, 1.260]|1.058 [.934, 1.200]|
|distinct|1.052|.958|1.004 [.925, 1.090]|1.003 [.945, 1.065]|.977 [.799, 1.195]|
|text|.879|.838|.859 [.722, 1.022]|.862 [.734, 1.013]|.832 [.701, .989]|

No x1 timing gate passed. The threshold was at least 8% less elapsed
and through-EOF time in both layouts, each pooled upper bound below
one, backed by x4, h06 and distinct. X1 EOF was .978 in D and 1.000
in J. X4 had slightly lower CPU at the point estimate but later EOF.
The 10T text points are faster in both layouts. Its wall and
EOF intervals include parity. Neither h06 nor distinct confirms the
prior throughput opportunity. No positive composition claim survives.
Keep the existing decoder for all of them.

### Breadth and proportionality

Pooled wall / EOF ratios from the unchanged test grid follow. Each of
these elapsed intervals includes one. The 2T controls have no lookahead
lane, yet vary strongly (text +10.9%, pattern −10.0%). This is a useful
warning against taking point estimates as transportable effects.

|workload|2T|10T|
|---|---:|---:|
|x1|1.019 / 1.023|.992 / .989|
|x4|.941 / .941|1.003 / 1.019|
|h06|1.042 / 1.043|1.074 / 1.054|
|text|1.109 / 1.107|.859 / .862|
|records|.966 / .961|1.011 / 1.019|
|random|1.015 / 1.021|.966 / .971|
|runs|.906 / .920|1.020 / 1.009|
|pattern|.900 / .875|.962 / .956|
|onebyte|.935 / .914|.979 / 1.003|

At the individual layout level flag every secondary wall point above
5%. D has random +10.89% and runs +5.05% at 10T. J has random +5.65%
at 2T and pattern +13.95% and onebyte +20.21% at 10T. There is no
reliable Wikidata gain to pay these costs. The x1 upper CPU ratio
is 1.133 with no conservative wall saving. Text 10T shows lower
CPU, yet a text-only signal cannot meet the Wikidata objective.
The [policy](../../../docs/team/PERFORMANCE-POLICY.md) calls for
weighing established gain against CPU and bounded memory. This screen
does not establish such a gain.

The [VM](local.txt) had five visible CPUs with four CPUs of quota.
The normal 10T request routed to ten workers and forty slots here,
versus six and 24 on the i9. Aggregate sampled host ticks during timing
included 49.4% steal. Light evidence processing also shared this VM,
including reading an archived calibration during round 2 (zero based).
There was no timing-row rejection or replacement. The ordinary x1 and
x4 points fall in the wide local .97–1.12 forecast but the required
transfer signal failed. The physical 35.3–38.0 ms x1 and 124–135 ms
x4 forecasts remain **untested**. They do not describe measured i9 gains.

### Peak memory

The initial timing run completed all 592 children. Its first summary
command ran before corrected memory data existed. The raw timing rows
were retained intact. Of the original peaks, 520 equal the launcher's
274452 KiB high-water mark and another 54 equal an earlier 56568 KiB
step. The [precommitted correction](MEMORY.md) at 198eaf91c replaces
only the memory column. All 592 [replacement records](rss.txt) match
the original order, arms, output lengths and hashes. The [launcher](rss-launcher.txt)
reported at most 2052 KiB in the audit and the smallest child was
8064 KiB. No new timing result entered the comparison.

|workload|peak MiB at 10T, stock → test|change MiB|
|---|---:|---:|
|x1|63.336 → 57.453|−5.883|
|x4|69.520 → 68.863|−0.656|
|h06|62.398 → 64.453|+2.055|
|distinct|140.461 → 142.078|+1.617|
|text|66.695 → 67.473|+0.777|

The only peak increase above 10% was **h06 2T**, 26.145 → 29.141 MiB
(+11.46%, +2.996 MiB, D and combined maximum). The helper is inactive
at two workers. Keep the observation without attributing it to the
helper. The apparently lower pooled x1 peak also depends on layout.
D increased by .992 MiB and J decreased by 6.941 MiB. No per-process
increase approached 64 MiB. The [allocation review](REVIEW.md) covers
the single pending request and bounded scratch. Memory alone offers
no reason to adopt a slower scanner.

### Did the ordinary reader use the helper?

[One untimed pass](coverage.txt) counted requests and acceptances on
the public file path. The [diagnostic copy](coverage.py) adds counters
and prints them at drop. It leaves the four timed executables intact.
All ten 10T outputs and the 2T x1 control matched the stock bytes again.
Counts may vary with feeder boundaries.

|input|sent → accepted|accepted compact bytes|compressed MB copied|
|---|---:|---:|---:|
|x1|117 → 116|12,277,728 (49.15%)|6.59|
|x4|467 → 463|49,296,372 (49.34%)|26.89|
|h06|68 → 67|12,304,380 (49.26%)|8.84|
|distinct|1,499 → 1,469|266,463,631|191.83|
|text|1 → 0|0|.13|

Actual seams cost few x1 hits versus the resident screen. Distinct
accepted work on 1,469 of 3,532 blocks, yet gave a 1.004 wall point.
Text scanned .99 MB for prospective starts and got no useful result
from its one request in this check. The apparent time reduction on
text cannot be credited to successful offload. Records and random
searched but sent nothing. Pattern, runs, onebyte and 2T x1 did no
prospective search. This is coverage evidence, with no timing use.

## Decision

Preserve v0.5.42 unchanged. Search already consumes most of the
forecast's overhead allowance at the proxy price. A second private
decoder puts a blocking receive before each accepted block. The best
steady rate with the remaining worker demand is only 7.14 GB/s on
the measured six-worker profile. More lookahead or extra storage would
need independent evidence of cheaper serial service and bounded live
bytes before any physical comparison. An 8 GB/s proposal would also
need to remove worker work. No credible material gain remains for this
construction. No production or queue action follows.
