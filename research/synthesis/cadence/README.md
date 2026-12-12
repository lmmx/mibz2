# Placement without a running sum of lengths

12 December 2026. [Question before timing](PLAN.md) · [Schedule](schedule.rs)
· [Material and compiler](ribbon.rs) · [Harness](bench.rs)

**One unconditional fixed-size copy per fixed number of delivered
bytes.** A seam may lie anywhere in its cell. This permits a change
of representation with no length instruction, prefix scan, branch
on word kind or dependent output cursor in the final reader. The
schedule applies to **all phases** of an admissible word. Its supply
can be built from the same checked ordered grammar as the earlier
diagonal edits. The resulting evaluator is much cheaper here than
executing one name per return, still dearer than the inverse-design
cursor. Acquiring its instructions by the first compiler is prohibitive.

## A local algebra of possible lengths

Let the answer have n bytes. A cell is W consecutive byte addresses,
with a possibly partial last cell. Issue one B-byte copy per cell,
B≥W. The starting address in cell j is jW+r for some 0≤r<W.
The order of stores is the cell order. Each store is responsible for
the bytes through the next starting address, exclusively, or the
end of output. It may store arbitrary bytes beyond that. Supply
B-byte read and write guards and keep the output length separately.
Each source is immutable.

A compulsory seam is a place where the reader must start a copy.
A donor is a contiguous source of every byte of a piece between
seams. A piece can start inside a donor. The result below does
not assume one alignment for the different uses of that donor.

**Between imposed seams s<t, the exact condition is**

    t − s ≤ B (floor(t/W) − floor(s/W)).

Necessity counts the available starts. For sufficiency start at s,
write m=floor(t/W), and for each intervening cell j start at

    max(jW, t − (m−j)B).

That point lies in its cell since t<(m+1)W and B≥W. Successive
points are strictly increasing, with jumps at most B as both
arguments of the maximum have this property. The prescribed start
s is at least the same maximum on its cell by hypothesis. This
also proves the bound for its first jump. End at t. For the last
piece, t=n is free of a start. Use m=ceil(t/W). The analogous
condition now always holds, as t≤mW. Each responsibility interval
is a subinterval of its own donor. Overwritten excess never needs
to be correct. No writes wrap across the primary or a block loan.

**A positive length d works at every incoming phase if and only if**

    d ≤ B floor(d/W).

The least possible number of starts occurs at phase zero. Equivalently
d is a sum of integers from W through B. Indeed there must be some k
with kW≤d≤kB, and taking k=floor(d/W) works whenever any k does.
Distribute the surplus d−kW over k integers. These lengths and zero
are closed under addition. A chosen decomposition does not have
to be used as the actual copy lengths. At W=24, B=32 a piece of
length 33 succeeds at s=23 and fails at s=0.

This is a sufficient observation **before deciding where to put
a word or which concatenation will precede it**. The action upon
placement consists of a constant donor translation plus a head
and short tail correction. In an internal cell j the displacement
is max(0, t mod W − (m−j)(B−W)). For B≥2W every internal
displacement is zero. Only actual seam cells need a correction.

[Direct reachability checker](proof.rs) and [result](proof.txt).
527,820 cases including B=W. Independently enumerate reachable
starts from the preceding cell. Check existence with both endpoints,
with a free right end and with every initial residue. Compare the
all-residue predicate against addition of the generators. Also
check minimal padding and enumerate the emitted starts. In the
first real integration I gave the *last* donor a compulsory end
when no residual followed it, losing the final partial cell. The
corrected compiler makes its terminal free. Test the integrated
plan as well as the lemma.

## Acquiring this form from an actual grammar

If B>W, all lengths from H onwards are admissible for

    H = W max(1, ceil((W−1)/(B−W))).

For k≥H/W even the largest residual W−1 fits in k(B−W). Reserve
any word of length ≥H+W−1 as a donor. At each encounter the gap
of shorter words preceding it has length g. Keep those short
spellings in order in the same bank. If g is inadmissible extend
it with the first W−(g mod W) bytes of the new donor. This reaches
the next multiple of W, the least adequate extension, because
floor(g/W) stays constant until that multiple. The rest of the
donor still has length at least H. Use its original spelling at
the new offset. Empty gaps and empty words are legal. This works
with every ordered sequence from the same set of donors. The
actual letter offsets are compiled after obtaining order.

[Source of the two grammars](supply.rs) and [ordered IDs](capture.rs).
Use the archived, queued, width-16 Open construction. Take one
actual order snapshot, run the [seam search](../diagonal/SEAMS.md)
and take a second snapshot with final payloads. The edited words,
including any empty words, are the only input to the new compiler.
No output fixture, output address list, dense Ψ or ready-made bank is
its operand. Verify the original and resulting laps independently
and every timed form against libbzip2 before measuring. Real
recognition and substitution are in the **supply**, outside timed
evaluation. Calculating those edits from the ordered lap would hide
their actual acquisition question.

The bank starts with all eligible code words even before opening
the ordered list, then contains the gaps and prefixes just
described. Each instruction is one u32 with a six-bit displacement
and a source address in its high part. A comparison arm has the
identical bank and tiling as (16,32) but emits 32 bytes per
variable-length instruction, using the low field to advance its
cursor by 1–32 bytes. It pays no attention to cell alignments.

