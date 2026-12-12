# The exposed end chooses the next strip and assigns its first output location

[Question](PLAN.md) · [Length-only constructor](seek.hpp) · [Tests](verify.cpp) · [Borrowing from either side](donor.hpp) · [Totals](counts.txt)

Can we find the requests ahead of a reader which no longer has to consume every completed link? With two-ended [elimination](../eliminate/README.md) one can learn the entire order of first use, including the exact **first output offset** of every strip visited, without spelling a single intervening word or touching the interior rows. This is a different cost from the [first-use reader](../pull/README.md). The number of tickets becomes tiny. The number of interval joins more than doubles. In looking for what these joins actually do I found a large directional imbalance. That is the reason to try a [different ownership of requests](../previous/PLAN.md).

## A determination from the unfinished end

Keep only the distances on the ordered paths. Initially open the primary and self contacts as in elimination. Opening a path from an unprocessed strip x to an unprocessed strip y gives the sending end a ticket interval as its new successor. Maintain the following sparse directory for walking **against** LF from tickets.

* At the start of each interval keep the length along the already removed path and the owner of its next unprocessed end. After the end reaches another ticket, record its number instead. The two intervals advance together in order.
* At a request do one predecessor search for the enclosing interval. If its destination is already a ticket, advance the position by its length and use the destination adjusted by the local offset.
* Otherwise remove the indicated strip v in its entirety. The current ticket is in exactly one outgoing interval, and exactly one match through that interval. Carry the remote end of that match directly into the next iteration. If that is a live end no predecessor search is needed. Update the directory for new intervals and the changed paths. At a ticket destination the implementation does one more search to take the final interval, which could also have been kept in the carry.

Let t be the position at entry to the current ticket and B the length on the outgoing operand of its match. Every path in the interior has been eliminated, hence has already had its first visit. The next new strip is exactly v at **t+B**. Every landing at an old ticket skips only eliminated interiors. This proves the first-use assertion, including the stopping position and period, by induction. For disconnected inputs we can complete the geometry after getting the marked orbit. The directory stores one current start per interval. The proof program writes even the current entry on every activation. Low search counts alone do not make the directory cheap.

[Independent oracle](estimate.cpp) computes the order from a full marked dense traversal, then eliminates. It was used for pricing before the constructive result. The [constructor](verify.cpp) instead computes from runs and primary, then checks every first date, order and period against dense inversion. Agreement with the oracle on all 431 blocks, and dense checks on 48,110 synthetic inputs. On the copy of 209,706,557 raw letters, 15,148,121 marked strips, 669 openings, 14,411 tickets, 13,896 final records. 549 requests find a closed interval at once. 13,862 do new work. 15,176,310 directory updates. The original demand policy with the same first uses assigned 35,995,092 tickets, but this new approach pays **64,045,179** matches.

## Can the first use also supply a donor?

A [five-letter counterexample](counter.py) is L = bbaaa with p = 1. In the forward word abaab, first visits to L strips occur at offsets 0, 1 and 4. Both a's at 2 and 3 come from a strip previously seen. Yet aa has no earlier occurrence and no occurrence even around the circle meeting a first-visit position. The first visits alone do not give a string attractor.

Write an actual match in output order as B c A. At the current ticket **B is already written**, or it can be completed when entering the ticket. Emit one byte c at the first date of v, then use the previous answer for A. This entire interval is a real output slice. For any other match sharing the outgoing operand, B c is a slice ending just after that date. For any sharing the incoming operand, c A is a slice starting there. Otherwise c alone has a donor. A one-to-one match shares both only with itself. These tests can use the local cell identities of the two lists even on a split. All such promises are fulfilled by the end of the activation, since only paths from earlier activations are needed to write A and B.

For each other match keep the slice and up to two older handles on its sides. At the first demand expand the references in order. Replace the entire used expression with a pointer into the actual output. The program only copies from completed, nonoverlapping bytes. This realizes the marked raw lap without copying a prefix at each extension. It still has a four-int record **per match**, a map, separate incidence labels and an evaluation stack. A claim about low storage would be false.

[Proof by execution](donor.cpp) over all 48,110 small columns, arbitrary cycles and all 431 real blocks. Check every raw byte and marked period. ASan and UBSan on synthetic data and five pinned blocks. An early assertion was checking labels on other components after stopping their maintenance, now the audit continues geometry only outside the marked component. No expansion, CRC, compressed front or delivery is being priced.

* Literal concatenation at every match would produce 4,051,562,164,824 B. Of these the old B at current requests accounts for 4,046,266,759,943 B. Other matches still account for 5,087,822,083 B.
* Among 48,897,058 other matches, **41,104,310 share c A**, just 11,507 share B c and 7,781,241 share neither side. The first side gives 103,279,267 logical donor bytes beyond c.
* With the donor rule 3,340,640 other matches need just one slice, 43,743,450 have one extra operand and 1,812,968 need both. Every composite receives a first use. Actual copy calls 50,622,711. Only 1,526,535 are at least 16 bytes long, responsible for 116,851,057 bytes.

The striking direction is precisely the one in which this construction **sent** c A separately into many different paths. Could c A stay at its source as an answer to any later request instead? Test it with no directory of incoming customers at all.

Reproduce with `bash research/synthesis/next_request/replay.sh "$scratch" "$data" 3` on the [original data](../diagonal/replay.sh).
