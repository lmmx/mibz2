# Span admission, frozen before new measurements

Start 2027-01-01 12:50 UTC. Reassess at 13:50, stop by 14:20 if no credible rescue.
One branch-only investigation on 5b03ed96a. #4233 at 3296d63a88043ac4aedf594cb8c2106e698264b1
(candidate 3eaa17ed17aa89d7811fdbe40ef11064ca636e23) remains unmerged, LOSS.
Preserve #4238 at 807ccabf and its original registration, samples and scorer.
The final batch at evidence 49eba2b978253bd0a9c66a98e73e6ccd33a614ac
has SHA256 cb6968e481a83ad6986b61dd4e52074e5465e9e5e4fed34e3a30d802eaa42529
(rechecked). Never re-run that candidate. Independent of critical-path model work.

## Hypothesis and forecast

In #4238 the long repetitive input went from 138 to 236 CPU ms for 44 blocks,
3.14 to 5.36 ms/block including delivery. At two threads even stock took just
24 ms wall, against 25.4 at ten. Six blocks showed no resolved loss. In-memory
showed the same escalation. The archived pool-concurrency-sweep held arms
also saw decode cost rise with active decoders, but used supplied intermediates.
The small-block-window STOP exempted tiny decoded blocks in a serial-scanner
pipeline. Instead restrict concurrent owners of the large fallback scratch
when consecutive compressed spans are short. A 900k-row u32 link table alone
is 3.6 MB, plus assembly and output. Four such jobs already approach a 20 MiB
shared cache. Use that as a prior, not as a measured traffic attribution.
Leave isolated short spans among longer jobs eligible at full width. Do not
interpret guessed boundaries as validation. No extra input reads or waits for
lookahead. Keep exact order, CRC, repair, prefix and error semantics and caller
progress, including cancellation, malformed inputs and mixed streams.

Against d7bb847493d5968cefe5a9c166fd4d39fd197601 (= v0.5.42 sources),
predict i9 10T ordinary Read ratios x1 0.83–0.90 (6.0–6.5 GB/s), x4 0.84–0.92,
text wall and last byte 0.80–0.98, records/random 0.82–0.96, runs/onebyte
0.65–0.90, short periodic 0.90–1.05, long periodic 0.86–1.02 with CPU
0.65–1.10 and peak RSS growth under 10 MiB there. Expect +6 to +16 MiB on
x1, +4 to +16 on x4. 2T unchanged path, 0.97–1.03. This forecasts relief of
contention, not 8 GB/s. Flat or rising service time even at low width, or
a slow short tail, could defeat it.

## Decision and budget

* Diagnostic VM sweep, at most 6 widths and 5 rounds per shape. Measure
  progress, service intervals, concurrent scratch and logical byte traffic
  separately from RSS. No PMU on the VM. Distinguish oversubscription.
  Use synthetic periodic, mixed and nonperiodic data. Look for sharply rising
  cost and footprint at increased width. Do not fit a corpus selector.
* Up to three materially distinct designs. For confirmation use public
  BzReader::parallel Read, default and JCC32 matched builds, at least six
  balanced paired rounds at 4 and 2 threads over all nine registered files.
  Use identical Machine::of on both sides to exercise the route despite
  VM quota and check native dispatch separately. Compare every output hash
  and length. Check malformed inputs against the shipped decoder. Preserve
  every failure. VM is a screen only. Require primary gains in both layouts
  at 4T, no resolved >5% secondary regression there or >3% at 2T, no
  resolved primary loss at 2T, and evidence of a lower scratch ceiling.
  Resolved means pooled paired log-ratio 95% interval wholly above one.
  Check the text last-byte 3% guard too. Report memory, without substituting
  VM for physical qualification.
* Only after credible evidence and fresh independent scrutiny, one new
  comparative-development registration, at most 2400 s, same nine-file
  two-layout 2T/10T 60-round #4233 scoring rules including RSS, 2T STOP,
  and every secondary. Aim for at least 10% primary time saving and no long
  periodic regression. No release, no retag or replay. Keep upigz 0.1.6 first.
