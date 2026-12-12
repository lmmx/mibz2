# Reserve the output before finding the count sites

On the pinned Wikidata stream **all 431 expanded block lengths can be
certified without walking the ordered lap**. Given the actual last column
and primary, a few rank queries about overlaps and the seam suffice once
we know which letters follow four equal letters. This still leaves the
problem of placing the contents of a loan.

[Protocol and successive freezes](PROTOCOL.md) · [per-block inputs](blocks.tsv) ·
[rank census](extent.tsv) · [reservations](reservations.txt) ·
[rotations and cuts](results.txt) · [fixed groups](permissions.txt)

## What the i9 measured

[Island experiment](../island-loans-i9/README.md), clean
3acd4f7f594d89ae4105f8dbb266320b400c1ae8. I verified the start,
evidence and exit-zero end records in
`receipts/bench-island-loans-i9/20261212T154128Z-3acd4f7f594d`
at evidence snapshot c67a58d1142631f8c9e1113fb68e629b09bf7562,
and the archive `island-loans-i9/run-20261212T154133Z.tar.gz`
at 742303ee207cb6ba6cdcfe37489931636061a626. SHA-256
`dc31b3fe8a0bcac3ebd59ea35d605fff3f85e6471f1b1436840f2f89dc2f40f3`.
Offline score matched byte for byte. Twelve paired rounds, 96 wall
observations, 18 separate repeated controller samples. The four copies
deliver 838,800,784 bytes including CRC and ordered fold. Building the
program and acquiring count sites were excluded.

| Supplied evaluator | Workers | Groups | Median ms | Repeated IMC GB per pass |
|---|---:|---:|---:|---:|
| I, dense finish | 9 | 1,724 | 62.4656 | 1.9333 |
| P, count cursors | 9 | 933 | 44.1778 | 1.2640 |
| C, count cursors | 9 | 1,724 | 28.8863 | 0.4515 |
| F, count cursors | 5 | 933 | 26.2079 | — |
| S, count cursors | 7 | 933 | 26.4819 | — |

P/I 0.71161 [0.70448, 0.71420] passed the registered opportunity
and 62.19 ms tests. P missed 40 and 30 ms. C, F and S remain exploratory.
IMC totals are idle-corrected system traffic in separate samples.
The following work is untimed, retrospective and local. It adds no
physical trial.

## How much can be outstanding?

A reader returning groups in order lets each worker hold two loans.
Workers take every w-th group. With j next to return, even a stalled
reader can leave at most groups j through j+2w−1 outstanding. Each of
these has a distinct slot. Charge each group its final output plus
the union of source bytes read by 32-byte bursts and count loads, four
bytes per command and eight per stop. Hold this whole charge until
return. Total over the pin is 1,139,948,568 bytes. Test every full
rotation against 20 MiB (20,971,520 bytes), the i9's nominal L3 from
the 7 December `oracle-crossing-timeline/run-20261207T090829Z.tar.gz`
at 944e912a2c9e17a8607faccdd9959d0f0e1b30a0.

| Cell | Groups per rotation | Median B | Maximum B | Over 20 MiB |
|---|---:|---:|---:|---:|
| P | 18 | 21,912,207 | 23,162,646 | **915/916** |
| C | 18 | 11,119,392 | 18,215,768 | 0/1,707 |
| F | 10 | 12,169,232 | 13,055,619 | 0/924 |
| S | 14 | 15,916,422 | 18,215,697 | 0/920 |

Output alone crosses in zero windows. This agrees with the
[independent output control](../loan-return/README.md). Counting the
entire source pool, a 96-byte header per block and peak output with
32-byte guard preserves the separation. Reservation capacity actually
falls from 32.40 MB in C to 31.50 MB in P. These rotations describe
logical exposure. The program can be discarded earlier, other data also
competes for space and the workers need not all be ahead at once. The
data cannot identify a cache threshold or explain the wall difference
causally. The 916 overlapping windows are a census, not independent
timing samples.

### Can we buy that budget with group boundaries?

[Yes](cuts.py). At nine workers, permit nonempty groups of at most
1,350,000 pre-RLE1 bytes. For any endpoint i let E(i), F(i) be the
furthest exclusive block endpoints reachable from i under the single
group cap and rotation budget, respectively. Both are monotone. With
q = 18 and b[t] = 0 for t ≤ 0, at step t take the largest b[t] allowed by

- b[t] ≤ E(b[t−1])
- b[t] ≤ F(b[t+r−q]) − r for 0 ≤ r < q whenever F(b[t+r−q]) < N.

For the second bound the rotation starting there cannot finish the
stream, so there must be space for at least r more nonempty groups.
If it can finish, the tail may be shorter. Every feasible partition
obeys these bounds. By monotonicity the greedy endpoints dominate its
endpoints by induction. The r = 0 test enforces each actual rotation.
If the next cut cannot advance, old rotation constraints already left
room for one more block at the preceding step. Either that block alone
exceeds the group cap or the new constraint cannot fit the next q blocks
and cannot finish the stream. Those consecutive blocks must lie in at
most q groups under any partition. Thus failure certifies impossibility.
Otherwise the first finish minimises group count.

At 20 MiB the minimum is **1,011** groups, preserving 713 of P's 791
saved handoffs. Keeping the synthesis inquiry's code-end mask
(46,818,736 bytes with per-block rounding) raises it to 1,067. Keeping
the bit payload as well raises it to 1,108. The 18 blocks starting at
zero-based 375 alone exclude the mask at 18 MiB and both streams at
19 MiB. The best program-only partition changes the largest worker's
volume from 1.013 to 1.081 times the mean. This is a poor matched test
of traffic. [10,288 small instances](test_cuts.py) checked the greedy
answer against exhaustive partitions.

