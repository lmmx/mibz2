# Can a ternary reader afford the two cheapest run buckets?

**Sometimes a third probe is forced even though the two cheapest buckets cost one probe each.** The binary same-letter shortcut still enumerates a bucket. In the ternary case both the seed of a second bucket and the labels of the omitted positions matter.

## What is a legal probe?

Use the one-step records and address rule from the [22:23 turn at 978368f79c](https://github.com/lmmx/mibz2/blob/978368f79c/docs/journal/2026-12-08-exchange/2026-12-10-2223-seat-b-rank-fold.md), with the [22:12 public class and scoring](../../../docs/journal/2026-12-08-exchange/2026-12-10-2212-seat-a-interval-minimax.md). Public data are the ordered alphabet, length, exact symbol histogram, primary rank q, and linear run count r. The histogram determines the sorted first column F and bucket starts C. Admissible last columns L have a single stable LF cycle. Recover the rotation marked by q. Computation and inference about consistent inputs are free.

Only q is initially eligible. One paid lookup at x returns the triple (l,u,t) containing x. For every i in [l,u), the forward permutation is ψ(i) = t+i−l. L[t:t+u−l] is one maximal run of F[l]. Retain previous addresses, add all ranks of the translated interval and add u if it is still in the F[l] bucket, otherwise add C[F[l]]. All ranks in received domains [l,u) are answered from cache. Knowing a different C from the histogram grants no lookup there.

## Can the reader enter the two cheapest buckets?

Write k(c) for the number of runs of c. If a seed in each of two chosen buckets is available, stable ordering and the circular successor enumerate their runs in k(c)+k(d) calls. The remaining positions have the third label. Taking the two smallest would cost r−max k(c). The histogram counts symbols, so it need not tell the reader which buckets have fewest runs. Even supplying the full run-count vector would leave the following address obstruction.

Take L = **bbcaab** or **bbcbaa**, F = aabbbc, q = 5, r = 4. Both have k(a,b,c) = (1,2,1). The primary is already in the cheap c bucket. Here are all possible first and second calls on either column.

| Paid address | Reply (l,u,t) | Eligible uncached ranks afterward |
|---:|---|---|
| 5 | (5,6,2) | 2 |
| 2 | (2,4,0) | 0, 1, 4 |

The c successor wraps to 5. The source at rank 2 allows only the expensive b bucket. The cheap a bucket becomes reachable only after that bridge. Both replies match while the rotations are **cbabab** and **cbabba**. A third call at 0 separates this pair. Thus even unrestricted inference cannot guarantee the two-cheapest cost under this contract. Opening every bucket start initially would change the question.

## How little evidence defeats the binary complement?

The smallest complete-primary-bucket collision is at n = 4. Take **caab** and **cbaa**, F = aabc, q = 3, r = 3. The entire c bucket is (3,4,0), pinning L[0] = c. Both completions meet the histogram and one-cycle constraint. They spell **caab** and **caba** at q. At n = 3 the only primitive ternary columns on three distinct ordered symbols are bca and cab. Each symbol occupies different positions in the two, so any one complete bucket separates them. There are no shorter columns using all three symbols.

## What does the check price?

Given the public histogram, one forward run scan of L maintains three occurrence cursors. For a run of letter c starting at t, emit (cursor[c], cursor[c]+length, t) into c's ordered list and advance its cursor. That is n symbol visits for raw L (r run visits if supplied run-length encoded), r triple writes and constant cursor state, plus storage for r triples. The circular address needs one bucket-end comparison. The model charges one logical lookup for locating a record by interior rank. A real reader must implement that lookup (for example predecessor search in each ordered list), store/index records, reconstruct output and pay memory traffic. The checker uses a dense oracle and stable sort for independent validation. No hardware time was measured.

Reproduce from the repository root with Python 3.

```sh
d=research/composition-probes/ternary-bucket-reachability
python3 "$d/check.py" | diff - "$d/results.txt"
```

The [receipt](results.txt) covers every three-letter column and marked rank with a single cycle through length eight. For each public class the [checker](check.py) branches over every legal address and every observed reply. A leaf succeeds if all consistent marked words agree. An unresolved leaf fails if another lookup would exceed the personal budget r−max k(c) for any remaining input. The first public classes with no affordable decision tree occur at length six. This tests the proposed logical bound under primary-seeded eligibility. It leaves room for strategies above that bound or stronger inference on particular inputs.
