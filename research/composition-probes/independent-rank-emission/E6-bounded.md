# E6 • freeze finite storage before modelling it

Snapshot 233+136 blocks in safe code outside the unchanged stock kernel.
Replay with fully materialized widths instead of the two cached tails.
Compare the actual tape byte for byte, mass, step count, top links, every
live width, bottom coordinate and word, and the entire decoded output.
The first capture script required file-wide uniqueness of a marker used
in three routines. Scoped it to the intended function before any run.
The initial h06 reference was mistyped as 1,084,007. Use A1's actual
1,773,737 minus 679,730 empty cases. No snapshot or threshold changed.

[Unconstrained score](evidence/E6-score.txt) passes the initial gate.
Hot 64.86%, cold 97.24%, 19.52 MB logical, 93.16 MB modelled on
wiki. Free slack nets 14.16 CPU ms ×4 at 25 GB/s, 4.23 at 75 GB/s.
The former buys only 1.12–1.42 ms even if the model holds.

Test the stated slab next. Allocate once from the current block limit,
monotonically, 256 bytes of literals, min 32 B, round total including
the four-byte escape prefix to the next power of two, centre with
leftover odd byte on right. Reuse the longer fitting dying operand,
ties left. Copy only the other operand. Exact slices, no masked writes
to a live neighbour. Keep unique ownership by counting aliases even
when a handle was forwarded for free. Verify each resulting word.
A failed allocation cancels all savings for its block, preserving the
original release route as hypothetical fallback. Charge no work for
the failed attempt, no space or timing for instrumentation.
As a separate upper bound run the same layout with unlimited perfect
recycling of dead space, i.e. ignore the limit, same centring and slab
boundaries. This is a calculation on sizes, no unbounded decoder.
Expect 0.40–0.75 of the unconstrained estimate. The 13.2 CPU ms ×4
and 50% cold conditions stand for **bounded** storage. Keep the
h06 positive-net condition. A perfect-recycling miss rules out a
free-list fix to this design. Slower word appends due to exact-length
writes or richer metadata can only make this price less attractive.
