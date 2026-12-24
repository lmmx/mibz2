# Sized tape in safe Rust: frozen comparison

Written before any timing of the blocks named below; they have been used only to capture inputs and check outputs.
A VM screen of research code. Passing it would justify writing a registration for a production candidate; it is not one,
and it is not an acceptance result.

**Why.** `blood-induction` observed `rust-owned-sized` at 0.970 of the shipped kernel on 89 held-out blocks. That was
not a registered comparison, both its arena (2^16 nodes, 1 MiB) and its tape (2^19 + 32 bytes) were given to it free, and
the same machine code relinked into this harness reads 0.991 on the same blocks.

**Inputs.** The whole blocks of the first 8 MiB of chunks c02 (89 captured) and c05 (84) of the 20261214 Wikidata dump.

**Builds.** The default build, and one with every branch target on a 32-byte boundary
(`-C llvm-args=-align-all-nofallthru-blocks=5`). A verdict needs both builds and both inputs.

**A. The kernel alone** (`time`, 41 rounds): constructor plus elimination, buffers free. `lead-2^16-2^19` / shipped.

**B. In the decoder** (`insitu`, 25 rounds at 1 thread and 41 at 4): the time from before the tape is made to after the
elimination, summed over blocks and threads. It includes allocating and first touching any memory of the arm's own, once
a worker, and redoing a block whose words do not fit.

| arm | arena | tape |
|---|---|---|
| budget | 2^14 nodes in `edges`, ids masked | 2^18 + 32 bytes of the output's tail |
| own-tape | the same | 2^19 + 32 bytes, allocated |
| own-arena | 2^16 nodes, allocated | 2^18 + 32 bytes of the output's tail |
| own-tape-arena | 2^16 nodes, allocated | 2^19 + 32 bytes, allocated |

**Rule**, on the median and quartiles over rounds of the ratio paired by round: *faster* at 0.98 or less with the upper
quartile below 1; *slower* at 1.02 or more with the lower quartile above 1; otherwise *level*. An arm **advances** only
if its stage is *faster* in all eight cells of B and its whole-decode wall is not *slower* in any. One attempt.

**Predictions.** A: level (0.98 to 1.01). B: budget 1.02 to 1.05; own-tape 1.02 to 1.05; own-arena and own-tape-arena
1.00 to 1.03. No arm advances. The stage is 12% of a one-thread decode, so 3% of it is 0.4% of a decode: the wall
column can only show harm.
