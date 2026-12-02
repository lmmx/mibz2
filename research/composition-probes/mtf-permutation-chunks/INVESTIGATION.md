# Rank-labelled MTF chunks

## Frozen question and scope (2026-12-02, before measurements)

Claim: `decoder-composition--mtf-permutation-chunks`.
Source: `src/mtf.rs` at `ad5d4003aab95d05926a871748a2597140918b56`.

Can a chunk of scanner-produced MTF/RUNA/RUNB symbols be evaluated with an
identity alphabet, then translated by a compact incoming permutation, producing
exact last-column bytes, counts and ordered errors? This is distinct from the
already implemented block-parallel fused scanner: it exposes parallelism *inside*
a block's serial MTF phase.

The executable contract is successful last-column bytes and counts, or the same
`RunTooLong`/`BlockTooLong` error as the scalar source. It covers scanner-valid
symbols (`0..eob`, `eob=q+1`, `1<=q<=256`), arbitrary injective byte alphabets,
missing EOB, symbols after EOB, and truncated runs. It does not expose partial
scratch contents after errors and does not validate compressed Huffman input.

The frozen acceptance rule is zero mismatches in bounded exhaustive small
alphabets, all incoming alphabet permutations for the small exactness cases,
seeded large cases, and specifically adversarial run/cap/error-order fixtures.
A useful result must state the composition law, seam rule, exactness boundary,
full logical work/storage costs, and a concrete native implementation test.
Any counterexample is repaired and retained. This is exploratory structural
research, not an adoption registration or a decoder speed claim.

Budget: 60 minutes of engineering from 16:08 UTC, at most 120 seconds per
verification command and at most 500,000 exhaustive fixtures. Native Rust is
not installed in this environment (`rustc: command not found`); do not substitute
Python timings for a native performance result. A native comparison is an
explicit unmeasured next step, not a queued or passing run. No production,
workstation, unsafe, queue, or new spending changes.

Variants within this investigation: expanded rank-labelled bytes versus compact
rank-labelled run events; favour compact events if exactness preserves ordered
errors and avoids expanded scratch. Price chunk discovery, local MTF work,
permutation prefix, remapping, expansion, histogram and storage explicitly.

## Logical-cost census registration (16:12 UTC, before census)

The exact adapter is now pinned at `43c3523e9fba441c75346732689d3bfcdc66ec18`.
To distinguish an operation from a cost-free parallel oracle, generate a cyclic
BWT of the first 32,768 bytes of `src/lib.rs` and `src/rle.rs` at that commit,
and two explicitly synthetic 32,768-byte controls (constant byte, seeded uniform
bytes). Encode their last columns with an independent forward MTF/RLE2 encoder.
For chunk targets 256, 1024 and 4096 encoded symbols, record input symbols,
chunks, local events, permutation entries, and compact-layout byte estimates.
Verify the composed output directly against the known last column. These are
small structural fixtures, not primary Wikidata or benchmark timing evidence.
The frozen decision is whether expanded-rank and compact-event scratch change
which representation is affordable; no threshold will qualify a decoder change.

## Paid storage rescue (after the first census)

The two source-text fixtures produce 14,562–15,027 events for 32,768 output
bytes: even packed 5-byte events exceed expanded rank-byte scratch. Keep that
negative result. Test a distinct state-only/two-pass variant: first derive only
final permutation, emitted length and ordered local error; validate prefix
lengths before allocating output; replay each chunk with its resolved incoming
alphabet directly into its final interval. The exactness rule is unchanged.
This trades a second local MTF pass for removal of event/expanded-label scratch,
and makes malformed expansion bounded before output allocation. The Python
reference collects output pieces; a native disjoint-output implementation is
still unimplemented and unpriced.

## Native capability recovered; frozen local screen (16:23 UTC)

The public Rust 1.99.1 manifest is available, and a clone-local minimal toolchain
has now installed successfully. This supersedes the earlier environment blocker;
retain the earlier observations and append the resolved incident receipt.
The remaining original 60-minute budget is unchanged.

Build a `#![forbid(unsafe_code)]` native harness against this checkout's mibz2.
Compare current detected-kernel MTF with two fully paid adapters: identity-label
native decode plus reverse-output permutation extraction/remapping; and scalar
state-only summaries plus native direct replay. A cheap symbol-only length/error
pass precedes the identity adapter so malformed input is rejected and output
allocation bounded before expanding all chunks. Count discovery, copying symbol
slices needed by the public API, summary, prefix, allocation, mapping, histogram
and thread creation. All native algorithms return the same successful bytes and
histogram, or the same ErrorKind as the existing scalar and detected kernels.

Use the first 16 nonempty blocks of the pinned Wikidata corpus (constructed from
origin/bench-data's checked windows), plus source text generated deterministically
from sorted src/*.rs files, and constant/random small guards. Native correctness
also covers the existing small exhaustive and adversarial cases. Targets 4096
and 16384 encoded symbols, workers 1 and 4, eight alternating paired rounds;
default x86-64 and JCC-32B builds, warm in-memory scanner output. Scanner time,
BWT and the rest of decompression are excluded and explicitly unpriced. This is
a local MTF-stage feasibility screen on the available five-vCPU VM, not an i9
result or whole-decoder gain. Keep all rows; no unchanged retry to pass. A
candidate needs a consistent stage win against the native control before any
whole-decoder implementation is justified; otherwise record the scoped loss and
its remaining lever. No workstation queueing under this investigation.

Before native timing, include a four-worker block-parallel MTF control as well.
This distinguishes adding four cores to one block from a win over the existing
independent-block division of work under the same four-core allowance. The
block-parallel control retains the returned block vectors until the batch ends;
the intra-block candidate drops one block result before the next. Report that
memory/lifecycle distinction rather than claiming whole-decoder equivalence.

## Native result

Both native variants are exact (19,948 candidate comparisons), but all 256 paired
Wikidata/source-text candidate rows are slower in the registered screen. Code,
inputs and all 640 timing rows are preserved. Scoped STOP on identity materialise/
remap and scalar-state/native-replay adapters; no whole-decoder adoption follows.
The readable report retains storage costs, shared-VM noise, block-control lifecycle
differences and the small-sample/MTF-stage limits. The initially missing compiler
was recovered, so it is no longer the reason to stop. The exact law remains useful;
the tested paid implementations supply no surviving speed advantage to qualify.
