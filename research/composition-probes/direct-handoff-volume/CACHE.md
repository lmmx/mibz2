# Reading fewer endpoints later costs some locality

[Prior](CACHE-RULE.md) · [Diagnostic prior](MASK-RULE.md) ·
[Reproduction](cache/README.md) · [Records](results-S/cache.txt)

**The primary check failed.** Ten of 16 observations failed strict
reconciliation, so none of the eight pairs supports that analysis.
Under the separate, conditional reading below, S issues **36% fewer
load references** while the 256 KiB model charges **2.8% more
lower-cache data misses** on Wikidata. A cost of about 150 additional
exposed cycles per net miss or extra dirty replacement would spend
the nominal saving. This is a risk estimate for S. It does not
measure hardware cycles or revise the [wall prediction](i9/RULE.md).

## Accounting failure and independent test

These are 16 complete single-worker decodes with the original four
profile binaries. Every byte matched the reference. Each record
contains an instruction and data summary, line totals and a log.
The strict observation and reading order were preserved. Six control
records pass. Both JCC32 Wikidata controls have one more simulated
wrong conditional prediction than the earlier branch runs. There
were no other branch discrepancies. The reason for the one prediction
is unknown. Every S record disagrees with its own summary. Its line
totals transfer a specific number of writes into instruction counts.

In the AVX2 writer there are three masked store sites. Callgrind
implements one guarded dword write per enabled lane. The path that
accumulates by instruction handles those stores differently from
the global state. See the [exact source comparison](cache/README.md#source-identification).
In the separate check I replayed each queue into another array,
compared every link and counted enabled lanes from the three masks.
The first attempt at staging the observer used the name of an existing
module. Compilation stopped. A fresh staging used a distinct name
and left the original module intact. All 167,300 partition tests,
425 reached blocks per layout and original block certificates passed.

| Per layout | First site | Second | Short band | Sum | Line Ir excess in each model |
|---|---:|---:|---:|---:|---:|
| Wikidata | 2,210,154 | 642,971 | 11,879 | 2,865,004 | 2,865,004 |
| Held 256 | 2,387,319 | 684,081 | 13,552 | 3,084,952 | 3,084,952 |

Wikidata was the discovery case. [The held count](results-S/mask-first.txt)
was committed at `4707ad7c4` before reading its profiler counts.
It meets the 2–5 million forecast and predicts the discrepancy exactly.
For **each** record, the sum of line costs equals the log, the
global summary equals the incoming boundary edge on all 16 fields,
and the executions of instructions and branches match the original.
Self plus outgoing minus incoming puts the discrepancy in the writer
alone among the measured functions. All four pairs of fields balance,
including data write misses moved to instruction misses at both levels
and dirty replacement events. All other fields agree. Controls have
no transfer. The separate calculation below uses the original global
state and inclusive recovery edge verbatim. No replacement observations
or edits to costs. The original failure stands.

## Conditional model change

Each cell shows S minus control for the entire wiring bracket,
including recovery, with 32 KiB first-level caches. Dirty is the
subset of lower-level data miss events that also displace dirty lines.
Recovery is the number of lower-level **read** misses on S's recovery
edge. The two layouts are reported separately.

| Lower KiB | Input, layout | D1 read | Lower read | Lower write | All lower data | Dirty | Recovery |
|---:|---|---:|---:|---:|---:|---:|---:|
| 256 | Wikidata D | +141,667 | +74,167 | −3,654 | +70,513 | +37,719 | 71,074 |
| 256 | Wikidata J | +144,767 | +74,529 | −3,621 | +70,908 | +38,294 | 71,163 |
| 256 | Held D | +139,017 | +96,827 | −9,878 | +86,949 | +51,382 | 94,957 |
| 256 | Held J | +141,083 | +97,118 | −10,118 | +87,000 | +51,447 | 95,051 |
| 2,048 | Wikidata D | +141,667 | +1,126 | −631 | +495 | +352 | 29 |
| 2,048 | Wikidata J | +144,767 | +1,146 | −1,183 | −37 | −366 | 29 |
| 2,048 | Held D | +139,017 | +56 | −2,965 | −2,909 | −3,165 | 37 |
| 2,048 | Held J | +141,083 | +754 | −2,952 | −2,198 | −1,987 | 37 |

At 256 KiB recovery accounts for 95–99% of the extra lower read
misses. Its ratio to endpoint count is 0.364–0.365 on Wikidata and
0.531 on the held input, including metadata loads. At 2 MiB, recovery
read misses fall below 0.05% of their smaller model counts. The total
change in lower data misses is within 0.16% either way. A large ratio
for reads alone (6.69× on D) comes from just 198 control events.
The recovery still has 12,988–14,071 lower **write** misses. The larger
model is not a second cache in series with the first one.

## What it might cost

Positive break-even in **extra exposed cycles** on ×1 counts scaled
to ×4. The two conventions are the original 1.340218 ms net before
composition and the 1.080358 ms allowance after charging all endpoint
reads. Ranges span layouts. Charging the additional dirty events
separately gives the lowest threshold.

| 256 KiB Wikidata count | Nominal | More expensive reads |
|---|---:|---:|
| Net data misses | 230.6–231.9 | 185.9–187.0 |
| Net plus dirty | 149.8–151.1 | 120.7–121.8 |
| Every recovery data miss | 190.5–190.7 | 153.5–153.7 |

For net plus dirty at 100 extra cycles, 0.445–0.453 ms of nominal
benefit survives before composition. At 200 the sign reverses to a
0.434–0.450 ms cost. The largest threshold for net data misses alone
still leaves a small positive nominal benefit at 200. The separate
calculation meets **38/38** prespecified directional and price checks.

No threshold accounts for the true latency of a masked store, execution
overlap, later consumers, other cores or coherence. In the simulated
write-back mode, a D1 write hit still updates the lower cache and counts
as a D1 hit. A split reference can update two lines but count as one
miss (`callgrind/sim.c` 401–411, 446–461). Hence the data are events,
without a direct conversion to traffic. The log's detected-cache
startup warning precedes overrides. The actual declared geometries
were checked in each recording. Only the reviewed comparison can
decide a performance claim.
