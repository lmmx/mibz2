# CRC-carrying RLE1 boundary transfers

Claim: decoder-composition--rle1-crc-transfer-summary

## Prospective contract (2 December 2026, before implementation or data)

Extend the exact five-case RLE1 transfer from
`research/composition-probes/rle1-boundary-summary` at
`19feff7eb3922a18e655d4e14b1837cd06a3a41e` with the CRC of its emitted bytes.
The input is an already ordered pre-RLE1 byte chunk and an arbitrary pending-run
state. Output is its outgoing state, emitted length and non-reflected CRC-32
linear action. Composition must not read the original or decoded bytes.

Preserve successful output, `RunUnfinished`, and the partial output CRC on that
error; defer the final pending run exactly as the existing scalar reference does.
CRC uses polynomial 0x04c11db7, initial register 0xffffffff and final complement
(`src/crc.rs`); distinguish the zero-seeded linear remainder from the final CRC.
A pending count's incoming byte is arbitrary: merely adding a CRC to each old
normalized row is insufficient. Test a prefix-substitution correction, or report
a counterexample. Empty chunks are identity. No production source changes.

Budget: 75 minutes and 120 CPU seconds of local reference checks. Standard-library
Python only; no workstation run, dependency or native performance claim. Freeze
exhaustive binary strings through length seven and all partitions, every 1,025
incoming states on selected chunks, all byte-valued counts, arbitrary CRC seeds,
three-way associativity, seeded run-heavy inputs and malformed final runs.
Cross-check CRC with an independent bitwise recurrence and the standard check
vector 123456789 = 0xfc891918. Record source hashes, commands and counts.

Decision: retain the operation if all exactness checks pass. Give its proof,
storage and paid construction/composition costs, including matrix precomputation,
not a decoder speedup. Test a closed-form homogeneous-run constructor as the
bounded algebraic variant; account separately for discovering runs and writing
output. The next useful native integration must price a real word/chunk producer,
prefix planning, expansion and CRC against production. This does not solve BWT
ordering, malformed bitstreams, parallel scheduling or production adoption.

## Operation and argument

For bytes w, let C0(w) be the polynomial remainder starting at zero, and Z_n the
linear operator that appends n zero bytes. Store an action (n, r) with n=|w| and
r=C0(w). Its effect on any initial register s is Z_n(s) XOR r. Concatenation is

    (n, r) then (m, t) = (n+m, Z_m(r) XOR t).

This action is associative because byte concatenation is associative and zero
advances compose. Final bzip2 CRC is Z_n(0xffffffff) XOR r XOR 0xffffffff.
Empty action (0,0) is identity. The polynomial is non-reflected; zlib's usual
reflected-CRC convention is not used.

A nonempty chunk beginning with f stores the same five normalized cases as the
existing boundary transfer, now with an action instead of only emitted length.
Cases are empty and pending (f,k), k=1..4. Let the incoming state be (c,k).

- k=0 or c=f: apply the stored case.
- k=1..3 with c!=f: flush c repeated k times, then append case zero's action.
- k=4: the first byte is a count. Its first emission is c repeated m=4+f times,
  and the remainder of the chunk starts from empty, independent of c. Stored
  case four emits f repeated m times followed by that same suffix. If the stored
  action is (n,r), replace its remainder by

      r XOR Z_(n-m)(C0(c repeated m) XOR C0(f repeated m)).

The substitution changes neither length nor outgoing RLE1 state. This is the
missing byte-valued correction: the earlier length transfer could ignore c in
case four, whereas a literal CRC lookup cannot. No suffix bytes are needed.

Composition applies the two summaries to each of the left chunk's five normalized
states and concatenates their actions. Its first byte remains the left first
byte. The cases above cover every incoming state, so the result is the exact
summary of concatenation and is associative, including empty chunks. At block
end, pending 1..3 appends that final run; pending four returns `RunUnfinished`
without appending it. The resulting action describes precisely the partial bytes
emitted by the scalar reference even on that error. It is diagnostic there,
not an accepted block checksum.

For a supplied homogeneous encoded run (c,n), row k has q,r=divmod(n+k,5), emits
q*(4+c) copies of c and retains r copies (or empty). Binary repetition builds
that action without producing those output bytes. A count byte equal to c still
consumes a count position. This constructor preserves the earlier counterexample:
uniform encoded bytes never synchronize the five phases.

## Paid costs and limits

`probe.py` is a deliberately simple executable specification. General construction
runs five transitions per encoded byte and materializes each case's emitted bytes
before computing its CRC. It is not a fast producer. Those temporary buffers and
five CRC scans are paid, along with actual expansion and output allocation by a
real consumer. This operation by itself saves none of the output writes.

Application and composition use only states, lengths and remainders, with no byte
buffer. One composition performs ten summary applications and five action joins.
Each zero shift uses at most logarithmically many 32-bit matrix-vector operations;
repeated-byte actions use binary doubling. Pending-prefix corrections have at most
259 bytes. Precomputing each zero-shift power costs 32 matrix-vector applications;
its 32 columns occupy 128 logical bytes. The reference caches at most 64 powers
(8 KiB of raw column values; Python objects cost more) for lengths within u64.
The Python API itself uses arbitrary-size lengths and is not a native overflow
policy. Five states (byte and count), five u64 lengths and five u32 remainders plus
first-byte/empty markers require 72 logical bytes before layout padding; actual
Python object memory is larger. A native implementation must check additions,
expanded-output limits and allocation errors.

The closed-form constructor avoids scanning a run only when a producer already
supplies its byte and encoded length. Run discovery otherwise requires a scan.
CRC combination does not determine inverse-BWT chunk order, validate cycles or
orig_ptr, or establish whole-decoder corruption equivalence. It also does not
remove prefix planning or justify parallelism on small chunks. No performance or
production-adoption verdict follows from reference exactness.

## Recorded checks and disposition

Run `python3 research/composition-probes/rle1-crc-transfer-summary/probe.py`.
The frozen reference suite passed on Python 3.12.14: 65 independent bitwise CRC
checks, 10,923 exhaustive partitions, 7,423 three-way associations, 41,000 arbitrary
state checks, 65,536 count-byte/substitution pairs, 500 seeded chunk/roundtrip
cases and 5,120 homogeneous-run comparisons. Seed: 20261202. `results.json`
records counts and SHA-256 hashes of both reference scripts and production CRC
source. No native timings or full-decoder tests were run.

The explicit naive-lift counterexample is encoded chunk `00 7a` with four pending
`41` bytes. Both cases emit length four, but the actual output is `41 41 41 41`:
CRC0 is d99547f5, while the normalized row emits zeros and stores CRC0 00000000.
The correction gives the exact reference result. The trailing `7a` remains pending
until a later chunk or final flush; it is not part of this chunk's emitted action.

The logarithmic constructor also represents 10^12 encoded ff bytes as an action
for 51,800,000,000,000 output bytes without allocating them. That row is an
algebraic demonstration, not an independently materialized enormous test or an
allowed decoder output allocation.

**Disposition: exact reusable CRC-carrying transfer, unpriced.** This closes the
CRC-specific connection left open by the earlier RLE1 boundary reference. The next
useful step is one native composition with an existing labelled-word producer:
cache summaries for reused words, plan actual segment order, then price producer,
summary construction, prefix actions, expansion/output writes and CRC together
against contiguous production RLE1 plus CRC. A separate five-scan summary pass
has no demonstrated benefit. Use the existing decoder-composition programme if
that paid question becomes justified; no new queue run or adoption claim follows.
