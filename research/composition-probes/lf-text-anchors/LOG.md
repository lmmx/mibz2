# LF samples for independent output

## Entry, 24 December 2026, before measurements

Claim `decoder-composition--lf-text-anchors`. Freeze at
b48edda38aa1e0ad51d221862831153ac2708dcf, shipped default features, locked
release, same executable and target per pair. Research only. The old ideal
matrix is stale. Use the shared cost map (0.5.35, 10t_direct, default
composition correction) for scale, never as physical confirmation.

Starting points are [Kempa §5.1](https://arxiv.org/pdf/1712.04886) and
[#3872](https://github.com/lmmx/mibz2/pull/3872) at ecaa416b42f140911c8e5e1849ad7215b77502ec.
P scatters after ranking each retained visit, Q takes n hops before copying
phrases, S pays per-piece CRC. K constructs bands. Preserve those stops.
Here a sample is a row *at a specified time* and segment order is given by
time. No per-row offset, dictionary repacking or assumption of one cycle.
Compare psi-closure-decay (powers on retained rows), segmented-inplace-lfk
(dense table), section-slice-projection (context trie), selective-partial-contraction
(pruning), chase-lane-drain (more row-spaced sentinels). The first test uses
full-column powers built on intervals, with independent positions in text
space, a different operation from all five.

Budget through 09:15 UTC 25 Dec, at most 6 local CPU hours of experiments,
12 distinct designs, 12 paired screens of up to 16 rounds each, no new
machines, no production changes or unearned queue. Repair void instruments
and record reasons. Use exploratory checks, retain code, raw results, pins
and disassembly checks. No physical screen unless a paid exact contender
earns one and all queue rules hold. Stop a mechanism when measured costs
consume the available room or a prespecified optimistic screen fails.
Continue different mechanisms while there is a credible way to pay.

### Contract and decision

Control is the fresh contiguous whole-output attempt underlying
`decode_parallel` with ordinary fallback. Never compare against the stream
route when quota would select it here. Measure from compressed slice to
returned fresh Vec, all block routing, construction, queries, RLE1, first
touch, output, CRC and final validation included, destruction and external
byte comparison outside. Primary ×4, 4 workers on this VM, 10 on target.
A 5% reduction in median paired wall is material for this study. Any viable
smaller gain is separately reported. Require exact bytes, lengths and block
CRCs against independent bzip2, stream checks and unchanged errors on
malformed differentials. A declined fast path must restart exactly. Keep
peak scratch, persistent state and fallback work visible. No CI or VM
result qualifies production. Physical screening requires paid median ≤0.95,
at least 8 wins in 10 balanced pairs, no reversal on unseen blocks, a
credible i9 account and no known safety, memory or guardrail blocker.

Inputs from bench-data 21f17ee6f953542e4b5af5fb3642739f47c90245,
bench/wikidata.json and bench/wikidata-distinct.json with verified SHA-256.
Explore on first 117 Open blocks of the primary file in stream order.
Predict separately on last 116 and zero-based blocks 3276..3531 inclusive
of the distinct dump, outside #3872 c00. Freeze designs before those tests.
No aggregate feedback tuning. Test arbitrary small columns and every mark,
periods, tails, expansion across cuts and malformed cases. No routing by
corpus, block number, CRC or compressed bytes. Oracles may use supplied
data only with explicit accounting and labelling.

### First screen

Give LF sampling perfect output and free interval setup to establish
whether there is budget for an exact reference. Removing even just chase
at fixed output saves up to 170.57 core-ms ×4 in the planner (control
146.81 ms wall, kappa 0.104), more than the 70.6 core-ms needed. A full
replacement can also replace pass 1, elimination, wiring and word dispatch,
but must pay for its own consumer. This licenses the interval reference.
Count translation pieces and labelled pieces at powers 1..256, dense and
singleton widths, probes, and input runs. Include the cyclic remainder.
Predict exact labelled powers exceed retained row count by step 4 and
exceed half n at 32. At each power compute break-even per final record
and per serial probe granting all other work free. Also price a deliberately
optimistic explicit table at 0.294 ns per interval (provisional wiring price)
and 1.33 ns per probe (#3872 L2 MLP), one final layer only, then actual
construction layers, queries, emission and checks. These are sensitivities,
not universal lower bounds. Reject an explicit design failing even with
output supplied for free. Separate construction from query failure. Try
adaptive or shared construction if the free-consumer envelope survives.

## A. Exact interval doubling on training

Source 0bfdf10034aa927bcf57a766a647d4172add31ba. The moonshot feature
only exposes the run records. The attempted trace build kept them private,
and a missing /usr/bin/time prevented a first launch. Neither produced
census data. The successful instrument used shell time, 53.497 s elapsed,
50.039 user and 3.308 system, one thread, on the shared VM. Each step
validated emitted input to RLE1, final bytes and CRC. No dense reference
data enters the constructor. Timings are component diagnostics, not
matched whole calls. The oracle preparation outside the clock includes a
plain inversion for comparison. The 117 inputs total 105,298,817 rows.
Both size predictions failed. At 4, K/n is 0.1089 versus m/n 0.1239.
At 32 it is 0.2764. Even forgetting labels only reduces that to 0.2689.
The gap between the final-only and full-doubling estimates merits a
different builder. Explicit two-sweep squaring with per-byte predecessor
emission stops. Even its cheapest sum at 4 costs 33.99 ns/B, 9.97 setup
alone. Keep separate the VM and the target prices. The latter permit
0.585 ns/B if spelling stays or 0.919 ns/B for a complete replacement
including stores (first touch, RLE and CRC reserved). The composition
correction raises the 5% savings requirement to 84.38 core-ms.

## B. Freeze a sparse cut builder and a consumer before their counts

A cut born at a run start can be moved backwards until the preceding cut
or a horizon. No sort or repeated doubling. Unlike #2561 and #2576 the
target is a fixed number of text steps on the whole domain. Derive the
length-t translations and shared tokens by following newly cut paths.
Test widths 4, 8, 16, 32. Predict the direct builder will beat the time
of squaring at 16 and 32 but neither will afford the 5% envelope. Require
the same interval count, entry/exit rows and emission. Test a more
generous oracle first: supply all mapped row/token pairs for just those
pieces that the marked trajectory uses. If even the smaller information
product costs too much, avoid additional generality in the paid screen.
One bounded training pass per instrument and one reserved confirmation,
component times diagnostic only. Scalar run-space walking (#ground-up)
is not a sufficient consumer. Use the jump to get the entire token.
