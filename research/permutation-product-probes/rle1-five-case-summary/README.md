# Five-case weighted RLE1 actions

Claim: `permutation-product-discovery--rle1-five-case-summary`.
Source master: `c4c0a30821d3bdc7de837daa8252fb1bdaa737f8`.

## Frozen investigation, before implementation or finite results

Question: does a nonempty RLE1-coded byte word admit an exact five-case
state/output-length summary closed under constant-record ordered composition?
Consumer: seed independent encoded-word chunks with correct incoming RLE1
state and decoded offsets; connect weighted orbit slicing's explicitly missing
RLE1 state to the state boundary identified by word-crc-affine.

Streaming state is idle or (previous byte, count 1..4); count 4 means the next
byte is a repeat count, including 0 and 255. Ordinary bytes emit immediately;
a count emits that many additional previous bytes and resets to idle. An empty
word is identity. A pending count at the end of the entire stream is an
unfinished-run error, but at a chunk boundary is legal. The reference preserves
valid-stream output and terminal error classification; it does not promise
production's partial buffer contents after error or validate a bzip2 container.

Conjecture: for a nonempty word with first byte c, all idle or nonpending
incoming states with previous != c share one outcome; the three matching
incoming counts are three further cases; all pending-count inputs share an
exit state and output length (their output byte values need not agree). Thus
five state/length records plus c suffice. Ordered composition evaluates those
five representatives through each operand. Summaries retain no decoded words.

Freeze falsifier: differential checks against a dense state table and an
independent scalar group parser; verify concatenation, identity, associativity,
all 1025 incoming states on selected full-byte fixtures, all reduced-alphabet
words through length 8, all splits and representative incoming states, seeded
full-byte chunks, empty/count boundaries and maximum count. Find or prove the
failure of state-free decoded lengths and bounded-prefix synchronization.
The outcome is a proved exact operation with executable reference and bounded
counterexamples, or a preserved failed conjecture. No timing comparison,
production edit, corpus speed claim, hardware queue or catalogue import.

Budget: 75 minutes elapsed, 180 aggregate checker CPU seconds, 256 MiB RSS;
stop on unrepaired exactness failure or budget. Pin source before running;
preserve original results and append corrections rather than overwrite them.
Costs must include summary construction, all records, prefix scans, second
pass emission, external encoded storage, output and checked integer widths.

## Post-run extension, frozen before the second run

Run 1 (`edb73114`, `data/run1.json`) passes every original check. Extend the
same exact operation with binary powering for repeated encoded words, no new
performance hypothesis. Check repeats 0..16 on reduced words through length 5
against independent dense expansion, and a zero-word repeat count 2^80 without
materialising that input. This tests the distinction between exact integer
arithmetic and any prospective u64 packing. Preserve Run 1 unchanged.

## Independent payload-check extension before Run 3

Run 2 (`6de2fb00`) also passes powering checks. Strengthen the existing byte
oracle without changing any contract: parse each full-byte fixture and every
seeded concatenation independently with the group parser. For an incoming
(previous, count) state, prepend count literal previous bytes, parse the
combined valid stream, and remove those already emitted prefix bytes. This
also tests pending-count input across every seed. Keep Runs 1 and 2 intact.
