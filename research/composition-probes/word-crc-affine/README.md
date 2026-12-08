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

## Result: exact operation; no qualified performance win

Source for corrected runs: `06ea584d` (the subsequent `7f16a402` removes only
rebuildable tracked artifacts). Both profiles pass **2,959** exactness checks,
including the known CRC of `123456789`, all 511 binary words of lengths 0..8
under five initial registers, 304 seeded boundary-length checks, and 100 seeded
multiword output/checksum comparisons. Every timed call has the expected CRC;
the pre-timing comparisons also check the entire output vector. This establishes
the tested summary operation; it does not establish a new CRC algebra theorem or
whole-decoder equivalence.

The frozen screen yields **zero wins, two valid disjoint slowdowns, one valid
inconclusive cell, and 37 invalid-spread cells** out of 40. Portable fixed 1-byte
and 8-byte words with paid tables are respectively **1.249661x** and
**1.133010x** the control CPU median, with non-overlapping ranges. Portable mixed
1..16 with cached tables is inconclusive (median **1.067583x**, overlapping
ranges). Every native-JCC cell fails the frozen spread bound. Longer-word
medians are sometimes lower, but their noisy cells do not qualify a speedup or a
break-even length. No unchanged retry was made. The original schedstat timing
files remain VOID; corrected-clock rows are judged separately, not pooled.

This is a scoped obstruction to adding this summary to short reused-word
spelling on this VM, not a general impossibility result. Both paid metadata and
cached-table rescue failed to establish a benefit under the frozen screen. The
operation remains usable for longer, already decoded reused labels, but these
measurements cannot rank that opportunity. No claim about i9, Wikidata, RLE1
fusion or 10 GB/s follows. Stop this screen; do not queue a workstation run from
it. A materially new investigation could first establish that an actual longer
return-word consumer has enough repeated *post-RLE1* labels to amortize the
metadata, then price it in that complete consumer under its own ownership. No
new adoption claim is warranted by these synthetic, mostly invalid timings.

### Contract and memory boundary

The summary is an affine map on the uncomplemented 32-bit CRC register. For a
word `w`, write `A_n(s)` for the CRC transition through `n` zero bytes and `b_w`
for `update(0,w)`. Each bit step is linear over GF(2), so
`update(s,w) = A_len(w)(s) XOR b_w`. Composition preserves order:
`(A_v, b_v) after (A_w, b_w)` has offset `A_v(b_w) XOR b_v`. Initial state is
all ones and only the final result is complemented. Empty words use the identity
transition. The implementation constructs the four lookup tables from the 32
basis states; it does not confuse the finalized checksum with the zero-state
residue.

The existing Open dictionaries hold pre-RLE1 bytes. In particular, `AAA | A,2`
is a valid split of encoded `AAAA,2` that expands to six As. Summarizing the two
raw labels hashes five encoded bytes instead. Word-local summary reuse therefore
needs an independently proved RLE1 boundary condition or stateful decoded-label
construction. The dictionary-based timing fixture deliberately starts *after*
this unresolved decoder step. It charges output copying, dictionary residues,
length mapping, allocation and table creation (or persistent cached tables), but
not discovery of dictionary words or ID selection. Those are common given inputs,
not zero-cost steps in a proposed decoder. Malformed bzip2 errors are not tested
or changed by this standalone operation.

Extra storage over the common dictionary, ID sequence and output is 4,096 bytes
of shift tables per distinct length (65,536 bytes for mixed 1..16), 4,096 bytes
for 256 `(table_index, residue)` tuples on this 64-bit target, 2,048 bytes of
length-vector capacity, and the box-pointer vector (8 bytes per length). Table
construction also uses 128 bytes of basis capacity and a zero-byte buffer up to
the maximum word length. Allocator overhead and RSS are not measured. Both arms
have identical output allocation and dictionary/ID inputs; fixed1 uses a large
32 MiB ID vector and is a synthetic stress case, not an Open block shape.

### Reproduce

From this directory, with Rust 1.90.0:

```sh
cargo run --locked --release -- --verify-only
cargo build --locked --release
taskset -c 0 target/release/word-crc-affine > portable-new.tsv
RUSTFLAGS='-C target-cpu=native -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp' cargo build --locked --release --target-dir target-jcc
taskset -c 0 target-jcc/release/word-crc-affine > native-jcc-new.tsv
python3 summarize.py
```

Do not overwrite frozen results. `summarize.py` reads the committed corrected
files and emits their exact 40 verdicts. Each raw row times eight full output
constructions, so divide its times by eight for one 4 MiB output. The host is a
shared five-vCPU Intel Xeon Platinum 8573C KVM environment with runtime CLMUL
selected, not the target i9. All CPU-clock timings and matching monotonic walls
are retained. Exact source, toolchain, host and binary digests are recorded under
`results/`. Total work remained within the frozen effort and CPU budgets.
