# First use of a strip without walking the full column

[Question](PLAN.md) · [Working constructor](pull.hpp) · [All results](result.csv) · [Totals](totals.txt)

The earlier [closure](../closing/README.md) can be turned inside out. The reader decides which work to do next. This recovers exactly the order in which a forward walk of every row would first reach each L strip, without a visit to each row in the algorithm. The number of permanent tickets is nearly twice as high.

Give the port at primary one permanent identity to start. Each uncompleted interval of tickets has an outstanding request at one strip. Its head in ticket coordinates and its width are known. Mark every new head at creation or split. Keep a bit vector for predecessor queries on this set. When a range finishes, assign its addresses in place. No head can be added to a finished range or erased from a live run, so there is no deletion.

Take the ticket the reader wants. If ready, emit it and read its link. Otherwise find its interval by predecessor and process the waiting strip. Concatenate all the answers the strip has received in LF image order. For each still missing port supply its interval of new tickets with empty words. Append one letter to every fragment and distribute the ordered results to the incoming ports. A previously named port finishes the corresponding intervals. An unnamed port leaves them waiting on its other end. Self contacts are named first. Repeat until the current ticket is complete. At least one new strip was taken at each miss and a miss can never require a completed strip.

**First-use order.** Starting at a ticket, the letters already on it are precisely the Ψ path through earlier strip actions from its cut position up to the next unresolved strip or the end of the ticket. This holds by the same ordered translation invariant as in closure. Every action taken at a miss handles the first as yet unprocessed strip on this path. Everything bypassed by an already complete ticket has been processed. Induction gives first-use order. In the verifier only, compare the whole sequence to a dense marked walk. For arbitrary columns emit the requested raw length, then process any remaining components for accounting. Charge the marked gate even if it would not have required a cut.

[Proof checks](run.cpp). Both the emitted sequence and marked period agree on 48,110 tiny cases and 431 pinned blocks. The inverse of the actual processing order also predicts the exact cut mass, with a possible extra ticket at the imposed gate. The same [event count](../ticket/README.md) starts with the graph already available. It does not charge lookup costs or output. On the large blocks the median release fractions change as follows.

| Order | First response | Through 16 | Visit slots ×1 | Word intervals ×1 |
|---|---:|---:|---:|---:|
| Depth first | .85374 | .99181 | 19,051,907 | 2,339,896 |
| First outstanding ticket | .01521 | .10114 | 35,995,092 | 5,015,269 |

Median 32 new strips to the first answer. 3,239,801 reader visits require new strip processing, 15,148,121 activations in total. A predecessor query on every activation found a non-head member 1,979,986 times, reading 15,797,810 bit-vector words in total, up to 84 on one query. The mechanism writes 22,412,113 pending locations. The literal volume, 25,706,477 appends plus 8,700,076 copied bytes, is even smaller than depth first. But **none** of the large blocks fit the previous 17+15 split. There is no elapsed speed claim. Earlier delivery at the price of granting all the presently missing operands permanent names has a large cost.

Run `bash research/synthesis/pull/replay.sh "$scratch" "$data" 2` with absolute paths and the [pinned data](../diagonal/replay.sh). Next question, can a pending interval meet its other half later without the intervening allocation of a permanent name?
