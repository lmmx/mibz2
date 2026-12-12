# A bank chosen before spelling or target

[Question](PLAN.md) · [D’s experiment](https://github.com/lmmx/mibz2/tree/069ced902/research/composition-probes/shared-spelling-fields) · [Actual allocator](resident.hpp)

None of the 233 large [first-request programs](../pull/README.md) fit the earlier 17+15-bit instruction. In particular some need over 180,000 tickets and others over 46,000 word intervals. D's use of the same bits in both addresses gives a way to use **the same instruction format before and after closure**, with no remapping or bank calculation inside the final loop.

## Whose bank?

The reader knows its present ticket x and receives a word containing the next ticket y and the spelling of x. Let the low 18 bits be y. Its upper two bits name a bank. Choose a 14-bit index q for the current spelling in **y's** bank. Return (q<<18)|y. One mask and one shift right by 16 recover both addresses. Neither the incoming nor the outgoing answer of a freshly named ticket need be known. The target interval and the spelling are known together when the frame closes. Allocate q only then. The route is even allowed to point to a still unresolved ticket.

Splitting a completed translation x+i→y+i when it crosses a bank boundary gives at most one new record per boundary, summed across the whole program. The images are disjoint and consecutive on each translation. The same bound holds on the source side, or their sum if using both sides. With the original single increasing ticket order, two shared bits overflow 17 blocks using either endpoint. Three still overflow one block using y. Addition of the two three-bit bank indices modulo eight works, with 1,646 extra records and extra composition on reading. [Detailed comparisons](stats.txt).

**There need never be a bank split.** Every opening assigns one interval. Every later split stays inside its parent interval. Every resulting record maps a subinterval of one opened interval into a subinterval of another. So, give the entire opening to a single bank. Width is known at that moment. This uses facts about the construction, independent of the particular spelling or its unknown future cuts. There is a different capacity problem for each bank, both allocated addresses and final records.

[Balancing tests](balance.cpp), [results](balance.txt). Choose the bank of least allocated width. This test works online, no upcoming demand, target or spelling. The maximum over the 431 blocks is 45,973 of 65,536 slots, and 14,404 of 16,384 descriptors. One descriptor value is reserved for pending work. Other online rules include current pressure from newly completed words. No rule is guaranteed to fit all inputs.

## Reuse on a live reader

[Execution](actual.cpp) · [all blocks](actual.csv) · [checks](receipt.txt). Allocate physical banked IDs immediately. No table mapping old tickets to new. Initially all bits are set. At an interval head write the internal ID of the active object under the reserved high code. The other cells remain empty. On a split, the new head gets an active ID of its own. On completion emit the final addresses incrementally, leaving the 14-bit spelling index unchanged. No carry into the bank. Recycle the ID. A pending request for a head directly names its work. Only a pending interior requires the predecessor query from [first use](../pull/README.md).

On all 48,110 synthetic cases the live raw reader agrees including short cycles. On all 431 pinned blocks it agrees again, as does the second reader from the completed array. Scalar RLE1 on the equivalent reference, CRC and fixture comparisons are outside the program. 35,995,092 visits, 5,015,269 records, 34,406,553 bytes. Up to 16,919 outstanding intervals but 18 bits for their temporary ID under the reserved code. The new implementation needs 2,628,272 bitmap-word probes, down from 15,797,810 with an unconditional predecessor at a miss. Both numbers include probes of the word containing the requested position. The array reserves a full 1 MiB and the span bank 256 KiB per block. This reader also retains a graph, active lists, uncompressed pending spellings and a pool. The allocated holes and registrations have no timing credit here. The result rescues physical addressing. It does not rescue the count of issued visits.

Run `bash research/synthesis/arrival_bank/replay.sh "$scratch" "$data" 3` with absolute paths to scratch and the [pinned data](../diagonal/replay.sh). Reruns the original pull execution as well.
