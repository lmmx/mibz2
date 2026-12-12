# The copy request can own a place in the output before it owns any bytes

[Plan](PLAN.md) · [Queue and direct writer](queue.hpp) · [Integration into the verifier](adapt.py) · [D's bounded grades](https://github.com/lmmx/mibz2/commit/aaee483cb) · [III's question](https://github.com/lmmx/mibz2/commit/b8d17a729)

**The verification events suffice.** One can eliminate both the entire book of requests and a separately allocated queue during acquisition on prepared weighted strips. The donor's bytes do not have to exist when its copy is verified, or even when the destination becomes a queue member. Resolving a pending request again costs one word at its own destination and a short dependency. The integrated timing rejects this version as a way of changing the cost of the walk substantially.

## A proof independent of the issue schedule

Use the [stream version of deferred proof](../defer/README.md). Count H output bytes promised from the right. Write every fresh byte and every inlined request of length through eight immediately on a provisional output loan. At an arithmetic event the bytes between the last arithmetic boundary and H are already there whenever this is a fresh gap. The bytes of any short frame are also already there when the frame closes. In both cases a load, byte reversal and shift give the same operand as the independent chronological tape. Process all retained requests using the ordinary normalized register **before** executing them. Advance the arithmetic boundary with H over exactly the length promised. Thus none of the arithmetic or short closure reads ranges over a pending long copy. This also works at zero length. The implementation uses eight bytes of guard at either end to allow wide literal writes to reach into the untouched prefix and wide reads to reach beyond the right end. Any excess bits are removed by the shift. The same address system is kept for the entire loan.

At a retained proof event give the copy the grade of its length in the intervals 9–15, 16–31, 32–63, 64–95, 96–127, 128–159 and 160 up. Flush the group after 256 such requests or at the next path proof, whichever comes first. Within a group issue grades in increasing order, stably. The [containment result](https://github.com/lmmx/mibz2/blob/a18959da0d325b17d8b65197d189c2b97771c46a/research/inverse-floor/lengths.rs) applies at the point of acquisition too. Every retained copy producing some part of a donor lies wholly inside that donor. It was promised earlier and is no longer than the present request. Literal dependencies have been deposited, and the ordering resolves copy dependencies, including ties. A flush before a request is always permissible. The fixed-width stores can overlap each other within one copy but always assign the same bytes there. They never overrun its destination. The two executions are thus compatible even when a donor is itself full of instructions at the point its proof is consumed.

## What holds the instructions?

* Immediate control. Execute each long request on arrival with ordinary memcpy. Keep verification exactly as above.
* Separate. Seven arrays of 256 64-bit commands use 14,336 B plus counters. Each word specifies length, donor and destination, twenty bits each. The packed pressure limit is common across grades.
* Linked. A long copy promised at H reserves [end−H−length,end−H). Write its 64-bit command at end−H−8, inside that interval. Keep a head and tail per grade. Replace the destination field by a link to the next H+1 of the same grade, zero initially. When appending, patch exactly three bytes of the old tail, then give the new position to the tail. Twenty bits are sufficient for the link even after adding one since at least nine positions remain and the length of the loan is below 2²⁰. Drain by reading the link before fulfilling its request. Later writes are to the left. Earlier copies are disjoint. No head may point into another pending command. No separate array of commands.
* Prefix. A whole 14,336-byte queue fits at the left end while the requests and actual deposits are still to its right. Just before **any** touch could enter that prefix, flush. Include the whole reach of a wide write of a short request. Run the residue immediately where there is no longer room. The test of the queue boundary is in the measured path. No need to locate earlier commands by their output addresses.

These are logical placement statements. Even the interpretations without a separate queue require a whole provisional byte loan up front. A long source can remain live across many groups. Later path selection in the two-order case is by intervals of this same loan. No relocation into a final contiguous user buffer is claimed. The compact [book](../defer/README.md) arm can defer that loan until after its proof. A different service problem can therefore prefer it even if the integrated time loses.

## Tests and prices

[Byte and proof tests](verify.cpp) · [Audit](audit.csv) · [Counts](actual.txt) · [First timing](price.csv) · [Repeat](confirm.csv).

Synthetic controls exercise 409 consecutive equal-length dependencies through the grade boundaries, a partial wide overwrite just at prefix exhaustion, and loans of lengths 1 through 12. They also passed ASan and UBSan. In every one of 431 blocks, all four direct arms reproduce the registers, path CRCs, placements and exact provisional bytes of the joint normalizer. Check both ascending and descending 96-switch layouts against the pin and alternate stream and the single marked lap against the pin. Every provisional byte comparison starts with poisoned memory. Both stream checks and ordered consumer sums agree.

With a single path per block, **7,794** nonempty groups and 53,310 occupied grade lanes exactly match D. The holes take 1,909,021 three-byte patches, in addition to 1,962,331 eight-byte deposits and reloads. Across all 256 outstanding requests the maximum simultaneous promised copy length is 84,488 B. Prefix storage sends 29,817 to immediate execution. Under ascending open ordering the same request count instead gives **41,179** nonempty groups and 232,378 filled lanes. Prefix storage then sends 33,251 requests directly. This is the case used for timing.

[Protocol](price.cpp) · [Paired reductions](score.txt) and [repeat](confirm.txt). VM Xeon 8573C, one thread on logical CPU 2, GCC 14 with assertions, 10 rounds after warmup in each execution, each arm in each position twice for each block. The first execution overlapped a CPU-bound rank audit on the VM in its early rounds. The repeat was run separately. The second execution reuses the same compiled executable and schedule. Start from prepared weighted strips, initialization and real walk, all checks against the given order, actual writing including any later book interpretation. Provisioned loans, gathering the geometry, discovering the separated paths and the external consumer and byte check are outside timing. Serial ×1. The two runs were separated because the first apparent separation of linked and separate queues merited a check. No new i9 measurement.

| Arm | First total median ms | Repeat ms | First paired to immediate | Repeat paired |
|---|---:|---:|---:|---:|
| Immediate | 1620.902 | 1541.031 | 1 | 1 |
| Separate | 1637.823 | 1560.183 | 1.0189 | 1.0138 |
| Linked | 1603.983 | 1573.700 | 1.0006 | 1.0224 |
| Prefix | 1624.469 | 1558.873 | 1.0072 | 1.0115 |
| Write book then render | 1645.783 | 1573.597 | 1.0237 | 1.0290 |

Linked beat separate 10/10 times at .9848 initially and 6/10 at .9950 on repeat. It beat immediate just 5/10 and 2/10. A late benefit in a supplied replay has not transferred. Removing both the tape and its late writer, while allowing a full loan early, still leaves the main acquisition burden nearly intact. Leave this execution. The [new question](../coarse/STATE.md) is how much of a next action can be acquired before deciding the addresses.

With the [fixtures](../diagonal/replay.sh), [other stream](../width_choice/replay.sh) and absolute paths, run `bash research/synthesis/holes/replay.sh "$scratch" "$data" "$other"`. Set CPU to an available logical CPU if necessary. Use python3 score.py with each recorded CSV for the original timing reductions.
