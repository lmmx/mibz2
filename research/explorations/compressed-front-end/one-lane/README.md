# One lane in the decoder

The shipped decoder, whose workers read a full block's Huffman symbols by the lean lookup loop (`../lanes`) with the fast tables (`../tables`), and make the rank constructor's queues by the
dense literal front (`../kern`). One block at a time, so **the pool is the shipped one**: which worker plans which block, when, and with which buffers, is not changed. The arm with two blocks in one loop (`../join`) broke the
memory rule and is stopped; this is what is left of the join when nothing serves a second lane any more.

    python3 make.py TO                   writes the source tree
    python3 make.py TO --on b2v9.patch   on another arm's patch;  --marks, --probe, --kernels DIR as ../join/make.py
    python3 make.py --patches            patches/one.patch and patches/digests.json
    python3 asm.py TREE                  the loop is the kernel's own, byte for byte
    python3 tests/faults.py TREE WORK    planted faults: each must fail its test

**Stopped, 27 December.** Valid made files of 11 to 115 kB take up to 16.5% more memory than shipped at one worker (`../prices/O-one-lane-memory.md`), over the frozen 5%; and by the model it saves 583 thousand cycles a full Wikidata block, under the frozen 600.
Nothing was found wrong with what it decodes or with its unsafe code (`results/readers.json`: three readers and one who tried to refute them). What is good in it goes on in another candidate, `../prices/P-fused.md`.

**No price here is a physical result.** Verdicts are by rules frozen before the code: `../prices/J-join.md`, `../prices/J-protocol.md`, `../prices/O-one-lane-memory.md`.

## What a worker does

`Decoder::plan` asks `Decoder::read` for the block's symbols:

| block | read by | front |
|---|---|---|
| full (65,536 bits or more to the next candidate), not all 256 byte values | the lane | the dense front; the shipped records front where that declines |
| tiny, or all 256 byte values (only those have a symbol 256, whose places would want 3.6 MB) | the shipped reader | the shipped fronts |
| one that the lane does not take, whatever the reason | the shipped reader, from the block's first bit: it alone says what is wrong with a block | the shipped fronts |
| anything, on a processor without AVX2, BMI1, BMI2, LZCNT or POPCNT, off x86-64 Linux, under Miri, or without `front-ranks` | the shipped reader | the shipped fronts |

One buffer for symbols serves both readers. In this route the shipped reader makes it as large as the block's own selectors allow and no larger (`ScanScratch::fitted`); the other routes keep theirs. That was to pay for the 122 kB that a worker keeps for the lane and the front, and for its list of runs. It does for what an encoder writes: over 40,000 ordinary files, levels and mixtures at most +3.0%. It does not where a header asks for
18,002 selectors that the block does not use: +16.5% at one worker, more with several, whose peaks also depend on how many are busy at a time.

## What is new and unsafe

`joined/lanes.rs` and `lanes.s` (the loop; five points that its reads and writes rest on), `head.rs` (header, selectors, lengths), `fast.rs`, `quick.rs`, `layout.rs`, `tree.rs` (tables), `dense.rs` (front). The glue (`joined.rs`, `front.rs`, `Decoder::read`) has four calls of these, each with its reason, and no other unsafe code.
