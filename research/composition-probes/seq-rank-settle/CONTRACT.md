# Reader contract and remaining review

This is an x86-64 release-build experiment, not a portable feature gate or
an independent B5 review. Nothing is installed in the repository's decoder.
The reader runs on the calling thread, with the normal detected kernels.

## State and failure paths

* `Seq::fill` first returns any sticky error. It can start scanning only
  when `at == out.len()` and it has not seen EOF. A live reference to a
  lent block prevents a second mutable borrow of the reader. Consequently
  the old initialized length can be kept until the scanner returns a block.
  A scanner error or EOF leaves the old cursor exhausted. A retry cannot
  expose any consumed bytes.
* On a complete block, set the cursor to zero. Set the stock symbol
  route once. The writer keeps its own eligibility checks, including the
  symbol-count bound. The proposed writer can decline on CPU features,
  symbol characteristics, row or strip bounds, or a later failure. The
  original compact symbols are borrowed immutably throughout. The output
  is exclusively borrowed as a workspace. A refusal clears the length and
  replays those symbols with the original route bit. The normal decoder
  then consumes it. The fallback has to work even if construction and the
  walk have already overwritten the workspace.
* On success, clear the route bit. Only a verified block is exposed.
  A block CRC mismatch clears the buffer, records the original block index
  and bit, and is sticky. The scanner still verifies member and stream
  structure. The separate `read_to_end` implementation and the fallback
  after partial reads are unchanged. The trial does not give a caller
  ownership of unchecked bytes.
* In the extra consumer comparison only, plain walk uses `scratch.ll`.
  Its destination is cleared before `finish`. The existing `finish`
  truncates an erroneous append to the previous length. Both positions
  pay for the same fallback and public `Read` copies.

## Lazy storage

Only the proposed rank field changes type. It starts empty, with no
allocation in `Runs::default`. The first mutable access to the writer's
strips after the literal check creates a default, fully initialized box.
There is no take, exchange or reallocation of that box. The producer can
reuse it on the next block. Partial state from a rejected block is never
consumed. The writer clears strips and initializes queues before use.
Immutable access requires the initialized box. That follows the successful
writer or a previous mutable access in the writer.

The proposal's raw pointers are into the output allocation, the strip
vector and the link/cut vectors. The writer sizes the destination before
forming queue pointers. It reserves the strip capacity and calls
`RankQueues::begin` before its stores. The queue and strip allocations are
distinct, and no destination growth or exchange occurs between those
stores and the end of construction. The box is not a new place to keep a
pointer across calls. Coverage and storage assertions are in
[the check log](results/lazy-checks.txt).

## What Miri checked

Both of the imported writer's [focused tests](results/miri.txt) passed
under Miri with the lazy storage in place. They exercise chunk splits,
strip bounds, list depths, a crossing of 65,536 retained rows and several
refusals. The positive test rejects a disabled writer in this build. This
covers individual producer calls. It does not exercise whole-reader state
transitions under Miri. To reproduce after building the lazy overlay, with
the nightly Miri and rust-src components installed, use

```sh
(
    cd "$work/lazy"
    export RUSTFLAGS='-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt,+sse4.2,+pclmulqdq'
    export CARGO_TARGET_DIR="$work/lazy-miri"
    cargo +nightly-2026-12-24 miri setup
    cargo +nightly-2026-12-24 miri test --lib --locked -j2 -- miri_front_ranks
)
```

## Limits

The experimental overlay imports the unsafe writer and existing consumers
by pin. It changes the storage accessed by that writer. Recheck bounds,
initialization, pointer lifetimes and aliasing under the new storage
contract in the independent review. A short differential or Miri test is
not a proof of safety. A production port needs the normal B5 evidence on
the exact code, the portable and feature-disabled builds, trace and test
accounting, the default library CI and independent physical review. The
VM verdict cannot introduce a default or decide another proposal.

## Differential reader fuzzing

The pinned crate's [read-api fuzz run](results/read-api.txt) completed
2,041 cases with zero failures. It includes 680 short-source cases,
511 partial `fill_buf` / drain cases and 1,020 string checks. Two cases
accepted by libbzip2 were refused with the decoder's documented
`Randomised` error, which the harness records separately. The check is
upstream of this change in `src/block.rs`. The harness is time-limited,
so a replay with the same seed can cover a different length of the case
sequence. It supplements the fixed edit transcripts. Reproduce with

