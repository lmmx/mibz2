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

## Terminal bit and direct seal

The two opposite terminal prefixes have fixed width throughout
elimination. A node selected at an active tail has at most one
occurrence inside those prefixes, on the opposite list. Record that
fact as one bit. Initially it holds exactly at empty gap nodes. It
continues to hold for any **active** zero-word node because joins cannot
erase a nonempty operand. For other nodes use the high bit of the
existing width, whose value is at most 900,000. No extra array or pass
is needed.

Suppose top tail x and bottom tail y differ. After the cut, the
joined node occupies a subinterval of y on top and a subinterval of x
on bottom, including at equality. It therefore inherits their two
opposite prefix memberships. The wider residual retains its own bit
and a strictly positive smaller width. A self-close creates no word.
Thus XOR marks membership on a single side for the next step. AND
certifies that **neither occurrence can ever be selected again**.
The latter nodes carry an untagged width, so the stock bottom scan
sees only ordinary widths. The tagged operands cannot be selected
from the side carrying their terminal occurrence. These facts
inductively apply to every cycle, independently of the primary row.

An AND join of two nonempty operands with total length at least 33
writes their two ordinary u32 flat handles consecutively at the next
tape offset p. Store p itself as the node word. The byte offset is at
least 256 and below 2^19. Zero still denotes the empty word and all
ordinary nonempty words have nonzero high length bits. The certificate
means a descriptor cannot be an operand of another join. It is never
replayed or memoized. On each bucket cut, append its two spans in
x-then-y order directly to spelling and append the ordinary bucket
byte. This exactly replaces the previous single append of x followed
by y. Deduplication still compares the complete word **after** that
append, including bytes it may truncate. A bucket split pays twice
for the two-span read. There is no extra flattening pass.

Consequently, every band keeps its destination, width and logical
bytes. The ordinary long-word flags and RLE1 suffix and interior tests
see the same input, with raw mass based on the sum of lengths. The
production RLE1 metadata switch is untouched. The comparison checks
all ordered bands including their dictionary codes and words, as well
as the final bytes and CRC. This does not test every optional metadata
configuration. With no change to the rank layout, queue wiring, mark,
ordered spelling or fallback decoder, no saving is credited there.

## Cost identity

Write P for the multiset of nonempty binary joins, D for the certified
ones of length at least 33, and l for the sum of both operand lengths.
Each member of P has the same two lengths in both executions by the
prefix argument above. With e(l) = 4 if l ≥ 8191 and 0 otherwise,
the flat stop is 256 + Σ_P(l + e(l)). The new stop is exactly

    flat stop − Σ_D(l + e(l) − 8).

All descriptors shrink the tape. The candidate never needs additional
flat capacity on a successful control. The same 32-byte margin and
512 KiB limit apply. On exhaustion the caller retains the ordinary
refusal path. Width tags cost one survivor-width write per non-self
step in the safe implementation compared with the matched safe control.
The shipped register chain already updates the short width. Node size
stays 16 bytes. Descriptors cost eight stores in bytes and require
no allocation beyond the tape. No stock word handle write disappears.

For positive n the shipped BM8 source stores f(n) = 32 bytes if n ≤ 32
and 32(1 + floor(n/32)) otherwise, including its final overlapping
vector. The source-level join stores saved for operands m,n in D are
f(m)+f(n)+e(m+n)−8, before metadata. This counts explicit store spans,
not measured hardware traffic. On the test panels the scorer checks
the no-escape specialization. The seal copies the same l+1 bytes per
affected band as before and reads both handles, including any repeated
reads caused by bucket cuts. The reported arena capacity is the worker's
reused edges allocation, which includes more than the live node array.
The diagnostic's input, reference bytes, per-block clocks and untimed
validation snapshots are outside decoder scratch.
