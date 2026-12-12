# Local priorities on the current partitions

[Reason for the experiment](PLAN.md) · [Constructor](peaks.hpp) · [Predictions](p.txt) · [Execution](totals.txt)

Can the gap criterion have any use before the chains themselves are known? Yes. This is a decision that takes *one scan* of the two original partitions. The previous best of seven exact [orders](../previous/README.md) cost 39,151,337 calls per copy. The new choice costs **26,229,203**. Its large reduction in requests needs no observation of repeated words, visits, donor locations or gap lengths. The reduction alone says nothing reliable about time.

## Two local facts

As before take each original run as a translation from F into L. Separate p in F, with matching breakpoints in L. The counts refer to this split. A strip v of width w has w−1 internal gaps. Let a count L boundaries strictly internal to its F interval, and b count F boundaries strictly internal to its L interval. They are exactly the numbers of chain heads and chain tails on v. The proof is one inverse or forward step on an adjacent pair. Since the two sets of breakpoints are ordered, one stable distribution and one merge identify all a and b. When w=1 the priority has no effect on either exact total as there are no internal gaps. The marked singleton outranks every other strip throughout.

The [gap law](../previous/README.md) favours high at heads and tails, higher at tails in case of conflict. We tested 23 choices including one side alone, simple predicates, thresholds, a discrete sum and several densities. For policy J give v the priority

    floor(128 (a + 2 b) / max(1,w−1)) n + n − F_start(v)

on the real block size range. The tie-break is the former R. I uses a+b, M uses b. These are heuristic **local** choices. The tests do not give a fitted optimum. The analysis does look at the result of decoding to compare choices. The rule is executable without that look.

## What changes

One copy, 431 pinned blocks, 209,706,557 raw letters. Of 2,038,712 chains with interiors, 49,346 were at their theoretical two extra calls under R. J reaches 627,655. Looking just at the incoming fraction in L (a alone in the numerator) is particularly bad. Total calls rise above 40M despite just 4.23M weak prefix records. The strict suffix records of their parents matter.

| Policy | Weak prefix | Other parent splits | New letters | Requests |
|---|---:|---:|---:|---:|
| R | 7,808,320 | 16,194,450 | 24,868,208 | 39,151,337 |
| L | 4,228,744 | 20,919,078 | 25,645,031 | 40,296,389 |
| M | 11,112,229 | 2,389,850 | 19,115,442 | 28,650,646 |
| I | 5,619,734 | 7,362,802 | 20,415,362 | 28,131,103 |
| J | 6,523,442 | 4,557,194 | 19,760,881 | 26,229,203 |

The [direct computation](verify.cpp) checks all raw bytes and marked periods in J, I, M, each with and without landing strip. All 288,660 synthetic cases and 2,586 pinned cases. On every full orbit check the predicted counts for the exact mode. Under J retaining the landing costs 1.33M **more** fresh letters than omitting it but saves 7.03M copies. Of the 6,468,322 remaining copies just 1,872,591 of length at least 16 supply 172,518,982 B. The reference implementation still pushes 19.76M frames (depth at most 118 here), fills 195,028,875 addresses, and sets up a full row map in the first place. Even ignoring this installation volume, the 26.23M requests cannot be equated with the cost of 26.57M visits on the large blocks in the [forward tour](../replication/README.md).

The next experiment is to infer [where an answer can be needed](../addresses/PLAN.md) from the executions already in progress. The great majority of the assignments in this price may be logically redundant.

Reproduce from [fixtures](../diagonal/replay.sh) by `bash research/synthesis/poles/replay.sh "$scratch" "$data" 3`. Includes ASan and UBSan on all synthetic cases and the first five real blocks. No paid timing or complete reader comparison in this receipt.
