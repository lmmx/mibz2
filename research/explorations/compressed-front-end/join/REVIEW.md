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
