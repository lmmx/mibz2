# Give a thin run its write address at birth

Freeze before data on 49ab56d03bc584233663eae57c5d2811f9652cc7.
Open's first pass and MTF charge two serial per-byte sums for the
same thin intervals. In #3488 the first sum reserves a flat guarded
slice. The second walks each slice's mutable write cursor in the
scatter. Can one sum do both jobs? #3461's maximal events already
avoid capped records. Its split producer lost. Use the maximal
producer and make a single 32-bit event a partial permutation.

A thin event carries (exclusive per-byte thin prefix, width minus
one, byte) as 20+4+8 bits. All actual prefixes are below 900,000.
Use the unoccupied top range to encode whole strips. Retained source
rank advances in event order. Each destination is base plus a known
prefix. Only a marked thick strip shifts a base, by one, once. The
store-only table of last ends can certify epoch cuts without feeding
a subsequent thin address. Preserve the expanded 16-bit ranks and
the SIMD wire. This differs from the stopped run-encoded OutQ32 and
from Zero OutQ. No changes to spelling, evacuation, checksum or
allocator. No work on the active spelling investigations.

## Tests and cost

Compare shipped Slot8, the prior gap event at e9f255e4, the fused
flat reservation in #3488 and the new method. Start with 16 or 24
shuffled pairs after warmup on CPU 2. One build for MTF plus scatter.
Include all guards and capacity work. Check all raw output bytes and
strip counts against shipped for all 233 Open blocks on Wikidata.
Keep costs split by pass. Pursue one alternate producer and one
consumer redesign if the accounting identifies the need. Stop if
there is no credible gain above 3% on the joined stages or no
credible lever remains. Five hours maximum including checks. No
size sweep. Every variant must preserve the usable paths, including
a safe decline to the ordinary decoder before giving up the symbols.

Before claiming a whole gain, compare complete reads, exact outputs
and malformed errors, every-byte consumer, CPU and high water across
fresh processes on the VM. Rust 1.99.1, Linux, four CPU mask 0–3.
Measure Wikidata ×4 borrowed and owned output and contrast against
text and random. Fresh processes in randomized order, one warmup
then 12–24 paired rounds, no exclusions. Use geometric means and
95% pointwise paired log-t intervals. Require a lower elapsed time
beyond noise over the strongest matched control for a claim.
No proof of i9 transfer without separate registration, independent
review and normal admission. Branch-only prototypes, B5 remains.
