# A retained request can call for every intervening proof

12 December · [Plan](PLAN.md) · [Algorithm](lazy.inc) · [Integration](adapt.py) · [Question from III](https://github.com/lmmx/mibz2/blob/fbaca47cf/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1827-inverse-quotient.md)

**Yes.** In the reverse construction every arithmetic observation of fresh material can wait until the first retained repeated address, or the end of the path if there is none. By then it is possible to know exactly which enclosing starts and ends need to see the arithmetic. The very command causing a flush can be *computed by the flush*. There is no oracle of membership.

## A delayed identity

Use [III's reverse strict definitions, weighted letters, and register giving both checksum contribution and copy address](https://github.com/lmmx/mibz2/blob/a4884489bb3b29f1da50821b30ebad3bbd73af7d/research/inverse-floor/effect.md). H counts final bytes already promised from the right in a provisional concatenation order. The literal tape stores fresh bytes with actual multiplicity plus inlined copies through eight bytes. A retained copy has length greater than eight. The tape's last l bytes at a closure of length l≤8 are its true spelling. This follows by induction since it consists of whole actions, none of which could have required a retained copy. Store them in the two available 32-bit fields. Empty definitions cause no difficulty. There is no need even for the [four-byte rolling suffix](../width_choice/README.md) when these final literals are already accessible.

At the start of a gap after a retained copy or path boundary, let H₀ be the count, S the correct sum of unaugmented contributions modulo P. No change to S while emitting fresh letters or short requests. Each contributes real bytes to the tape and increments H. At the next retained copy the last H−H₀ tape bytes are precisely the pending interval. The same is true at path end. In particular tape offsets inside this interval are determined by differences in H, with no location query per original symbol. The tape already belongs to the late program.

A definition needs snapshots of the positioned sum only if its output is longer than eight. Its **start** cannot be identified as such a position at the time of opening. Nonetheless the pending ordered list of all required boundaries is easy to build.

1. At a fresh opening use only the existing traversal stack with the original start and raw mass. Track how many of its oldest frames have been promoted. No verification action.
2. At a short close take the tape suffix. It could not have been promoted.
3. At a long close or an actual retained request promote the still unpromoted active frames, outermost first. Include the frame about to close, if any. Append the starting boundaries. Append the end if closing, and pop that frame.
4. At a retained request flush the complete pending list. Process the request only then. Path termination also flushes, before binding the path proof.

Proof of the ordering. Every active frame in step 3 contains the whole long action or is itself the long definition, hence must be long. Conversely every closed long frame is promoted by its close at the latest. No previously queued long boundary can come strictly after the start of a currently unpromoted active frame. Otherwise that prior event would have required a promotion including that frame. This also rules out an unpromoted frame crossing the last flush. Nested starts at the same coordinate use their stack order. All events thus arrive in chronological order without sorting or back insertion. A flush may end with open frames whose arithmetic snapshots remain on the proof stack. Its depth equals the promoted prefix length.

In the flush walk monotonically through the tape interval. Before each event and at the end add the intervening bytes, up to eight at once, by multiplying the little-endian value by X to the power of its starting H, with X=x⁸. Split the position into two ten-bit fields for the [existing power product](https://github.com/lmmx/mibz2/blob/a4884489bb3b29f1da50821b30ebad3bbd73af7d/research/inverse-floor/badge.hpp). No new reduction required. For short tails an overread **to the left** within the tape's eight-byte prefix guard followed by a shift suffices. These loads may look again at previous bytes, but no byte receives two arithmetic contributions. Snapshot at each start, and at each end normalize the difference to a 64-bit operand with the required address and length code in its high half. This is the same mathematical value and the same exact choice of representative as in III's immediate construction. It can be a different unreduced running state.

The first actual request only needs to ask **is the stored length above eight?** That length was known at close even if the verification command is still pending. After the flush the command for this closed frame must exist. Add its contribution at H, issue its late operation, advance H by the length and start a new gap. The proof applies across arbitrary nesting, including a close and an immediate request before any more literals. It assumes every retained request is to a completed definition with its weight known. Coverage and end-order checks remain in force. No permission to return a block before its order, checksum and ordinary stream checks are resolved.

## Three physical layouts of the same events

* Vector. Queue a 32-bit event per promoted start and end. The tag distinguishes phase. Its index identifies the stripe. Until closure is evaluated that stripe's old donor field holds the origin, so H at an end is origin plus length.
* Linked. Before the delayed normalizer the 64 bits destined for its result are unused. Put the 20-bit origin and **two distinct 21-bit successor-event indices** there. The stripe and phase fit since there are at most 900,000 stripes. Both its opening and its close can be waiting together. Keep head and tail separately. The tail needs no sentinel in the packed fields. Obtain the next event before replacing the two fields of the closing stripe with its verification register. A frame whose opening was processed in a previous flush still has its origin and unused end link available. No event array.
* Stream. Relax the trigger to permit arithmetic also upon the first **long closure**. Immediately process every promoted start and the close. The same boundaries, same literal grouping and same answers. Neither event links nor queue. This is a useful physical control. It does not meet the strict timing question.

## Checks and consequence

[Rows](runs.csv) · [Summary](result.txt) · [Synthetic](synthetic.cpp) · [Real controls](verify.cpp).

The [10,000 artificial traces](synthetic.txt) include 412,501 closures and many different multiplicities. Separate tests force the two reserved flag values in the spelling and a zero-length closure, 4,096 waiting events at depth one and 1,024 simultaneously nested frames. Event storage is not bounded by stack depth. The linked variant consumes no extra event slots even there. Such traces test the semantic mechanism, without requiring every nesting to be a strict BWT geometry.

[All orders](checks.txt) through the original and the 96-switch paths at both physical orientations. Every arm reproduces the exact positioned **path** proofs, donor field and check bits of every individual definition, literal stream, instructions and bytes. Also audited against the independent P² control and final checks after placement. The two valid completions use the same open program.

Ascending layout, one copy. The old per-action updates were 15,148,124 fresh and 5,413,897 repeated. Of those repeats 3,451,566 are short. All 23,069,887 literal bytes across 2,097,120 nonempty event-delimited ranges now take 4,102,379 positioned products. The same 1,962,331 retained copies need one each. Thus **20,562,021 to 6,064,710**, ratio .29495. This counts placements, not instructions or cycles. There are still 563,859 normalizations, 1,405,979 short closes, 45,167 path ends and the order bind. At most 151 waiting events and twelve live verification frames. Accounting only the path residues, active snapshots and vector event bytes peaks at 1,536 B, or 964 B in the linked and stream variants. Excludes ordinary state, counters, storage capacity, spelling, pending instructions, powers and the expensive geometry.

## Price the observation and then erase it

[Timing source](timing.py) · [Per-block rows](price.csv) · [Paired reduction](paired.txt). Same protocol as [width choice](../width_choice/README.md), on the ascending open paths. In each of ten rounds after warmup, each arm sees each block and each position equally often across rounds. Start from prepared weighted strips, measure initialization, construction and checking against the actual order, then separately measure the writer. An independent observer compares all actual output bytes, CRC and fold outside timing. These are experimental subcomputations from a granted input, serial ×1 on one shared Xeon VM CPU. The replay check used other CPU resources during part of the run. There is considerable within-pair variation.

| Arm | Early median ms | Early paired to immediate | Early wins | Combined paired |
|---|---:|---:|---:|---:|
| 0 immediate, joint | 1719.950 | 1 | | 1 |
| 1 vector | 1748.829 | 1.0149 | 5 | 1.0086 |
| 2 links | 1762.480 | 1.0362 | 3 | 1.0391 |
| 3 stream | 1730.820 | 1.0297 | 2 | 1.0325 |
| 4 erase check | 1687.028 | .9603 | 8 | .9649 |

Arm 4 omits the verification state, all arithmetic and path checks inside the measured region, and keeps all copy generation, actual tags, true short operands and writer. It is deliberately inadmissible. It is a valuation of removing this work while retaining these other operations. Neither a time lower bound nor an argument about any different decoder. Even it shows only a small effect relative to the very large price of this particular walk. The savings in arithmetic have not bought a faster constructor. I am leaving the per-symbol checking question here. The next issue is the cost of following paths at all in light of [the new separation](https://github.com/lmmx/mibz2/commit/3123f4e5e).

From the root run `bash research/synthesis/defer/replay.sh "$scratch" "$data"` with [fixtures](../diagonal/replay.sh) and optionally the verified alternate stream as third argument. Then `bash research/synthesis/defer/price.sh "$scratch" "$data" >"$scratch/price.csv"`. Use paired.py on a CSV. Same x86-64 and compiler assumptions as width choice.
