# Independent review of the retained storage probe

I took over the existing checkpoint after the original producer had
finished. I did not write, edit, select or tune its unsafe implementation.
I read the code and generated calls, wrote the independent tests, and
implemented the separate safe placement experiment. This is my review of
the inherited code at `c779ca58b06e8719558da6157c65074bbeeeb51a`.
I am **not** an independent reviewer of my own placement code.

## Boundary

This finding covers the isolated default-feature research executables
in this PR, using a single named mode selected before decoding. The public
call under test takes compressed bytes. Malformed input can reach the
compact and replay decoders. Only internally produced run records,
bounded block lengths, valid marked rows and constructor-owned dictionary
handles reach the storage routines. The tests also supply these objects
directly. No claim for forged internal arguments, dynamic mode changes
mid-inversion, arbitrary combinations of research features, new target
architectures or a future production port.

There are three raw-slice calls in the generated `open.rs` in addition
to the implementation inside [uninit_out.rs](../uninit_out.rs).
[stage.py](../stage.py) emits them. Treat that file and the generated
endpoint and dispatch code as part of the review surface. The original
report's statement of confinement misses these calls. Nor does the
original benchmark driver prove its claimed full byte and SHA comparison.
The fixed-width reference comparison here checks every byte.

## What must remain true

1. **Ownership and interval.** `construct_capped` takes &mut Vec, requires
   the injective run route and LIMIT, clears it and reserves at least
   n + 16 before exposing spare capacity. The M2a direct-strip branch
   has its own clear and reserve. Neither strip preparation nor the call
   to `finish_outq_uninit` grows this Vec. The first queue view is dead
   by the time a new mutable view is formed. Its flat subview dies before
   the wire reads the queues. `try_walk_uninit` independently reserves
   the shortfall relative to *length*, then clears. This includes calls
   from the ordinary constructor when the special first pass declined.
   The last raw view dies before setting length. Capacity arithmetic here
   is bounded by 900,016 and views never escape. Unwinding with length
   zero cannot publish the spare bytes.

2. **OutQ writes and reads.** `in_out = floor((n+16)/2048)`. A chunk
   grants 1008 two-byte positions, leaving 32 bytes for speculative
   full-width stores even at the last nonempty position. The logical
   cursor advances only by the actual width. A run crossing a full
   chunk or a 65536-rank boundary is split before continuing. Overflow
   chunks extend a separate initialized Vec by the entire stride, reset
   their links on allocation and count actual fills. `free_offset` is
   the smaller of chunks used and chunks fitting, times 2048. Hence
   dictionary construction cannot overwrite a live queue. A cap
   refusal cannot reach the consumer.

   The subtle point is the final chunk. The raw spill view can include
   its unused tail, since the overflow allocation always contains all
   2048 bytes. The in-output view uses a checked slice of MaybeUninit
   with the same bound. The only conversion back to initialized bytes
   in wiring is of the prefix actually consumed after splitting. This
   uses the constructor's mass invariant. For byte a the bands start
   at the preceding cumulative thin count, end at that count plus
   `thin[a]`, and cover this interval contiguously. Empty letters do not
   dereference a head. Nonempty letters have a head and sufficient
   full or partially filled chunks. Cuts are cumulative per-letter
   counts and repeated cuts are skipped before the next consumption.
   A bad band mass or a missing head would be a safety issue here.
   This is why the witness computes both ranks and independently split
   bands, uses spill and an epoch boundary, and compares every edge.

3. **Dictionary.** A nonzero handle is either a literal or was constructed
   by `put`. Literals and a 16-byte pad initialize the first 272 bytes.
   Inductively all references lie in the committed prefix through stop.
   A successful append fits the lesser of 2^19 and the remaining
   allocation less 32 bytes. Its nonempty body starts strictly below
   2^19. Length ≥8191 is represented by an escape and a preceding
   four-byte initialized length. Short concatenation reads two padded
   words before writes. Longer copies read disjoint committed bytes.
   The new prefix plus a 16-byte pad is initialized before publishing
   the handle. Failure yields zero and the constructor falls back.
   Short arrays therefore have the full 16 bytes available even at
   the final handle. `get`, `bytes` and `short_array` rely on this
   provenance. Their debug assertions alone are insufficient.

4. **Dictionary to output.** When compact slots are active the last
   byte is the tag. Literal tags are one. Short slots carry at most
   fifteen data bytes and are deduplicated by exact equality of
   length and masked data. Ordinary slots carry at most sixteen.
   LONG offsets occupy the first eight bytes, separate from the tag.
   The constructor resets readiness when falling back. A stale or
   oversized short tag could expose holes through set_len. The fixed
   mode and the tag/width construction above exclude it here.

