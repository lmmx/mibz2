# Python whole-output handover without a second buffer (15 December 2026)

Claim `python-zero-extra-copy`, mechanism `python-uninit-bytes-handover`, under the owner's
overnight direction of 15 December (#3389) and inside the abi3-py310 wheel policy. Raw rows,
harness and analysis: [2026-12-15-python-uninit-bytes-handover/](2026-12-15-python-uninit-bytes-handover/).

## What changed

`mibz2.decompress()` decoded into a `Vec<u8>` and then copied it into a new `bytes`.
`mibz2.open(path).read()`, `BZ2Reader.read()` and `readall()` collected 1 MiB `bytes` chunks
and joined them. Either way, for a moment, the whole output was held twice: about 2x the output
in peak memory (436–488 MiB for Wikidata's 200 MiB).

Now each of these calls goes through `bytes_from_vec` in `src/python.rs`. For an output of
4 MiB or more it allocates the result *uninitialised*, through the stable-ABI
`PyBytes_FromStringAndSize(NULL, n)`. It then fills the result from the back, 4 MiB at a
time, with the GIL released, and truncates and shrinks the source behind each step. On
Linux/glibc a shrinking `realloc` of a large (mmapped) block is an `mremap`, so the source's
pages are returned as the result's are touched. The two buffers overlap by no more than 4 MiB.
On Linux/glibc, whole reads now take one GIL-detached gather in `Reader.read_full` instead of
a Python loop of chunks. Elsewhere (`_HANDOVER_SHRINKS` is false) the source is not shrunk step
by step, because a shrinking `realloc` might move the rest, and a growing buffer might be
copied as it grows. So whole reads keep the 1 MiB chunk-and-join route there, and
`decompress` makes the same single copy as before into a `bytes` that is not zero-filled. A
test runs both routes on Linux. Outputs under
4 MiB still use `PyBytes::new`, unchanged.

The safe PyO3 routes cannot do this under the Limited API.
[The 28 November abi3 note](2026-11-28-explore-python-abi3-delivery.md) found why:
`PyBytes::new_with` zero-fills (and so faults) the whole result before any of the source can
go, and `PyBytesWriter` falls back to a copy.

## Decision rule (frozen in the claim before data, #3390) and result

On `corpora/wikidata.bz2` (SHA-256 `82f65ace…`, 209,700,196 decoded bytes). Base is
`origin/master` 9609e3ae; the candidate is that plus this change, both release abi3 wheels.
Each measurement is a fresh process, with wall, CPU and `ru_maxrss`. There were 7 interleaved
rounds (alternating order) at threads 1 and 4, on a 4-vCPU cloud VM (not the workstation).
Ratios are candidate/base: the geometric mean of paired ratios ±2 SE, and the medians.

| call | t | wall gm | CPU gm | peak RSS median (MiB) |
|---|---|---|---|---|
| `decompress` | 1 | 0.939 [0.865, 1.020] | 0.941 | 436.3 → 241.3 (**−44.7%**) |
| `decompress` | 4 | 0.994 [0.945, 1.047] | 0.995 | 468.4 → 298.7 (**−36.2%**) |
| `open().read()` | 1 | 0.912 [0.838, 0.994] | 0.913 | 438.5 → 242.5 (**−44.7%**) |
| `open().read()` | 4 | 0.989 [0.961, 1.018] | 0.996 | 472.0 → 288.8 (**−38.8%**) |
| `BZ2Reader.read()` | 1 | 1.017 [0.935, 1.106] | 1.022 | 438.4 → 242.5 (**−44.7%**) |
| `BZ2Reader.read()` | 4 | 0.950 [0.913, 0.989] | 0.991 | 469.3 → 283.8 (**−39.5%**) |
| `read(1 MiB)` loop | 1 | 1.015 [0.883, 1.167] | 1.009 | 42.8 → 42.8 |
| `read(1 MiB)` loop | 4 | 0.998 [0.951, 1.047] | 1.019 | 100.4 → 102.3 |
| line iteration | 1 | 0.903 [0.806, 1.011] | 0.899 | 40.3 → 40.3 |
| line iteration | 4 | 1.012 [0.954, 1.072] | 0.998 | 101.6 → 95.1 |

1. **Exactness: pass.** All 67 Python tests passed on the candidate (65 at the measured head, plus the two-route test added after it). They include new ones at
   13,000,007 bytes (past the 4 MiB step, at a length no step divides) for `decompress` at 1,
   2 and 4 threads, multi-stream, `open().read()`, `readall()`, a partial read then the rest, a
   sized read past the step, corrupt-CRC and truncated input. The new tests also pass on base,
   so behaviour is unchanged. Every measured output matched base on SHA-256 (the first 12 hex digits are printed in the raw rows).
2. **Memory: pass.** Peak RSS fell by at least 30% in every measured cell: −36.2% to −44.7%.
3. **No harm: pass after the rule's rerun.** Medians above 1.02 were `BZ2Reader.read()`/1
   (wall 1.081, CPU 1.084). In the same run, `open().read()`/1, which takes the same code path,
   was 0.886, and unchanged line iteration/1 was 0.800, so the instrument's spread was larger
   than the rule. As the rule requires, the cell was rerun with a same-binary arm, n = 15
   interleaved (`aa.txt`). Candidate/base was median 0.991 (gm 0.982 [0.946, 1.020]), and
   base/base was median 1.008. The point does not reproduce. `read(1 MiB)`/4 CPU, median
   1.017, is under the bar and lies inside an interval that crosses 1.
4. **B5:** the safety argument is below. The independent adversarial review is pending; the
   PR does not merge before it.

**Verdict: PASS** on the frozen rule. Merge still waits on the B5 review. A workstation
confirmation is not required by the rule. If it is run, it should be the release's own Python
measurements, not a separate screen.

## B5 safety argument (`bytes_from_vec`, src/python.rs)

The unsafe operations are: the FFI calls `PyBytes_FromStringAndSize(NULL, len)` and
`PyBytes_AsString`, `Bound::from_owned_ptr_or_err`, `cast_into_unchecked::<PyBytes>`, and
`slice::from_raw_parts_mut` over the content.

- **Allocation.** With a NULL source, `PyBytes_FromStringAndSize` returns a new reference to
  an exact `bytes` of `len` bytes whose contents are uninitialised, with the terminating NUL
  set. On failure it returns NULL with `MemoryError` set, which `from_owned_ptr_or_err`
  raises. Before anything is written, the object is owned by `obj` (a `Bound`), so an early
  return or panic drops it normally. The GIL is held (`py: Python<'_>`). `len` comes from a
  checked `Py_ssize_t::try_from`.
- **Type.** The object was just created by `PyBytes_FromStringAndSize`, so it is an exact
  `bytes` and `cast_into_unchecked` is sound.
- **Pointer.** For an exact `bytes`, `PyBytes_AsString` returns its inline content pointer.
  It is never NULL there, and is checked anyway: a NULL raises instead of forming a slice. That is `len` contiguous bytes, valid while the object lives
  and never moved (CPython objects do not move).
- **No aliasing.** Until `bytes_from_vec` returns, `obj` is the only reference to the object.
  Nothing has been published to Python, so no Python or Rust code can reach it while the GIL
  is released for the fill. `obj` is not used inside `detach`. The `&mut` slice is the only
  access to the content for its whole lifetime, and that lifetime ends before `obj` is
  returned.
- **Uninitialised memory.** The slice is formed as `[MaybeUninit<u8>]`, so nothing reads the
  uninitialised contents as `u8`. `move_back_first` (safe code) writes every byte: it asserts
  `dst.len() == src.len()`, and each step writes `dst[at..end]` with `end` the current source
  length and `at = end - min(step, end)`, until the source is empty. So the written ranges
  tile `[0, len)`. Python sees the object only after that.
- **Panics.** A panic inside the fill (only the length assert, which the caller satisfies by
  construction) unwinds out of `detach`, drops `obj`, and frees a `bytes` that Python never
  saw. CPython never reads its contents on deallocation.
- **Platforms.** Only the stable-ABI functions above are used, so abi3-py310 is unchanged.
  The per-step shrink is compiled only for `linux`/`gnu`.

**Proof scope and tests.** The safe helper `move_back_first` lives in `src/handover.rs`, which
has no PyO3 dependency. It is checked under Miri
(`handover::b5::miri_move_back_first_writes_every_byte`, selected by the repository's Miri job
since the B5 review's correction): every length in {0, 1, 2, 7, 8, 9,
63, 64, 65, 257} against every step in {0, 1, 3, 8, 64, 65, 300}, reading back through
`assume_init`, so an unwritten byte would be reported. A length-mismatch test covers the
assert. It also passes locally under nightly Miri. The FFI part cannot run under Miri. It is exercised
by the differential Python tests against the stdlib `bz2` (libbzip2) output, at sizes that
cross the step boundary, with error paths.

**Mutation testing (manual, on `move_back_first`):**
- writing from the wrong source range: killed;
- writing one step only (`while` → `if`): killed;
- a larger step (`at` one byte lower): survives. It is an equivalent mutant for correctness,
  since it changes only the overlap bound, and the RSS measurement covers that.

**Fuzzing.** The decoder's fuzz targets are unchanged. The new code depends only on the
output's length, which the unit test sweeps exhaustively over small lengths and steps.

**Independent review:** #3394 review 6342646580, at 66968578, by a peer who had
independently built the same mechanism (stated in the review). It found no safety defect. It
requested that the Miri test run in CI, which is done here with `src/handover.rs` and the
`miri.yml` selection. It suggested a NULL check on `PyBytes_AsString`, also done. It noted
three follow-ups, none of which changes safety:
- Ctrl-C during a multi-GB whole read: one detached gather, as `decompress` already was;
- the reader mutex held across `detach` (pre-existing);
- PEP 782 soft-deprecating the NULL-filled pattern in 3.15 (the stable-ABI behaviour stays).
Its independent replication agreed with this result (for example, `decompress`/1 437 → 245 MiB).