### Can we leave workers and groups alone?

[Fixed groups](permissions.py). Keep P's assignment. Flag i allows group
i+w to start before i returns. At cut j the maximum possible load is the
sum of groups j through j+w−1 plus group i+w for each flagged i in that
range, truncating at the end. Each worker can reach this bound with
the reader stalled. A backwards dynamic program keeps the next w−1
flags, tries the current bit and enforces that cut. Earlier cuts cannot
see the remaining suffix, so retain only the greatest count and then
the lexicographically greatest vector for each state. Check every cut
and compare with [exhaustive search](test_permissions.py) on 600 cases.

At 20 MiB **787/924** permissions survive, above the 75% target. Rotate
each worker's decisions left by half its length rounded down. Same
number and cyclic gaps per worker. Only **86/916** full windows now
exceed the budget, 9.39% against a required 10%. **The matched contrast
missed.** Neither a different budget nor adding masks rescues this test.
No reason here to request a timing run.

## How soon could a loan be sized?

Let n be the pre-RLE1 length. Take a genuine forward cyclic BWT with
multiplicity, its last column L and the primary row. Let C[a] count
letters less than a. For half-open prefixes define

```text
f_a(s) = C[a] + rank_a(L[0:s])
H[y]   = sum_a (f_a^4(C[y+1]) - f_a^4(C[y]))
Q      = sum_y H[y]
G      = sum_y max(y-1, 0) H[y]
```

Powers denote composition. Prefixing a maps interval endpoints by f_a.
Thus H counts cyclic starts of aaaa followed by y. Equal rotations have
the same predecessor letter, so ties preserve these counts. Split the
alphabet interval in half recursively, ignoring empty subintervals.
Every consumed count y replaces one byte by y copies. Therefore
**n − H[0] ≤ final length ≤ n + G** and even the largest intermediate
resize request is at most n + G + 32. The upper bound ignores every
shrink and allows every possible growth, including false candidates.

### When can we know the exact signed correction?

[Executable sufficient condition](extent.rs). For n < 4 return n.
Otherwise exclude two hazards.

1. Two cyclic starts at distance 1, 2 or 3 imply aaaaa. Distance 4
   implies aaaabbbb. The former appears in the observed extensions.
   For the latter, apply f_a four times to both endpoints of I(bbbb)
   for each observed follower pair (a,b) and require an empty result.
2. A cyclic candidate in the last four starts crosses the finite seam
   or lacks its count. Take four LF steps backwards from primary,
   testing each resulting row for membership in I(aaaa), where a
   is the preceding letter just read from L.

If both hazards are absent, every candidate has its follower and
cannot be skipped by an earlier five-byte consumption. In increasing
start order each must be accepted. The answer is **n − H[0] + G**.
Abstain on hazards. This is a trusted-input statement, with no BWT
validation or arbitrary malformed-stream guarantee.

One copy had 12,030 candidates, 10,752 zeros and 4,446 bytes of positive
correction. The one extra candidate came from the one-byte block 74.
All **431/431** sizes certified, summing to **209,700,196** bytes.
45 blocks finished above n, 59 needed a transient resize above n + 32.
The 195,760 histogram rank probes and 940 additional probes used
binary searches in a simple index of 15,148,086 runs over the copy
(maximum 179,972 runs in a block, three u32 fields each). Index creation,
rank access, and having L ready are real work. The prototype also checks
every histogram against a separate ordered lap. The short-word test
covers 95,570 cases across two alphabets including periodic words.
86,868 certificates agreed with scanning, including 3,315 changed sizes.
All 1,526 missing-count cases were refused.

### Does knowing the exact sites change admission?

[Compare](reserve.py) full-pool charges including the 96-byte header,
classified commands, stops and each block's peak with guard. Grant the
unclassified pool and command lengths, which can themselves depend on
order. Each candidate can add at most one four-byte operation and one
eight-byte stop. Reserve 12Q extra bytes plus n + 32 and either 254Q or G
for growth. Check coverage block by block. Solve again on P's fixed groups.

| Charge | Extra B over four copies | Permissions at 20 MiB | 19 MiB | 18 MiB |
|---|---:|---:|---:|---:|
| Classified and peak known | 0 | 787 | 695 | 605 |
| Count only | 12,250,092 | 773 | 684 | 595 |
| Weighted followers | **45,396** | **787** | **695** | **605** |

All three weighted counts meet the frozen 99% test. Count alone misses
all three. Equal optima need not choose the same groups. The offline
schedule grants the whole input. No time saving follows. This isolates
the price of uncertainty about counts **for admission** from the price
of finding and consuming them. Exact block sizes can settle block bases
by a prefix sum while the placement of strings within blocks stays open.

## Reproduce locally

From the repository root with pinned `corpora/wikidata.bz2`, cached locked
Cargo dependencies, Rust and Python 3.11 or later, run
`bash research/composition-probes/loan-residency/check.sh`.
[Build](build.py) verifies driver and corpus hashes and writes a private
reader under `target/`. The [driver](driver.rs) preserves the two loans,
adds optional per-worker return gates, and checks all bytes against
Python bz2, individual and combined CRCs and the ordered fold. Compare
the [10 cut runs](replay.txt), [18 permission runs](permissions-replay.txt)
and [9 reservation runs](reserve-replay.txt). All 37 give
838,800,784 bytes and fold 2207528678264994632. No production files or
workstation procedures change.