5. **Tour.** Each 32-code quantum fits a 256-code page. A partial
   quantum ends a segment. The anchor path must be one cycle and the
   sum of accepted steps equal m. Until then all refusal paths decline
   without publishing length and any overwritten anchors are restored.
   Full-page reads use completed pages, short reads the exact initialized
   prefix. The lowest page starts at `n - pages * 512`. Before each
   page the loop reserves a full sixteen bytes per remaining short word
   below that boundary. Every LONG checks its end plus the remaining
   short allowance before crossing it. Evacuation copies precisely the
   current remainder and subsequent segments, bounded by m, into dead
   links before writing into unread tape. A clamped LONG that ends
   output has no subsequent tape read. The wide writes in the tail
   can overshoot by at most fifteen bytes into the reserved pad. LONG
   head and tail copies may overlap each other but never their source.
   They cover the full word, including lengths 16, 32 and 64.
   `set_len` only publishes the sequentially initialized prefix. Any
   repeat uses that prefix with safe Vec operations. Refusal restores
   initialized storage before replay.

The prior prototype relies on internal proofs across module boundaries.
In particular I would keep the unsafe queue consumer and raw dictionary
readers private to their producers or use checked slice interfaces in
any implementation intended to ship. The new transfer uses neither
these readers nor uninitialized storage.

## Adversarial witnesses

[The independent harness](audit.rs) exercises the tape with both empty
operands, self-concatenation, an 8192-byte escaped length, a padded
16-byte read and an over-limit append. It checks unchanged stop on
failure. A second witness writes four interleaved letters into real
queues, crosses rank 65536, deliberately splits the bands at unrelated
positions and compares every link with an independent expansion. Its
66,000-odd ranks need more chunks than fit in the allocation, so an
overflow path is unavoidable. The last tails have spare bytes.

A third witness puts all nonanchors behind a single anchor to force
both full pages and short pages. It spells 1, 15, 16, 17, 31, 32, 33,
63, 64, 65 and 159-byte words in both slot formats. It tests the
nominal length, a clamped final word, a repeated prefix and refusal on
an incomplete orbit with restoration of the original edges. The
independent words are constructed before computing the slots. The
lengths and every output byte must agree.

A seeded generator constructs arbitrary columns, including 127-byte
record splits, multiple run-width boundaries and arbitrary marked rows.
For each it asks the uncompressed plain inverse for the full answer.
The reuse test poisons the old output before each call. On native Rust
[all six named unsafe modes](logs/named-variants.txt) independently
matched 7,200 inversions each over the same 71,272,422 rows per mode.
The columns are deliberately *not* restricted to compressor output.
The separate public-API check flips bits in compressed data, truncates
items and concatenates levels and bad members. It compares bytes or
the full Debug error, including block and bit fields. The original
trusted plain reference does not use the research storage module.

[The sensitivity script](mutate.py) changes one initialized value at a
time in a separate generated copy. A corrupted literal must stop the
first witness, a shifted rank the second, and a wrong last byte of a
LONG copy the third. The unperturbed binary must pass all three. These
are value faults, so detecting them does not first require executing
undefined behaviour.

## Evidence and limits of this review

[Native U3_full](logs/native.txt) on Rust 1.99.1, opt 3 and fat LTO
completed both tour formats, the queue and dictionary cases, and all
7,200 plain-inverse comparisons. The [first fault run](logs/mutations-first.txt)
and [repeated run](logs/mutations-final.txt) each caught all three value
mutations at their intended checks. Both intact controls succeeded. The
second version compares slices, with one check for the original prefix
and one for its possible repetition. This accounts for the changed LONG
assertion line number.

The Miri interpreter was from Rust 1.102.0-nightly
`2c3183f9cef74f42992e26affac98c07c2e24ac2`, x86-64 Linux, with
`-Zmiri-strict-provenance`. The first combined execution completed its
dictionary and queue assertions, then used an excessively slow iterator
to compare the emitted words. I stopped this superseded process after
a separate [tour execution](logs/miri-tour.txt) finished both formats
and all twelve small differential cases (15,852 rows). The interrupted
run is partial. It is not the result of a complete Miri check. I
compared the two generated source trees. Only the assertion harness
differed. Under Miri the mode was always U3_full. No safety property
of the production crate, general absence of undefined behaviour, future
integration, or alternate mode combinations follows from these finite
witnesses.

I also started a dictionary-and-queue-only rerun with `--cfg queue_miri`.
I interrupted it at the finite handoff boundary after the dictionary
check, with the queue still running. Thus the queue completion observed
in the original combined process was not independently repeated to
completion under Miri. The separate tour run finished normally. The
native mutation runs finished normally. **Partial Miri coverage** is
the aggregate finding under B7. No full Miri pass is claimed.
