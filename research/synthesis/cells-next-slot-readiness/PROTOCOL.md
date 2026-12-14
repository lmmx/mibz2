# Next-slot readiness in the original Cells kernel

Frozen before collection, 9 December 2026. Claim:
`grothendieckian-synthesis--cells-next-slot-readiness`.

Question: in an unequal Cells step, can the next letter's 24-byte slot be
read before this step constructs its word and writes its two destination slots?
The operation to overlap is the four-field next-letter read. No operation is
removed: an implementation would move that read earlier and add alias checks,
temporary state and a guarded fallback. This study certifies independence; it
does not implement a faster kernel or measure time.

The reference is `examples/rauzy.rs`, SHA-256
`eff14da07eef398780c7d95fe1b0cb0612715b0136b77dc98c8ed3f12fdf8545`.
Compile it unchanged except include-compatible doc comments. A second copy
adds only safe observation calls around the original unchanged memory operations.
At an unequal step let s be nb if ra > rb, otherwise na. The writes touch
slots ts, bs and fresh (fb or ft). A sufficient certificate is
`s != ts && s != bs && s != fresh`. Slots are disjoint 24-byte records; arena
and rule writes occupy separate regions. Copy s's complete 24 bytes before the
word construction and compare with its bytes immediately before the original
next-letter read. Count certified, aliasing and changed records separately.

Exactness: reference output, observed output and independent Plain walk must be
byte-for-byte identical; reference and observed induction return tuples and
step counts must match. Every certified record must be unchanged. One changed
aliasing record disproves unconditional read hoisting. Invalid compressed-input
behaviour is unchanged because no parser/production code is edited; this is
only a valid-column primitive and makes no new malformed-input qualification.

Finite budget: one census, exhaustive binary columns through length 9 and
ternary through 6, every primary; deterministic constant, periodic, run-heavy
and seeded arbitrary columns through 8192; and every block of the checked-in
text/runs/pattern/random/records guard files. No Wikidata is currently available.
At most one repair of instrumentation/checker mistakes, recorded append-only;
no timing repeats, physical queue entry, or target performance verdict. Preserve
source/input hashes, exact commands, counters and the first changed witness.

Decision: a certificate failure or any output discrepancy is INVALID. Otherwise
report the exact certified fraction and whether unconditional hoisting has a
counterexample. A nonzero certified population supplies legal overlap, not
hardware overlap, a speedup or an admission criterion. If every unequal step
is certified, the sufficient guard may be removable only with a separate proof.
If aliases exist, their unchanged contents alone do not justify skipping guards.

Prior receipts read: #2927 at `0ca2ebf958c25d2d22cdefc32ad289240b5e8157`
is an exact labelled g2 reference whose sequential eight-slot scheduler is
slower; occupancy is not overlap. The readiness candidate at `9eb2b551ef`
removes duplicate event evaluation/notifications but has frozen verdict
UNRESOLVED_SHARED_VM_STABILITY. Neither addresses this next-slot dependency
inside the original Cells step. #2910's unchanged physical counter recipe
remains queued at `f2c246363c7ee15721312fba2dd6f6b1df73642a`, without a returned
Cells receipt at `0b382e9d7327336ba643f6f644c8863c12f135ef`. Do not duplicate it.
T91/birth interning, duplicate joins, selective word materialisation, endpoint
bootstrap, scheduler sweeps and waiter storage are outside this investigation.
