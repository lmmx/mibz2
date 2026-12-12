# The occupied payload can implement the admission rule

[Question from D](https://github.com/lmmx/mibz2/commit/c7b83a62e) · [First allowance result](../credit/README.md) · [Reduction](test.py) · [Receipt](results.txt)

Give the controller **only an upper bound on the number of outstanding large jobs**. It can match the exact two-cap rule at all possible take times on the pinned sequence. It need never receive individual labels. One physical version replaces the count by free space in a particular ring of symbol pages. But exact decisions on arbitrary streams require almost as many distinguishable states as the individual labels. Even a perfect aggregate can transfer information into the reader and its storage. None of this will speed the live scan on its own.

## Space as the decision

Use D's **secondary** model of W=8 ordinary permissions and H=16 tags. Charge large precisely when the entropy symbol count S including EOB exceeds 1,024 in this experiment. This selects exactly the previous 233/431 large jobs. As in D this section concerns symbolic occupancy. It does not turn a tiny code stream into a general upper bound on decoded output. See the [one-selector example](../credit/README.md).

Give each tag the first 128 symbols. Put the next 960 symbols of a job in its consecutive pages of 64 symbols, allocating only nonempty pages. Any further material is separate. A job takes

    g(S) = min(15, max(0, floor((S−1)/64)−1))

pages. A large job always fills its allocation of 15 pages in the sense of owning all fifteen. The last need not be full of symbols. Let A be total outstanding pages. The number of large jobs is at most floor(A/15). A scan must own a whole permission and a tag before starting. Allow another scan iff a tag is free and A<120. This guarantees at most eight large jobs for **all inputs**. With an ordered page ring of **134 pages**, the latter check is exactly the capacity check for 15 more pages. Reserve 15, commit only the occupied prefix when the scan ends, and release that prefix at ordered take. There is just one scanner. Intervals can split on wrap. Record the true end of each allocation with the corresponding tag or retain the consumer's end pointer. An additional tail can be demanded once a scan leaves page fifteen. Such tails are covered by the large bound. The tag ring and this page ring hold 10,624 symbol slots in total, before all such tails, allocator and control costs. They are a proposed accounting layout. A real worker currently expecting contiguous symbols could incur fragmentation costs.

In the general form a large item takes B units and a small one takes less than B. Use capacity (W+1)B−1. No live subset with more than W large can fit. Reserving B more is equivalent to having strictly fewer than WB units live. If **all small items together** in every consecutive substring of length at most H−1 take less than B units, the integer quotient equals the true count at every such start. Thus no waiting admission differs from the exact rule on any service realization. Conversely an aggregate equal to the count on every such substring requires this same condition. Equality of the admission decisions alone is weaker.

## What does not go away?

Let the live ordered mask have L positions. Include no per-job labels or status oracle from outside the controller when it must answer arbitrary future take and issue events. At fixed L put K=H−W. The minimal exact distinction among histories is the **locations from newest to oldest of the last K small jobs**, or all of them if fewer. K=0 needs none.

For a suffix of length t with u small jobs, possible immediate admissions if all future issues are large before the next take number

    min(H−t, W−t+u) = W−t+min(K,u).

If any such capped count differs, first take away the complementary prefix and issue only large jobs until one history blocks. The distinction is necessary. Conversely the most recent K small locations determine all these values. A take just truncates the represented suffix. An issue shifts the ages, inserting age zero if small and discarding the oldest excess small age. Nothing once forgotten can matter again. Thus the distinction is sufficient, including when a take happens between scans. For the reachability count consider completed issues and takes. A nonempty history is reachable iff its prefix through the penultimate live position has fewer than W large jobs and L≤H. Necessity follows at its last scan. Issuing without taking proves sufficiency.

At 15 live jobs the histories with at least eight small have binomial(15,8) possible capped records. The histories with seven small must have a large newest job, giving binomial(14,7). That is **9,867 distinguishable states**, requiring 14 fixed bits even though L is given. At 16 live jobs there are binomial(16,8) possible capped records before testing reachability. Subtract binomial(14,6) with both oldest and newest explicitly small, because then there is no place to hide another earlier small position and the final scan was impossible. Any other choice with newest small can take an extra small at the oldest position. This again gives 9,867. [Exhaustive histories](results.txt), including every W≤H through H=9, check the distinguishing signatures against all capped suffix responses.

Consequently the cheap aggregate *for the consumer* does not mean that the machine as a whole forgets the identities. For example differences between consecutive free-space observations in the absence of takes disclose the classification. Old endpoints retained for release are information. The construction incurs no separate test on every label at the admission site. It does require the page effect at issue, the release addresses, and an actual place for outstanding jobs.

## What the data say

All 25,755 nonempty substrings of length at most 15 on ×4 have at most **14** page units from small jobs together. Even through length 31 the observed maximum was 14. Counting exact occupied symbols in positions 65 through 1,024 instead, the small sum is at most 950 out of 960. Both estimates are exact on this file. Counting *every* allocated 64-symbol page after the first, capped at 16, gives small sum up to 17 and twelve inexact counts at length up to 15. Yet none changes the admission barrier. There is no claim that 128 is uniquely best, nor that an arbitrary file has this property.

Check the model again on [the earlier 16 service triples](../credit/README.md). Use the same W and H on **all** four source panels. The two exact estimates reproduce every FIFO scan start and every take. Ordered takes free reservations, eight workers process the issued jobs FIFO, services are fixed. The peak large count is eight throughout. In an additional test let one aggregate answer clear as many upcoming starts as fit even if they are all large, within the tag cap. Recheck only upon exhaustion, with fewer than W jobs always clear. Even then **1,092 to 1,320** of 1,724 starts query the aggregate at least once. Most starts still use the answer. No new i9 measurement, no saving claimed. A useful change would make a physical payment the controller already needs play the role of the aggregate. Merely computing g separately at each job is a transcription of the old classification.

To reproduce, run [the previous replay](../credit/replay.sh) with absolute fixture and scratch paths and then `python3 -B research/synthesis/rights/test.py "$scratch" | diff -u research/synthesis/rights/results.txt -`. Python 3.12.14.
