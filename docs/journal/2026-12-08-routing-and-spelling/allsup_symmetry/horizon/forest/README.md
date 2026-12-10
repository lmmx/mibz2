# T122 on the two fixed delimiter forests

**Both are building blocks under the one-event-per-L-run screen.** This is a lower tally of dependent transitions in these implementations. It measures aggregate work over many chains. It gives neither the longest chain nor a prediction of elapsed time or cache misses.

The denominator is 15,141,602 maximal runs of L in 233 blocks. Use these raw runs even when splitting one at the delimiter interval. The replay first emits all of the original forest CSV byte for byte, including the decoded-output and CRC checks. Use the `After` reader, whose two seam fragments leave m−1 ordinary edge reads.

## What counts

* Give the entire forest formation away. It visits 15,141,614 colon pieces or 15,141,602 comma pieces. This is work, but charging each as a chain event would conflate scans with pointer following.
* Each nonterminal route segment computes a child interval start `x' = x + j.delta`. That value selects the rank bucket and hence the first jump of the next DFS call. Count **one** transition only when that first jump is itself nonterminal and sends the path onward. Exclude the known initial interval, the terminal first jumps and all later entries reached by incrementing an index. The bucket and jump cost one event together. Distinct calls may reuse a descriptor.
* Count one link between consecutive ordinary reader loads. Subtract the known first address in each block. This leaves m−2 links. Ignore the two seam fragments, quartet guard, dictionary, output and CRC.
* For Open, count one event per elimination step plus one per retained visit to reproduce the existing sweep. LIMIT 0 counts only eliminations, excluding its emission stack. These reference tallies follow the sweep convention, with no first-address discount. Applying the forest's extra discounts only favours the candidate.

| Corpus totals | Colon | Comma |
|---|---:|---:|
| All route segments | 8,853,721 | 14,653,064 |
| Later entries of a sequential scan | 1,645,052 | 1,522,150 |
| Initial intervals | 233 | 233 |
| First jumps at translated starts | 7,208,436 | 13,130,681 |
| Of those, terminal | 1,449,908 | 1,504,696 |
| Of those, continuing | 5,758,528 | 11,625,985 |
| Reader links | 10,152,230 | 7,086,565 |
| Continuing + reader links | 15,910,758 | 18,712,550 |
| Events per run | 1.050798 | 1.235837 |

The longest route DFS reaches 476 levels for colon and 236 for comma. Many starts can proceed independently. The totals above should never be treated as a single serial dependence path. The reader follows a single chain per block. The test concerns only the given traversal and cuts. Changing how continuations are computed could change the tally.

Even choosing the smaller tally separately for every block for free gives 15,907,300 events, or 1.050569 per run. As a cross-check with no new counters, every first terminal is a terminal. Subtract *all* terminal spans from the translated starts, floor at zero per block, then add reader links. The old CSV alone gives the weaker 1.037894 and 1.234669. Including terminal first jumps would instead give 1.146554 and 1.335212.

## Replay

Run from the repository root. Set `d` to this audit directory, `windows` to the directory holding the twelve original windows and `closed` to the path of `closed_open.cpp` used by the limit sweep. The Python script checks the window hashes and adds counters to transient compiler input. It does not edit either source. Use Python with assertions enabled and a C++17 compiler.

```sh
set -eu
s="$(mktemp -d)"
python3 "$d/audit.py" "$windows" "$closed" > "$s/audit.csv"
cmp "$d/audit.csv" "$s/audit.csv"
python3 "$d/totals.py" < "$s/audit.csv" > "$s/totals.csv"
cmp "$d/totals.csv" "$s/totals.csv"
```

For the revised work and depth comparison, see [the compact constructor and two-ended output](ENDS.md). The one-number screen above cannot decide elapsed time.
