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
   ten workers, against stock? (Corrected 27 December: this said that the stop rule of 5% is for the corpora. `prices/J-protocol.md` says "on any input", and that is what counts.)
4. **A pair whose first block fails.** `plan` returns `None`, the pool is cancelled, the second block's symbols are dropped. Is every buffer, count and waiting worker right after it, and at a panic between `rooms.pop()` and `rooms.push()`?
5. **The counterexamples.** `join/tests/made_files.py` on the final builds, J, J1, JB and JL. (An earlier script, `whole.py`, gave every file a wrong checksum and proved nothing; it is gone.)
6. **The refill bound** is met only where a 17-bit code ends a run. Does the join's own test reach that place? (`counterexamples/`: `tight`.)

## Decided before the repair (27 December, after three of four parts had reported)

For whoever repairs. What the checks found stands in their own reports; this says what is wanted of it.

1. **Claims.** A claim ends at the first block that is neither *full* nor *small* (as `Claims` uses the words), so that a pair passes over nothing but the tiny blocks the window does not count, and not over many of those: at most four blocks a claim. As built, one worker
   can claim up to a whole window of large blocks (all 256 byte values, or tiny ones with many rows) and plan them alone, for as much as 2.8 times the shipped time in a model of the order. Tests: such blocks between two full ones, in `claim.rs` and in a whole file; the third kind of block in `tests/order.py`.
2. **Memory.** The frozen rule reads "stop and report if J's peak is above S's by more than 5% on **any** input". It has fired: +47% on a file made for it, +5 to +10% on base64 text, +9 to +14% on random bytes without one value. The rule is not moved.
   - The made file: tiny blocks go uncounted by the window only while the bytes of planned ones that wait stay under a bound; past it they count like everything else. Choose the bound so that Wikidata and h06 never meet it, and show that.
   - Ordinary text: find what the bytes are (two symbol buffers a worker, the shipped one beside them, what each reserves against what it uses, more finished blocks waiting) and take off what costs nothing. Nothing that costs more than 5 k a block.
   - Then measure again on those three files, on text and on the corpora, at 1, 4 and 10 workers, seven runs, medians and ranges, and write what the rule says of the result, whatever it is. J1 beside J.
3. **The made files.** Forms of `deepest` and `tight-*` with 255 byte values, so that a lane reads them; blocks about 65,536 rows that the dense front takes; the census printed with the result; only lines that went the direct way counted as evidence.
4. **The README** says "at most 0.5%" of files made to get the most out of the window. That is wrong and goes.
5. Not part of the repair: planning a pair's blocks apart (`prices/A-apart.md`), b2v9, LB64, text and binaries.
6. **Rust 1.80, the oldest compiler (found after the four reports, and already changed in the sources).** The frozen trees do not build on it and shipped does: 16 times "register class `ymm_reg` requires the `avx` target feature", all in `dense.rs`. There `avx2` does not bring `avx` with it for the operands of assembly.
   The feature lists in `kern/src/dense.rs`, `lanes/src/{head,tree}.rs` and `tables/src/fast.rs` now say `avx,avx2`. The machine code of the whole library is the same with and without it on 1.99 (235,433 lines of disassembly, one unit, no link-time optimisation). **So trees made from the sources differ from the frozen ones by this word: that is meant.**
   Wanted of the repair: build the repaired trees on 1.80 in dev and release, the names' cure (`sym`) with them. `/home/user/mibz2/target/rust180/run.sh TREE build --lib` does it, with a toolchain and a cargo home of its own; the default rustup stays untouched. `cargo test` does not run on 1.80, shipped or not: a development dependency wants a newer edition.
