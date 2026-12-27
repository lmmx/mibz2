# Questions for whoever checks the join (from a first reading of its glue; nothing here is a finding)

Read: `claim.rs`, `joined.rs`, `front.rs`, `quick.rs`, `lanes.rs` and the change to `placed/contiguous.rs`, as `make.py` wrote them on 26 December, 21:42 UTC.
Seen and thought right: a worker publishes all it claimed before it asks for more, also when a block waits for room, so an epoch leaves no hole before `next`; a block that a lane does not take goes to the shipped reader from its first bit;
the second block's failure cannot reach the first's symbols.

1. **Memory.** Each symbol buffer is reserved at 32,767 x 50 bytes (1.6 MB), two a worker, where the shipped reader reserves less; a block whose alphabet has symbol 256 reserves another 6.5 MB for its places. Resident or only reserved?
   Against the 5% rule, on `records`, `random` and `cargo` too, and at 10 workers.
2. **Names in the assembly.** The global names carry the crate's version. What if one program links two builds of the same version (other features, or a static and a shared copy)? Under link-time optimisation, and with several codegen units?
3. **Too many symbols.** Where is a block with more symbols than its level allows refused, and with the shipped error and at the shipped point? The lanes themselves stop only at the end mark's run.
4. **Order of errors.** Two damaged blocks in one pair, or damage in the second only: the public call falls back and reads the file again. Is there an input for which the attempt now succeeds and did not before, or the other way round?
5. **What waits.** The first block of a pair is published one Huffman stage later than today, and the second one constructor later. With a small window (few workers) or a slow first block, can the head of the queue starve the finishers? Count it on ten
   workers' order of work, not only on one.

## From the outside audits, and from a reading of the driver on 26 December (22:30's sources)

Put these to the finished join; none of them is settled by the outside proofs, which are about models of an earlier kernel.

1. **Ways round admission.** `Front::front` is the one caller of `Dense::attempt` and asks `runs::ranks::admits` first; `plan` calls it only for a block that a lane read. Is that still so, tests and census included?
2. **Does it build everywhere it says?** `cargo build` in the `dev` profile and `-C force-frame-pointers=yes` in release (`strips` in `dense.rs` wanted 15 registers, mended 27 December: is it?).
3. **Tiny blocks that the window does not count.** A block under 65,536 bits behind a full one is free. Such a block can still hold 900,000 bytes before the last run stage. What does a file made of a full block and such a one, over and over, do to peak memory at
   ten workers, against stock? The stop rule (5%) is for the corpora; this is for whoever sends files on purpose.
4. **A pair whose first block fails.** `plan` returns `None`, the pool is cancelled, the second block's symbols are dropped. Is every buffer, count and waiting worker right after it, and at a panic between `rooms.pop()` and `rooms.push()`?
5. **The counterexamples.** `join/tests/made_files.py` on the final builds, J, J1, JB and JL. (An earlier script, `whole.py`, gave every file a wrong checksum and proved nothing; it is gone.)
6. **The refill bound** is met only where a 17-bit code ends a run. Does the join's own test reach that place? (`counterexamples/`: `tight`.)