```sh
(
    cd "$work/lazy"
    CARGO_TARGET_DIR="$work/lazy-default" cargo build --release --locked --example fuzz -j2
    mkdir "$work/read-fail"
    taskset -c 0-3 "$work/lazy-default/release/examples/fuzz" 180 39403628 "$work/read-fail" read-api
)
```

## Checks after independent review

[Review 6496139119 at c8bd0071](https://github.com/lmmx/mibz2/pull/4012#pullrequestreview-6496139119)
raised no B5 objection to the reader storage as a research overlay. The
reviewer found an important blind spot in the damaged-file harness.
`Seq::read` checks the sticky error first. `BzReader::fill_buf` can return
any remaining bytes without asking `Seq::fill`, so the length on a CRC
failure matters even if every `Read` result is correct.

[bufcheck.rs](bufcheck.rs) checks a bad block CRC and a bad stream CRC,
both immediately and following a verified member. It consumes at most
4,093 bytes at a time. After the error it interleaves two further reads
and two further buffer requests, checking the error kind, values, block
and bit. A final valid member remains unreachable. At levels 2 and 9,
[all eight cases](results/bufcheck.txt) matched stock in both layouts
for both versions of the producer. No change to the measured reader.

The [negative control](bufnegative.py) generates U in a temporary
directory and deletes only the clear on the rank CRC mismatch. A
level-1 member with a damaged block CRC now exposes 99,000 unchecked
bytes on the next buffer request. [The check rejects it](results/bufnegative.txt).
Run `bash "$d/bufcheck.sh" "$w"` after the [compatibility build](SMALL_RESULTS.md#reproduce-this-comparison-only)
and `python3 -B "$d/bufnegative.py" "$inputs/wikidata.bz2"` from the
repository root.

**Panic boundary.** The ordinary error paths above are distinct from
resuming a reader after a caught internal decoder panic. The measured
reader resets `at` before construction. An unwind at that point could
leave its workspace visible. We know of no input that triggers that
panic. Discard the reader after a panic. A production port should
isolate unpublished workspace until success, including during unwind,
and add a forced-panic check. Merely retaining the old offset is
insufficient when resizing can grow the vector beyond it.

## Exercise the revised writer across reader calls

[miri_reader.py](miri_reader.py) prepares a separate U tree. The test
uses the first 99,000 decoded bytes of Wikidata at level 1. It reads 77
bytes through `Read`, borrows and consumes the rest, then presents the
same compressed member with a bad block CRC. The reader must report the
same sticky error via both interfaces. An added assertion requires a
rank result on each block, so fallback cannot satisfy this test.

Use a fresh directory containing no previous `miri-reader` tree. The
normal test and Miri commands below use the same feature flags. The
check does not change the binaries used for timing. Miri uses the
crate's own interpreter-specific code, including the scalar alternative
to the outlined AVX2 wiring loop. It cannot stand in for the actual
release code or independent review.

```sh
python3 -B "$d/miri_reader.py" "$w/miri-reader" "$inputs/wikidata.bz2"
(
    cd "$w/miri-reader"
    export RUSTFLAGS='-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt,+sse4.2,+pclmulqdq'
    CARGO_TARGET_DIR="$w/miri-native" cargo test --locked --lib -j2 -- miri_reader_reuse
    export CARGO_TARGET_DIR="$w/miri-target"
    cargo +nightly-2026-12-24 miri test --locked --lib -j2 -- miri_reader_reuse
    cargo +nightly-2026-12-24 miri test --locked --lib -j2 -- miri_front_ranks
)
```

[U library check](results/upstream-tests.txt), 337 passed, seven ignored.
With `inputs` containing the pinned scale-16 files and Wikidata, run
the following on the unchanged U build, outside the test-only Miri tree.

```sh
(cd "$w/upstream" && SEQ_VERIFY_DIR="$inputs" taskset -c 0-3 cargo test --lib --locked -j2)
```

[The native smoke check, the reuse test under Miri and both updated
writer tests](results/upstream-miri.txt) passed. The smoke check includes
an assertion on both attempts. The unchanged full library run above does
not include this extra test or assertion. The reuse test exercises one
short block twice. It does not prove all valid and malformed states safe.