[Compiler ledger](cells.csv). The following are counts on the
233 large blocks, one copy. Pool includes guards. Material includes
the copied prefixes. Source capacity and instructions are charged
separately.

| W,B | Minimum donor | Donor bytes | Donor uses | Prefix bytes | Pool bytes | Commands | Nonzero displacements |
|---|---:|---:|---:|---:|---:|---:|---:|
| Variable | 31 | 8,008,519 | 1,290,338 | 2,946,762 | 59,036,888 | 7,676,480 | n/a |
| 16,32 | 31 | 8,008,519 | 1,290,338 | 2,946,762 | 59,036,888 | 13,105,799 | 2,124,879 |
| 24,32 | 95 | 6,472,324 | 491,409 | 1,644,027 | 98,945,261 | 8,737,226 | 1,592,996 |
| 24,48 | 47 | 7,610,090 | 969,036 | 4,113,908 | 71,874,875 | 8,737,226 | 1,624,876 |
| 32,64 | 63 | 7,148,303 | 674,582 | 3,326,594 | 87,113,447 | 6,552,936 | 1,164,550 |

## Matched local floor

[Run](measured.csv) · [Source and acquisition costs](run.log)
· [Summary](score.txt) · [Ordered handoff](loan.rs).
Four separately allocated copies. No lookup in another block.
One validation round and eleven shuffled timed rounds, compiled
for Skylake on this Xeon VM. Two output loans per active worker,
one in the serial case. Group consecutive blocks until at least
450,000 encoded bytes or end, giving 933 batches. Reuse buffers
across rounds. Include thread creation, handoff, ordering, CRC on
actual delivered bytes, combined CRCs and a full wrapping u64 fold
with tail bytes added individually, checked in every round. The
validation checks all 1,724 boundaries and every byte on all arms.
The direct source arm copies its payload before any checks.

Codes and edits read the corresponding ordered u16 IDs. Codes pays
ordinary RLE1, in-place at the start of a loan, appended otherwise.
Edits pays spelling and the ordinary CRC on the final substitutions.
Cursor uses the [other researcher's D source and implementation](https://github.com/lmmx/mibz2/tree/12d5507aaeedc349670b2d10fdbaa901b0cfa8a0/research/inverse-floor)
unchanged for tape type 2 and actual count expansion at supplied
stops. This arm uses its own h=8, minimum-8 island supply from a
dense lap, at every block. The other representation arms use a
direct source on 198 tiny blocks totalling 8,892 bytes per copy.
None times the scanner, MTF, original induction, acquiring order,
building the bank, producing the instructions, finding the counts
or preparing the comparison data. This is a matched local test,
distinct from the production oracles on the i9.

| Arm | x4 logical supply MB | Serial ms | Three workers ms | Serial / codes | Three / codes | Three / cursor |
|---|---:|---:|---:|---:|---:|---:|
| Codes | 269.85 | 378.29 | 169.38 | 1 | 1 | 2.134 |
| Edits | 276.70 | 321.11 | 184.24 | .848 | .897 | 1.979 |
| Cursor | 301.17 | 122.81 | 85.48 | .321 | .469 | 1 |
| Variable | 359.01 | 148.22 | 87.56 | .392 | .498 | 1.087 |
| 16,32 | 445.88 | 152.15 | 103.63 | .398 | .554 | 1.219 |
| 24,32 | 535.61 | 142.99 | 92.96 | .379 | .556 | 1.129 |
| 24,48 | 427.33 | 158.11 | 98.15 | .415 | .546 | 1.148 |
| 32,64 | 453.34 | 154.14 | 98.01 | .405 | .535 | 1.133 |
| Final bytes | 838.80 | 163.87 | 114.88 | .428 | .602 | 1.345 |

Logical payload above excludes 248,256 bytes of headers per arm.
Ratios are medians of paired times, not ratios of the median ms.
This is particularly visible in Edits at three workers. The
fixed cells clear the local screen against the original codes,
lose against the cursor and do not show a consistent advantage
over the same-bank variable program. For (24,32) the serial
ratio to variable is 0.965. The three-worker one is 1.020.
The supplied cursor is still the best control here.

More seriously the compiler from edited IDs alone costs 211–242 ms
**per single copy** in the untimed serial setup observation.
The two grammar snapshots including MTF and both tours together
took another 365 ms on that setup. The cursor arm's independent
dense construction, tape and classification cost 10.71 seconds.
Do not add these numbers to a wall median or extrapolate to
the workstation. Reject the explicit compiler. Keep the algebra
that computes the effects of any allowed word independently of
the surrounding partition. Once the positions are fixed, a final
cell can be expressed from two adjacent moves. This also suggests
a representation for simultaneous validation.

## Replay

In this directory, w an absolute scratch path, data from the
[fixture recovery](../diagonal/replay.sh), rustc 1.99.1 with
Skylake instructions available. Executing bench writes cells.csv
in the current directory. The accessor is compiled only in the
scratch archive.

~~~sh
bash build.sh "$w" | diff proof.txt -
"$w/bench" "$data/wiki.bz2" "$data/gold" 4 11 > measured.csv 2> run.log
python3 score.py measured.csv
~~~
