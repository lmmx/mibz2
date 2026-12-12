# The final value of a cell also advances the checksum

12 December. [Prior question](PLAN.md) · [Code](cells.rs) · [Checks](checks.txt)
· [Supplied trial](score.txt) · [Preparation](run.log)

The [cadence](../cadence/README.md) argument turns spelling into
one unconditional copy per W delivered bytes. It pays for that with
overwrites. Here the *final* value at each position is local even
when stores overlap arbitrarily far beyond the next starting point.
This changes what the evaluator can do while producing the answer.

## Two observations suffice

For a copy starting at jW+r_j with contiguous source p_j, bias
the source address to a_j = p_j + W − r_j. Prefix the whole bank
with W guard bytes. Assume one start in each cell and r_0 = 0.
The induction invariant just before issuing j is that everything
strictly before jW+r_j is final, with any previous excess available
for overwrite. In cell j the last writer of a byte at offset t
is exactly j−1 if t<r_j and j otherwise. These bytes are respectively
at a_{j−1}+W+t and a_j+t in the guarded bank. So a blend with a
prefix mask suffices. At j=0 the mask is empty. A suffix guard
must allow the speculative full reads. Only n bytes survive the tail.

No dependency on a previous *answer*, no run length or successor
lookup. These cell values can be computed in any order. The final
write of a cell is disjoint from every other final write. In this
trial W=32, B=64. 'pair' stores the bias and mask index together
in 32 bits. The compiler needs the cadence supply. It takes another
9.71 ms per copy here to convert it.

## One address at two scales

As a separate compromise, materialize the cells that are hard to
spell, continuing to share donors consulted at many phases. A
16-bit code a is a byte offset below K, and a cell index above or
at K. The physical source is

    32a − 31 min(a,K).

Reserve ceil(n/32) codes for private cells and use the remainder
to buy a prefix of K shared bytes. For a word of length d≥32 used f
times, a uniform random incoming phase predicts f(d−31) bytes of
whole-cell hits by counting the possible internal starts. Buy the
words with this estimate greater than d, ordered by the estimated
ratio to d (rounded down in units of 1/1024), skipping ones that do
not fit. This choice only needs the unordered frequency tally. Pack
residual bytes in the private tail in occurrence order. Its phase is
the global phase since every omitted hit has length 32. Thus no
lookahead and no separate scan for cell offsets. The compiler
nevertheless traverses every ordered word and emits every code.

Across the 233 large blocks per copy, 5,575,188 shared bytes yield
3,738,647 hits in 6,552,936 cells. The remaining 2,814,289 cells use
90,057,248 bytes including padding. Total bank 95,632,436 bytes,
plus the codes. This already costs 316.68 ms to build *after*
acquiring the edited ordered words on this VM. A faster evaluator
with this supply alone cannot repay this.

## Fused reduction

Advance four 128-bit lanes in parallel using the two 32-byte values
already in hand for every 64 delivered bytes. Reverse byte order
within each lane for the MSB-first polynomial. XOR the initial all
ones into the leading 32 bits of the first lane. For the next group
each lane advances by 512 powers of x modulo 0x104c11db7. Multiply
its low and high halves without carries by the reduced powers
512 and 576, then XOR with the next value. Keeping unreduced 128-bit
representatives is sound because every subsequent operation preserves
congruence. Reduce the four residues in order as one 64-byte group
from zero using the existing CRC routine. Finish any short suffix
from output and complement once. Below 64 bytes start the usual way.
The ordered stream check and the consumer's u64 sum still run.

## Same supplied-input test, including delivery

As in [cadence](../cadence/README.md), on the shared Xeon VM,
rustc 1.99.1 with Skylake code, four independent copies, shuffled
orders, eleven post-check rounds. The comparison D cursor is the
inverse-design research control. Every arm is supplied its own data.
198 tiny residual blocks per copy have 8,892 direct bytes for the
new forms. The driver includes resizing, loans, ordered drain, block
and stream CRCs, and the final consumer. It validates exact bytes
and boundaries too. See [raw rounds](measured.csv). Wall medians
in ms and medians of paired ratios are distinct statistics.

| Supply | Serial | 3 workers | / cursor serial | / cursor 3 |
|---|---:|---:|---:|---:|
| Ordered codes | 397.336 | 215.166 | 3.035 | 2.386 |
| After edits | 337.859 | 189.581 | 2.515 | 1.977 |
| Cursor | 134.264 | 89.071 | 1 | 1 |
| Overstores | 159.213 | 100.714 | 1.190 | 1.151 |
| Adjacent | 163.065 | 100.826 | 1.186 | 1.123 |
| Adjacent fused | 130.937 | 88.502 | .989 | 1.001 |
| Two scales | 150.006 | 94.418 | 1.147 | 1.060 |
| Two scales fused | 118.008 | 86.035 | .882 | .961 |

The fused two-scale form won 10/11 and 8/11 respectively against
D and took .789 and .896 of the separate CRC version. It passed
the .90 criterion only in serial. No full decoder or target-machine
timing follows from this. The x4 supplied payload is 435 MB versus
301 MB for D. The simple compiler's private tail alone represents
43% of the output. The question is now how little material and
order information can imply valid starts at all alignments.

## Reproduction

With the [same prerequisites](../cadence/README.md), cargo registry
access for safe_arch 1.2.0 (archive hash checked by the script), and
two fresh absolute scratch directory names, run from here

    bash build.sh "$v" "$c" > checks.txt
    "$v/bench" /tmp/pin/wiki.bz2 /tmp/pin/gold 4 11 > measured.csv 2> run.log
    python3 score.py measured.csv > score.txt

The build reuses the cadence scratch if already present. It runs
13,012 checks including 5,000 generated grammars with bytewise CRC
comparison. No library or Cargo manifest changes.
