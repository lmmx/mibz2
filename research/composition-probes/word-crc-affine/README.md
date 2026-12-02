# Reused-word affine CRC: bounded investigation

Claim: `decoder-composition--word-crc-affine`.

## Frozen question and budget (2 December 2026, before measurements)

Can replacing the checksum scan of repeated dictionary words by cached affine CRC
summaries improve *paid spelling plus checksum*, including metadata construction?
The current model is stale and its renewal is held; this is a thin composition
screen, not a priced decoder or i9 claim. The mechanism differs from the failed
inline RLE1 FSM and WordMeta arm in `frontier/dead-ends.tsv`: it replaces CRC work
with a cached linear state transition rather than scanning or expanding each word.

Time budget: 90 minutes elapsed, 15 CPU minutes, no hardware queue, root source
change or new unsafe. One initial table-summary implementation and, if justified,
one distinct rescue. Stop on an exactness failure until repaired, decisive scoped
obstruction, or budget. All trials and their verdicts remain here.

Contract: output concatenated dictionary words in given order and return exactly
CRC-32/BZIP2 of those bytes. Summary `(length, crc_from_zero)` is composable because
`update(s, w) = shift_zero_bytes(s, len(w)) XOR update(0, w)`. Shared four-byte
lookup tables apply the linear shift, one table per used length. Words represent
*final decoded bytes*. Applying this summary directly to pre-RLE1 labels is not
valid: the RLE1 state crosses word boundaries. Preserve that explicit boundary;
this probe does not implement a whole decoder or alter malformed-stream behavior.

Control: identical dictionary, IDs, allocation and output spelling, followed by
production `mibz2::crc::crc32` with runtime-selected kernels. Candidate: build all
length tables and per-word residues each call, spell the same output, update its
CRC per word. Also record an amortized-table variant, with only the immutable
length tables cached across calls and dictionary residues still paid each call.
No checksum-only or prebuilt-only result qualifies the paid candidate.

Before timing: bitwise reference, production CRC, candidate and byte output agree
for exhaustive binary words through length 8, seeded sequences, empty words,
arbitrary initial registers and boundary lengths; exhibit a pre-RLE1 split-word
counterexample. Record both CPU time (`/proc/thread-self/schedstat`) and monotonic
wall time; 9 paired alternating rounds on deterministic synthetic repeated-word
streams (4 MiB output, vocabulary 256; fixed lengths 1, 4, 8, 16, 32, 64, 128,
512, 2048 and mixed 1..16). These lengths discriminate current short-word use
from longer return-word products. Exact data generation is in the source; no
corpus or default-decoder inference. Record metadata byte sizes.

Decision: a cell is a screen win only if its median paid CPU ratio <=0.95 and
candidate maximum < control minimum, with each arm max/min <=1.25. Otherwise
report slower, inconclusive or invalid; never retry an unchanged noisy cell.
Run portable and JCC-32B aligned native profiles to detect code-layout dependence.
A short-word failure leaves longer-word methods and other CRC representations
open. A longer-word win is an operation to compose under separate decoder scope,
not permission to adopt. Output emission, RLE1 handling and validation remain paid.

## Instrument repair, before corrected measurements

The first portable and native-JCC outputs (`results/portable.tsv` and
`results/native-jcc.tsv`, source `44ae99b1`) are **VOID for timing**: the hosted
kernel reports `/proc/thread-self/schedstat` in roughly 4 ms increments; some
short cells contain zero CPU durations. Both complete raw files are preserved.
Exactness checks still pass. Replace the instrument with the safe `cpu-time`
1.0.0 wrapper around the OS thread CPU clock. No candidate, corpus, gate, number
of rounds or resource budget changes. This corrects an invalid measurement;
it is not a retry of an unchanged noisy valid cell. No authored unsafe is added.
