# Does the earlier diagonal substitution survive the faster writer?

A second four-arm comparison, after [the tour replication](README.md).
The generic builds now cross writer choice with [the ordered-word
substitution](../diagonal/SEAMS.md). No reads from prebuilt tables. In
the substituted arms the kernel is called through the earlier separate
thread-local guard, ordinary paid replay on refusal. This is the effect
of this whole change of implementation. In particular it includes a
change of entry point and code layout. We cannot identify the isolated
value of knowing RLE1 edits in advance from this table.

[Raw x4](combinations.csv), [ratios](interaction.txt), [CPU and
medians](combinations.txt). Same VM and balancing as the replication.
Use a,b,c,d for Open, seam edits, tour, both. Report medians of
paired ratios. The last column is a descriptive check on whether the
two changes multiply. Small departures from one are unresolved here.

| Workers | Open ms | Both ms | b/a | c/a | d/a | d/c | d/b | ad/(bc) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | 851.75 | 761.81 | .9587 | .9365 | .8930 | .9639 | .9406 | 1.0042 |
| 1 | 1933.45 | 1702.40 | .9521 | .9392 | .8855 | .9554 | .9235 | 1.0114 |
| 9 | 762.81 | 701.33 | .9714 | .9536 | .9148 | .9715 | .9318 | .9798 |

At three workers the combined arm wins 16/16 over stock and 15/16
over each single change. Median d/a for CPU time including setup
is 0.8964. There is a new reason to price a common evaluator with
final payloads. Both consumer changes retain exactly 26,567,581
visits per copy in the 233 large blocks. An apparent 10.7% joint
VM gain still leaves the larger question of eliminating much of that
work. The earlier seam-only comparison was inconclusive. Layout,
interference and architecture remain live concerns. No inference
of a target time for the i9.

[Admissions](edit.csv), [exact byte and boundary checks](edit-cert.txt)
and [altered inputs](edit-altered.txt) complement the individual
certificates. Recheck after building the original generic Open and tour
in w. Set s to a second absolute scratch directory.

~~~sh
bash ../diagonal/grammar.sh "$s" seams
bash finish.sh "$w" "$data" "$s"
python3 interaction.py combinations.csv
~~~
