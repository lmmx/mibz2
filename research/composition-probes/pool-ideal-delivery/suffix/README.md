# Keep the evacuated suffix at its original code width

Final paid variant under the parent's registration, before data. The shared-VM CE
oracle crossed jointly, without resolving an individual or complementary factor.
That gives the construction-to-emission boundary a budget for a small, fully paid
implementation. The particular opportunity comes from the #3200
[diagnostic counter](../../out-tail-packed-tour-inline-flat/results/diag_rescue.tsv).
All three OT2_U16_OSF rows recorded 65,148,360 logical suffix bytes on Wikidata x4.
That counter counts two bytes per code. The tour evacuates each code into a four-byte
slot of the dead construction edges, then reads that slot in the spelling loop. Two
native codes per slot could cut up to 130,296,720 logical bytes of stores and loads
per x4 without a new pool. This is potential logical movement, not DRAM traffic.

Unlike #3200's costly 12-bit packing across the entire tour, keep the 16-bit coding,
the hoisted page test and every tour lookup. Change only the evacuated suffix.
Append two codes per dead edge and join partial pairs at page boundaries. Read
only the exact number of valid codes. Keep the existing short-cycle repeat,
overrun clamp and stock fallback conditions. No unsafe code or extra persistent state.

Use the same source and compiler, default-feature driver, VM protocol, output and
liveness checks, two matched API pairs and 8 complete rounds as
[the recycling comparison](../reuse/README.md). Compare directly to an unchanged
control. The shared harness calls its candidate arm `size`, here the reduced suffix
size. Require exact round and process identities, two untimed byte comparisons per
arm to the libbzip2 reference and both 132-case stress runs. Also test odd, even and
empty suffixes at every page boundary and run the library's Open tests. Recommend a
new physical comparison only with all checks passing, at least one paired 95% upper
bound below one for wall time, neither lower bound above one and neither median
peak RSS more than 5% above control. An incomplete comparison has no score.
Effort ends on 15 December 2026 at 11:46 UTC. No third additional paid variant.

## Candidate and reproduction

The first partial page has already been decoded into a stack buffer. Convert this
one page to little endian in a replacement stack buffer of the same size as the
old one. For every subsequent page, load four bytes directly into a single edge.
After an odd code the high half is zero. The next nonempty append first joins
its initial code into that half, then handles pairs and at most one more odd code.
Each prefix of length k therefore needs exactly ceil(k / 2) of the m obsolete edges.
A successful tour has already covered exactly m visits, so the suffix count never
exceeds m. Only the low half is read from an odd final slot. The spelling loop
keeps its clamp and repeats short cycles before returning.

The registration is commit `9f49fb5bb`. Use a clean checkout with the same pinned
inputs as the primary study, and `$input` as in the recycling comparison.

```sh
d=research/composition-probes/pool-ideal-delivery/suffix
python3 "$d/evaluate.py" --build
python3 "$d/evaluate.py" target/suffix-paid --input "$input" > target/suffix-score.json
python3 "$d/evaluate.py" target/suffix-paid
```

For the unit tests use a separate local checkout at the same commit. Apply
`git apply "$d/size.patch"` there and run
`cargo test --offline --locked --lib open:: -- --test-threads=1`.
The new test covers all 66,049 ordered pairs of lengths from 0 through 256,
including an empty append between each pair, and checks the first untouched edge.

## Verify the complete handover

The untimed `witness/compare.py` builds disposable copies of the same two decoders.
It records every code at the return from evacuation, before spelling. The control
converts each edge to a checked 16-bit value. The candidate uses the new code
iterator. The witness decodes through lending with two workers, checking every
byte against libbzip2, then sorts the complete suffixes to remove worker completion
order. Length-prefixed records must match byte for byte, retaining every code and
within-block order. The slot count includes the final partially occupied word on
odd suffixes. Run this after `--build` with

```sh
CARGO_BUILD_JOBS=1 python3 "$d/witness/compare.py" "$input"
```

## Observations at 098bcdbe46c9107b3c34fe78fcfcc47ac3cbcff9

The first untimed prototype passed the handover check. Clippy identified
`slice::as_chunks` as newer than the crate's Rust 1.80 minimum. Before any timed
runs, the implementation switched to `chunks_exact`. Fresh builds passed the handover and correctness
checks. Both prototypes produced the same multiset digest. Only the second was timed.
On Rust 1.99.1, library Clippy passed with warnings denied. The Open unit tests
passed 56 cases with five pre-existing ignores. Both timed builds passed all
132 reader and error cases, including early termination.

The [untimed witness](results/witness.json) matched all 233 suffixes, including
115 with an odd final code. The 8,143,545 codes fit in 4,071,830 slots.
That saves 16,286,860 bytes of edge slots per x1 on each full write and read.
It leaves the allocation unchanged. The spelling clamp can end a read early,
and cache effects and other temporary accesses are outside this accounting.

All 32 [raw processes](results/paid/raw.jsonl) passed the output and dispatch checks.
Their SHA-256 is `c1c024a352391ea4ecf557208964750a1ee588cba27af5560ee2856c3ab9a1e6`.
The [score](results/paid-score.json) reproduced byte for byte. Ratios compare
the packed suffix with the same API on the control. Intervals are paired 95%.

| API | Wall ratio | Process CPU ratio | Median peak RSS ratio |
| --- | --- | --- | --- |
| Read | 1.398 [0.848, 2.305] | 1.367 [1.180, 1.584] | 1.063 |
| Lending | 1.362 [0.632, 2.933] | 1.043 [0.766, 1.421] | 1.006 |

Neither elapsed-time interval resolved a gain. Median Read peak RSS exceeded
the 5% guard, even though the patch adds no persistent allocation. CPU covers
all three passes. On Read its interval sits wholly above one. Under the frozen
rule this implementation does not advance to its own physical comparison.

A post hoc inspection found concrete overhead at spelling. In the recorded
release builds `nm -SC` reports `spell_evac_u32::<false>` grows from 0x2c7 to
0x3e0 bytes. With `objdump -dC -M intel`, the stack reservation grows from
0x28 to 0x88 bytes. The packed iterator checks the active half and reloads
a code from a stack pair. The control advances by four bytes per step.
These observations are specific to this build. They cannot attribute the
observed process CPU cost to that loop alone. If the physical model supports
this boundary, the next discriminating implementation would spell both codes
of a pair inline, clamp each separately and peel only the final odd word.
The two extra variants allowed under the current registration are spent.
