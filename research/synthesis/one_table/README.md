# Use a waiting operand as the final instruction

[Plan](PLAN.md) · [Table](table.hpp) · [One assignment per position](local.hpp) · [Background](../valleys/README.md)

**The strongest contraction loses. Its simpler restriction survives a first test through placement of the ordered identifiers.** The [paid experiment](../arming/PLAN.md) follows the latter. All measurements on this page start from supplied geometry, alphabet and mark.

## The meaning of a live cell

In T coordinates the backward transition at chronological event s is t→u where t=B⁻¹(s), u=N(s), with word W(t). Each slot appears once on each side. We can tell if the left operand t has already appeared on the right. Its ordinal is less than the present cursor for its letter. Within a band t advances by one at every new s and that cursor by at most one, so only a prefix of that interval can test true. Process an already guaranteed prefix as a unit then update the bound until it stops growing or the interval is done. This identifies *all* earlier incoming operands with no query about the later endpoints.

E[i] starts as (i, empty). Its name means **where to go** when the record is a descending suffix, and **where this started** when it is an ascending prefix. Use one flag to identify a ready suffix.

* No earlier incoming. The left t will be needed in the future. Put W(t) before E[u] in E[t] as a suffix. Preserve its destination. If u is still pristine, that gives destination u exactly. The right u is left untouched. In particular a minimum creates no separate outgoing message.
* Earlier incoming. Read a prefix q with origin j at t. An empty prefix has j=t. If the right u is untouched, store q W(t) there with origin j. Otherwise E[u] is a waiting suffix r with destination h. Store q W(t) r at j pointing to h. The record now describes a whole segment.

Indeed before using the right port at u, only the event with left port u could have set its live contents. That earlier event must have found that u had no earlier incoming. Hence its work is a suffix and is flagged. Conversely if t appeared earlier on the right, its left event has yet to happen, so it was either left pristine or received an ascending prefix. The only writes to an address other than t or u are **final** at a prefix origin whose two ports have now been used. Nobody can later need it as a live operand. Isolated t=u pairs simply put their own nonempty loop in place.

For an incoming t without an earlier partner and a full r, do not adopt r. Point to u and leave r in place. At an earlier incoming with too much q W(t) r, omit r in the same way. A full q can be closed at j pointing to t before restarting q at t. Equivalently when a prefix would fill the last slot, finalize it immediately at j, pointing to u, and leave u untouched. This saves the spill write. When u was the outgoing slot of the marked position, force the same termination **before** u. A pending suffix at u becomes final or an empty record at u remains to be filled when its own left event arrives. No prior address for the primary is necessary.

The latter calculation ([code](local.hpp)) is particularly simple. For earlier incoming take r as a ready empty suffix to u whenever q W(t) fills the register, the join would overflow, or the mark forces the split. In *all* cases compute q W(t) r. Only the storage address and the name depend on the readiness bit. One table write per event in addition to the initial identity fill. No separate sorting, staging of minima, or matching of final arms.

## A fixed word for arbitrary labels

Give each register 18 low bits for the name and the top bit for readiness. The middle 45 bits hold up to four base-2048 digits low first and one bit above all of them. The empty sequence is 1. Write p,q for two such numbers and k=floor(log₂ p). The product in path order is

    p XOR ((q XOR 1) << k).

Prepending w alone sends q to 2048q+w. These formulas include digit zero. The exact number of digits is (3k) shifted right by five for k in {0,11,22,33,44}. Bit deposit into four 16-bit lanes and one wide store at a moving output finger give the complete ordered tape. Ignore the excess lanes and provide three extra positions for the final store. The next link is in the same load as those digits. An eight-byte step can therefore register several unrelated labels without requiring that any spelling recur.

There is an even simpler one-sided law. Apply only the prepend rule, whatever the counter order. Once left u has acted, its waiting suffix can be adopted **only** at its unique predecessor t. If it has yet to act, end the current packet there. The argument requires no particular processing order. The mark is protected by treating its incoming right port as the ready empty suffix pointing to it. A cycle is read from its protected start. Thus every packet read is a concatenation of consecutive genuine steps and none crosses the protected cut. Multiple protected starts work by the same argument.

## Evidence

[Tests](verify.cpp), [synthetic totals](tiny.txt), [by block](audit.csv), [totals](totals.txt). All permutations with every start through eight positions and 4,500 random systems. The real comparison uses the 233 large blocks. For capacity 1–4 in the two-sided law, one-sided at four, and the one-write variant, check the whole marked tour against an independent stable sort, every word and landing. Check the bit-deposit tape, reversal, RLE1, bytes and CRC. The one-write version gives the same visit totals as allowing prefix spills.

| Capacity | Visits | Single-word visits | Writes after initialization in the spill version |
|---|---:|---:|---:|
| 1 | 26,567,581 | 26,567,581 | 31,136,775 |
| 2 | 15,155,574 | 3,743,567 | 27,622,394 |
| 3 | 11,183,169 | 799,877 | 26,822,609 |
| 4 | 9,781,072 | 261,976 | 26,618,242 |
| 4, prepend only | 13,459,956 | 4,768,677 | 26,567,581 |

[VM screen](price.cpp) · [Raw](price.csv) · [Paired](price.txt). GCC 14, Xeon 8573C VM, CPU 2, warmup and twelve balanced rounds per large block. Medians of sums, ms ×1. Inputs are S letters, induced T bands, dictionary, mark, preallocated scratch. Setup includes the sparse directory for T and every identity fill where needed. Use writes the **ordered identifier tape**, one dependent chain. Every timed tape was checked outside the clock. No acquisition of the observations, byte delivery, validation, small blocks or service inside the clock. Not an i9 timing.

| Arm | Setup | Use | Total |
|---|---:|---:|---:|
| S singles | 40.437 | 148.634 | 188.496 |
| T singles | 44.283 | 148.106 | 193.550 |
| S direct pairs | 66.223 | 113.486 | 182.302 |
| T prepend only | 74.552 | 87.023 | 161.225 |
| T both | 142.801 | 63.691 | 206.969 |
| T both, one write | 145.284 | 65.685 | 210.572 |

A second arm makes the output cheaper and the program dearer. Removing the extra writes does not change the verdict. The prepend rule gives a paired total ratio .8363 to T singles and its construction accepts any order. Test the existing **forward** queues and concurrent chains next.

Run `bash research/synthesis/one_table/replay.sh "$scratch" "$data"` with absolute paths, the [pinned fixtures](../diagonal/replay.sh) and [Rust geometry export](../couples/export.sh) if needed.
