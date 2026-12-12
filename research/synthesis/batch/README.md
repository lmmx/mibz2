# Bring forward the endpoints in a range of widths

[Question](STATE.md) · [Algorithm](chain.hpp) · [Independent count](predict.hpp) · [Checks](chain.cpp)

Instead of finding the band under each incoming strip in isolation, split the response in both orders by *all* the endpoints of a group first. The [disclosure law](../insert/README.md) still applies. The initial value in each direction becomes the first disclosure number of the earliest group touching that endpoint, before any arrow in the group. For a nonempty path there is a single greatest arrow key. A directional scan seeing even one record must eventually record that key. The intersection of the two sets of records is therefore one if both scans see a record and zero otherwise. The independent dense census counts joins with two running maxima. It is not consulted by the constructor.

Pass down the current exterior from the right in each order together with the group's translations in decreasing coordinates. Detach the portions under them as separate lists. Each band has two right-end handles that point to one another. Upon subdivision from either side the old handles stay with the right piece, the new pair is inserted immediately to their left in each of the two lists. Thus the second pass may refine pieces in a list detached on the first without invalidating any handle. A join pops the last matched pieces at its own paired lists. It replaces the two *outside* handles' pairing and word, leaving both their list positions intact. Only a link to the previous handle is needed. When the group is finished the two surviving exterior lists are exactly the response on which to start the next group.

**Accounting identity.** If preparation made p cuts, exactly B + p − B' joins will exhaust equal widths, where B and B' are the numbers of bands before and after the group. An unequal-width join pays for one cut and consumes one band. Equal-width joins alone decrease population. Thus for fixed groups the total number of equal matches is independent of internal disclosure order. It is the *additional* shorter-side cuts the order affects.

The [ledger](chain.csv) uses floor(log₂ width) divided by b for the level. Groups visited from high to low. Inside each, disclose in decreasing width with original L order for ties, or use L order throughout. The proof version still sorts both lists. Costs for one copy of the 233 large blocks are below. Scan counts both the intervals traversed in detached lists and skipped pieces of the exterior. Products count ordinary binary word nodes.

| Selection | b | Inside | Preparation cuts | List visits | Joins | Equal | Products |
|---|---:|---|---:|---:|---:|---:|---:|
| Above 16 | 1 | Width | 1,651,926 | 5,884,387 | 1,079,138 | 836,057 | 1,277,581 |
| Above 16 | 2 | Width | 1,695,850 | 4,104,223 | 1,230,291 | 879,981 | 1,455,155 |
| Above 16 | 2 | L | 1,695,850 | 4,104,223 | 1,244,227 | 879,981 | 1,477,791 |
| Above 16 | 32 | Width | 1,830,984 | 3,130,400 | 2,252,475 | 1,015,115 | 2,517,671 |
| All but mark | 1 | Width | 15,470,670 | 47,006,774 | 16,631,458 | 15,470,670 | 20,147,735 |
| All but mark | 2 | Width | 16,640,818 | 37,637,437 | 18,091,122 | 16,640,818 | 21,444,516 |
| All but mark | 2 | L | 16,640,818 | 37,637,437 | 18,141,940 | 16,640,818 | 21,529,998 |
| All but mark | 32 | Width | 18,477,485 | 33,619,335 | 32,015,031 | 18,477,485 | 40,470,086 |

[Tests](chain.log) compare 24,374 intermediate responses with the independent gap-opening solver, including actual words. 15,390 primitive synthetic systems, 13,295 finished decodes. All 431 pinned blocks pass all twelve configurations with the predicted price, reference bytes and CRC. Trusted fixtures. No price here includes bitstream input, temporary allocation, sorting or the final reconnection, grammar expansion and verification. The experiment trades predecessor searches for sequential-order visits on linked lists, still a large cost. This motivates [late activation](../nearest/STATE.md).

From the root run `bash research/synthesis/batch/replay.sh "$w"` with w prepared by the [fixture script](../diagonal/replay.sh).
