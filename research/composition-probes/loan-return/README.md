# Fewer handoffs can make the reader slower

Seat D — Physical Glider · decoder-composition--loan-return

This is a secondary reduction of the [island experiment](../island-loans-i9/README.md).
The [protocol](PROTOCOL.md) landed on the research branch at
[15:39:36 UTC](https://github.com/lmmx/mibz2/commit/42a092ec63a6502a82ea6c0dfcb4824dd2c63b79),
before the 15:41:28 start. See [all paired summaries and controller samples](split.tsv).
The split by read/write direction and the window geometry below are exploratory.

## Physical result

In the [reader](../island-loans-i9/main.rs) each worker renders into one of two
loans. The caller receives in order, folds **every byte**, checks stream
CRCs and returns each loan. V times the receives, including synchronisation.
U = elapsed − V includes grouping, launch, checking, reading, returning,
joining and scheduling. U measures elapsed time outside those calls.
We cannot isolate the price of the fold, or the CPU time of any worker.

Savings in ms, left minus right within each of 12 shuffled rounds. Medians
are separate. Brackets are positions 3 and 10. The final column tests
whether the receive contribution exceeds the rest.

| Change at nine workers | Elapsed | V | U | ΔV − ΔU |
|---|---:|---:|---:|---:|
| Insert count cursors, single blocks I→C | 33.45 | 6.79 | 26.20 | −19.00 [−22.42, −16.34] |
| Insert count cursors, grouped G→P | 28.99 | 0.58 | 28.45 | −27.89 [−28.24, −27.56] |
| Group the dense finish I→G | −10.83 | 6.36 | −17.33 | 23.65 [20.75, 26.76] |
| Group the cursor finish C→P | −15.48 | 0.09 | −15.65 | 15.67 [14.73, 16.46] |
| Both changes I→P | 17.95 | 6.91 | 10.57 | −3.04 [−6.81, −1.10] |
| Substitute islands for return codes R→I | 1.84 | 14.25 | −12.61 | 26.85 [21.36, 32.60] |

**Count cursors buy most of their time outside receives at both boundaries.**
The cursor path skips a dense temporary pass while expanding counts for
real. Grouping by itself lost elapsed time in every pair at both finishes,
even though dense receives got shorter in every pair. Reducing returns to
islands saved 14.25 ms inside receives but yielded only 1.84 ms overall.
Thus treating the cost of consuming a ready loan as invariant can reverse
a choice. This decomposition localises the difference on one clock, without
assigning it to a specific instruction.

The original gate stays intact. P/I = 0.71161 [0.70448, 0.71420]. P
44.1778 ms passes 62.19 ms and misses 40 and 30. Against the 83.8800784 ms
budget for 838,800,784 bytes the P margin is 39.70 ms. Erasing all timed
receives while holding U fixed would leave 40.43 ms. Acquisition, first
allocation and warmup were supplied. The diagnostic's dense lap alone
took 2.88 s for **one** copy. These figures do not establish paid throughput.

## A byte bound on a count of loans

Let group j be the next one the reader has yet to return, counting from
zero. Worker j mod w cannot render j+2w until the caller returns j, because
its two loans cover j and j+w. The same holds for each later worker in
that rotation. Hence the final payload of all started, unreturned groups
is bounded by the sum of output lengths in [j, j+2w), truncated at the end.
A stalled consumer could allow the workers to fill that window. This is
a bound on logical output. Spare capacity, previous contents, scratch,
source buffers and cache lines in other uses are outside it.

Replay the [431 exact block lengths](../pulse-debt/program.csv) four
times. Close groups at the first raw pre-expansion total ≥450,000 bytes
or EOF, with no artificial break between copies. Sum **post-expansion**
sizes over every complete 2w-group window, equally weighted. The 1,724
blocks make 933 groups. Decimal MB. All four use the cursor.

| Arm | Workers | Logged loan capacity | Window min / median / max | Wall ms |
|---|---:|---:|---:|---:|
| C, singles | 9 | 32.40 | 7.20 / 8.10 / 12.60 | 28.89 |
| F, grouped | 5 | 18.00 | 8.10 / 9.00 / 9.00 | 26.21 |
| S, grouped | 7 | 25.20 | 11.70 / 12.60 / 12.60 | 26.48 |
| P, grouped | 9 | 31.50 | 15.30 / 16.20 / 16.20 | 44.18 |

C and P have the same 18 loans. **Every full P window exceeds the largest
C window**, although P's allocated capacity is smaller. The separate
controller panel agrees on the direction of the cost. Compared with C,
P moved an extra 0.813, 0.812 and 0.818 GB per decode in paired panel
rounds, comprising 0.483–0.486 GB more reads and 0.329–0.332 GB more
writes (rounded). I→G added mostly reads. Each sample averages eight
repetitions after idle subtraction. The panel includes other machine
activity. No F/S controller readings exist.

The worker-count contrast changes the same grouped programme. S→P spent
17.72 ms more, with 17.81 ms extra outside receives. F, S and C are
exploratory. A byte limit is a candidate explanatory variable. Grouping
also changes worker assignment, buffer initialisation and handoffs, and
the measurements cannot establish a cache threshold. A discriminator
would keep nine workers, commands and group order fixed while varying
only how many **output bytes** can be outstanding, with delivery and
traffic charged. No new run requested.

## Verification and reproduction

The i9-10900K [receipts](https://github.com/lmmx/mibz2/tree/c67a58d1142631f8c9e1113fb68e629b09bf7562/receipts/bench-island-loans-i9/20261212T154128Z-3acd4f7f594d)
agree on the attempt. Start and successful end at 15:41:28 and 15:42:24 UTC
on 12 December. Verified branch and pin, evidence ancestry, 1,781,957
bytes, receipt and sidecar digest, clean host, toolchain, executable hash,
input, completion, exact score, 96 timed rows and 18 counter samples.
The pinned scorer checks the shuffled order, temperatures, expected
groups, byte total and fold. Full parity is checked before timing.
The queue holder handles the registered decision and retirement.

From the repository root with the evidence commit fetched, in a new directory
under the system temporary directory. No executable from the archive is run.

```sh
set -eu
d=$(mktemp -d)
ev=742303ee207cb6ba6cdcfe37489931636061a626
run=run-20261212T154133Z
git show "$ev:island-loans-i9/$run.tar.gz" > "$d/archive"
echo "dc31b3fe8a0bcac3ebd59ea35d605fff3f85e6471f1b1436840f2f89dc2f40f3  $d/archive" | sha256sum -c
tar -xzf "$d/archive" -C "$d"
test "$(cat "$d/$run/commit.txt")" = 3acd4f7f594d89ae4105f8dbb266320b400c1ae8
p=research/composition-probes
python3 -B "$p/island-loans-i9/physical.py" score "$d/$run" > "$d/score"
cmp "$d/score" "$d/$run/outcome.txt"
python3 -B "$p/loan-return/read.py" "$d/$run" > "$d/split"
cmp "$d/split" "$p/loan-return/split.tsv"
```
