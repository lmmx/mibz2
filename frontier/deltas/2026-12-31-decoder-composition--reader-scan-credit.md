claim: decoder-composition--reader-scan-credit
by: hold/decoder-composition--reader-scan-credit@0b513ba33
outcome: done
evidence: research/composition-probes/reader-scan-credit/ on research/reader-resource-ledger, forecast 53dd670cb, source c3e5143fb, replays and original local timings a911b13cf

# Stop the compact successor at the local screen

Replayed both registered StreamPool scorers, including #4229, against
the six physical batches. Both LOSS decisions stand. Across D+J the
second x1 mean saving of 1.179 ms comprised .397 through EOF and .782
after it. Both attempts slowed text delivery. The preload control
changes source, backpressure and lifetime along with delivery.

On v0.5.42 x4 i9 clocks, scanner demand is 135.56 ms in 139.46.
Six spelling workers use 705 CPU-ms. At their observed service prices
8 GB/s steady requires 22.7% less scan and 10.8% less worker service.
README.md bounds memory, waits, caller, startup and teardown separately.

An independently reviewed research patch decodes one future compact
block, committing only on the serial parser's exact bit and level.
All ten inputs were byte-exact. Fifty boundary checks and sixteen
selected tests passed. Half the resident symbol bytes transferred but
x1 and x4 scan ratios were 1.699 and 1.606. File Read wall / EOF at
10T was .992 / .989 on x1, 1.003 / 1.019 on x4, 1.074 / 1.054 on
h06 and 1.004 / 1.003 on distinct. No reliable material gain on the VM.

Keep the original 592 timings. Replaced contaminated rusage peaks only
under 198eaf91c. H06 2T grew 11.46% (+2.996 MiB, helper inactive).
No gain to justify extra machinery. No new unsafe, C4 or production edit.
No physical seconds or queue work. Leave explore--streaming-8gbs stopped.

incidents: none
