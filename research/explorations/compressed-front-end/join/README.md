# The joined front end in the decoder

`make.py` writes a complete decoder source tree with the lean Huffman lanes (`../lanes`), their fast tables (`../tables`) and the
dense literal front (`../kern`) in `placed::contiguous`, the route of the public `decode_parallel`. The base is commit 29ce1ebc829a,
the same as in the constructor comparison (b2v9, LB64). How the result is judged was frozen before the code: `../prices/J-join.md`
and `../prices/J-protocol.md`. **Nothing here was timed, and no price here is a physical result.**

    python3 make.py                      arm J, two lanes          target/cfe-join/src-j
    python3 make.py TO --lanes 1         arm J1, one lane, no pairs
    python3 make.py TO --on b2v9.patch   J on top of another arm's patch
    python3 make.py TO --marks           with the stage marks of ../shipped and examples/joined.rs, for ../sim
    python3 make.py TO --probe           checks every block's front against the shipped one (needs --cfg join_census)
    python3 make.py TO --kernels DIR     with the kernels of another directory, to try a change to them
    python3 make.py --stock TO [--marks] the base alone
    python3 make.py --patches            patches/{j,j1}.patch and patches/digests.json

The kernels are read from their own directories when `make.py` runs, so a repair made there arrives by running it again. It stops
if any place that it edits is not found. `patches/digests.json` has the SHA-256 of each source tree (as `identity` in the constructor
comparison's `i9/arms.py` computes it), of each kernel file and of each file here. The two changes in `../pending` were tried by `--kernels`: the
tree compiles with them. **Only their part under `kern/`, `lanes/` and `tables/` is still to be applied**; the part of
`integrated.patch` under `join/` is in these files already.

`make.py` changes two things in its copy of `dense.rs` unless the kernel has them:

- `strips` takes one register less. Without that the crate does not compile in Cargo's `dev` profile or with frame pointers kept.
- `declined` asks a cheap question before it counts long runs. The count runs for the first block of every worker, where the queues' buffer is
  made, and took 3,000 k model cycles on blocks with 65,536 run symbols or more: 9 of the first 20 full blocks of h06, none of
  Wikidata's first 20.

## What a worker does

A candidate block is *full* if the next candidate, or the end of the input, is 65,536 bits or more away, and it does not have all
256 byte values. A worker claims the next candidate. If that is full, it goes on to the next full one, with the tiny blocks between
them, as one range `first..=last` of the pool's queue (`src/claim.rs`), but only

- while more than one pair a worker is left (one worker always pairs), and
- while the second block is inside the window, 4 blocks a worker from the first unfinished one.

It reads the Huffman symbols of both full blocks in one loop. Then it plans the claimed blocks in order: the first block's
front and constructor, any tiny blocks, the last one's. It publishes each as soon as it is planned.

**Nobody waits for a waiting worker.** A worker asks the pool for work only when everything it claimed is published, also while
some block has no room in the output (`need`). So each candidate before `next` is planned or in the hands of a running worker, the
first in the queue always gets there, and an epoch that did not fail ends without a gap. A claim is given up early only once the
attempt has failed. The order of publication does not matter: plans and buffers lie at their block's index, and only the first
unfinished block is given its place in the output. A panic, or a block that cannot be planned, cancels the pool as before.

**The window.** Where a writer flushes, a tiny block follows most full ones. 40 candidates are then 20 full blocks, one pair a
worker, and in a simulation of the pool's order (`tests/order.py`) workers waited where they do not today. So a tiny block right
behind a full one does not count for the window. Its buffers are kept apart from the full blocks', or they would all grow to
a full block's size. Every other tiny block counts as before, because few bits can hold many bytes. With a file made to get the most out
of this (full blocks alternating with blocks of 19,000 or 63,000 bits that hold 890,000 bytes) the peak was at most 3.3% above stock.

**Tiny blocks go by one lane** if the file has a full block at all. That is somewhat dearer than the shipped reader. Adding tiny block
74 between Wikidata's blocks 73 and 75 costs 7.5 k model cycles before the constructor in the joined tree and 4.9 k in the base, of which Huffman 5.6 k and
-1.6 k: these are differences of whole runs, so they are good to a few thousand cycles only. It is done for memory: the shipped reader
reserves 900,100 bytes for symbols, and a worker that never asks it does not need them. With it in use the peak on Wikidata at ten
workers was 4.0% above stock in one run and 5.7% in another, and the protocol stops at 5%. Their front stays the shipped one.

**Blocks with all 256 byte values** go the shipped way from the start. Only they have a symbol 256, and for its places a lane would
reserve 3.6 MB. In executables that is most blocks (34 of 39 in `cargo`, 148 of 170 in `rustc`), which therefore gain nothing.

## Every way back to the shipped code

| what | then |
|---|---|
| no AVX2, BMI1, BMI2, LZCNT or POPCNT; kernels without AVX2; not x86-64 Linux; Miri; feature `front-ranks` off | no lanes, every claim is one block, and the window counts as shipped |
| all 256 byte values, or no full block in the file | shipped reader and front |
| header that the lanes' reader does not take, a code that does not exist, more symbols than the selectors cover, an end past the input | shipped reader from the block's first bit, which decides what is wrong; the other block keeps its symbols |
| block not admitted by header and tables, or declined by the dense front | the records front, as when the shipped rank front declines |
| fewer than 65,536 rows, or declined by the constructor | the records front, as shipped |
| a block that cannot be planned | the attempt fails; the public call decodes the shipped way and reports its error |

## What the constructor reads

Queues, strips, rows, thin and thick tables, heads, links, cuts, mark and counts are in the shipped structures (`Ranks`,
`PrefixQueues` and the scratch buffer) and in the shipped format: chunks of 1,008 ranks at a stride of 1,024, a cut at every 65,536
retained rows. `--probe` compares all of it for every block. One thing differs: the dense front gives every byte of the alphabet a chunk at
once and leaves chunk 0 unused, so chunk numbers differ and somewhat more chunks are used. The constructor's tape begins after them
and is a little shorter. The queues and strips are swapped, not copied. Links, one or two cuts of 1 KB and three tables of 1 KB are copied, 4 to 7
KB a block; that is inside the front's price below and was not priced apart.

@@RESULTS@@
