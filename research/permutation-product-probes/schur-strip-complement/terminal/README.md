# Bypassing terminal joins

## Freeze on 24 December, before collecting the new split

The strip complement preserves the joins. Do the two terminal coordinates
from [the earlier projection](../COORDINATES.md) identify enough **last**
long joins to bypass copying in the shipped kernel? Those two projections,
Schur-T and Peel keep their STOPs and timings. This is a separate structural
test of the long-excursion condition in the original receipt.

Use the Open path from 1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b
(default V6b/BM8, retained ranks, x86-64 AVX2, Rust 1.99.1, release).
No change to production. Earlier [P33](../../../composition-probes/flat-pair-price/README.md)
deferred arbitrary joins into a side vector and restored a flat tape
before seal. Here, only two terminal coordinates may certify a pair of
ordinary operands as the **final** word. Put eight bytes directly on the
same tape instead of copying the word, consume both spans once per band
in the existing long dictionary append and never restore a flat word.
Keep the dictionary's exact duplicate check, truncation, RLE1 metadata,
wiring, spelling and CRC. Skip this optimization on non-Narrow, spiral
and fallback paths. Test the fixed cutoff of 33 combined bytes and
report all terminal opportunities as an oracle. Charge all metadata
and storage. No lazy expression, setup alternative or tuning effort.

Use bench-data 21f17ee6, the SHA-pinned 431-block Wikidata stream.
Objective is all 233 Open blocks, last 116 in stream order held out of
development. No fitted parameter. Verify the control count 1,647,746
nonempty joins, 32,908,218 logical bytes. Check ordered words against
flat construction, full output against libbzip2 and errors on truncation
and a bad CRC. Report descriptor writes, tape peak, band cuts and extra
copies through seal. If there are no certified long joins, stop at the
oracle. Otherwise measure a safe implementation in an isolated copy
of the decoder against the shipped control and an equally safe flat
control. Pinned single core in this VM, reused input, fresh decode
per pass, one warm-up per arm then nine rounds rotating the order.
Report paired median elapsed ratios of retained induction through seal
and of complete single-thread decode. No old price transfer. Stop on
any mismatch, net copy increase, held-out constructor regression or
under 3% whole-decode improvement against shipped. A survivor needs
a separately reviewed parallel and physical comparison. Local screen
only, one implementation, one valid panel, 35 minutes active budget.
