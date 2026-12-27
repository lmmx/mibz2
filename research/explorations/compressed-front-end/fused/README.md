# One lane whose lookups share a loop with its own front

The shipped decoder, whose workers read a full block's Huffman symbols by a lean lookup loop and make the rank constructor's queues **in the same loop**, one batch of 2,048 symbols behind the lookups. One block at a time, so which worker plans which block, and when, is as shipped.
And a worker's memory is arranged so that no input should make it larger than the shipped one's by more than a few kB. The fifth candidate of this campaign; four are stopped (`../CONTINUATION.md`).

    python3 make.py TO                   writes the source tree; --on b2v9.patch: on another arm's patch; --alone: the same with the front after the lane
    python3 make.py --patches            patches/fused.patch and patches/digests.json (the tree's digest names the candidate)
    bash take.sh TREE                    the sources back from a tree that was worked on
    python3 tests/faults.py TREE WORK    planted faults: each must fail a test
    tests/guard.rs                       a program with every buffer between closed pages
    bash memory/build.sh WORK NAME=TREE  peaks and split: allocated bytes at the peak, and of the attempt alone

**Status: frozen for its independent review, which has not ended. No price here is a physical result.** Verdicts are by rules frozen before the code: `../prices/P-fused.md`; what was built otherwise than planned, how memory is measured, and what it makes together with b2v9 and LB64: `../prices/Q-fused-build.md`.

## What a worker does

`Decoder::plan` asks `Decoder::read` for the block's symbols:

| block | read by | front |
|---|---|---|
| full (65,536 bits or more to the next candidate), not all 256 byte values, and by its header one that the front will be asked for | the lane | the dense front, **beside the lookups** |
| the same, but the queues' buffer has to grow (each worker's first) | the lane | the dense front, after it |
| full, and the front declines it | the lane | the shipped records front |
| tiny | the reader whose tables the worker has | the shipped fronts |
| all 256 byte values (only those have a symbol 256, whose places would want 3.6 MB) | the shipped reader | the shipped fronts |
| one that the lane refuses | nobody: the attempt is over, and the decoder behind the pool, which is not changed, reads the file from its first bit. **Bytes and errors do not rest on what the lane refuses** | |
| anything, on a processor without AVX2, BMI1, BMI2, LZCNT or POPCNT, off x86-64 Linux, under Miri, or without `front-ranks` | the shipped reader | the shipped fronts |

A front begun beside the lane that turns out not to be wanted (too many literals or rows, a run too long, no chunk left) is dropped, and the symbols go the way they go today: 1 of Wikidata's 233 full blocks.

## Memory

One reader's tables at a time (`Decoder::{joined, scan}`). The list of a block's selector runs lies at the end of the symbols' own buffer, where the lane reads a run before it writes over it (`head::room`). The buffer grows only when the whole header has been read and is sound, and to no more than the bits behind it, or the level's rows, can fill.

## What is new and unsafe

`joined/fused.s` (the shared loop) and `fused.rs` (its Rust half, with the points it rests on), `lanes.s` and `lanes.rs` (the lookup loop alone), `head.rs` (header, selectors, lengths, the list), `fast.rs`, `quick.rs`, `layout.rs`, `tree.rs` (tables), `dense.rs` (the front, and `far`, which the loop calls). The glue (`joined.rs`, `front.rs`, `Decoder::read`) calls these, each call with its reason.
`joined/closed.rs` and `joined/tests.rs`, `joined/made.rs` and `pool_tests.rs` are tests; the first gives the crate's test program an allocator of its own.
