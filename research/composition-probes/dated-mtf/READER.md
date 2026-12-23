# Complete reader comparison

Held-out move-to-front plus RLE2 stage, [split.rs](split.rs) frozen at
ab466814429387e501ae7802f442d758f9ad4a51. All 28,400,083 random and
34,800,079 records bytes and frequencies matched both controls. Fifteen
paired thread CPU ratios versus #3505 gave 0.790 [0.739,0.844] and
0.894 [0.828,0.965]. This qualified the public path below.

Freeze six locked readers before measuring. The [builder](build.py)
checks the source trees are identical and stages them below target.
Apply the unchanged #3505 content gate only at its existing AVX2 site.
For the new select also require BMI2. On failure the exact default
path remains. The two-column grid crosses stock, recency (#3505) and
dates (this branch) with the ordinary LF and distance (#3509) walks.
Each has its own default profile ab executable and private scratch.
Reuse existing locked artifacts only with identical sources, default
profile, compiler, flags, features and host. Record the binary hashes.

Call ab child mibz2 as a fresh process. Core 2 at one thread and
CPUs 0–3 at four. No other compute experiment on this VM. Time
everything from the real compressed input to the normal streaming
consumer, final hash, errors and process accounting as in #3505.
Use a small forking shell to avoid inheriting Python's peak RSS.
First check all inputs by digest. Check every executable and width
against the full lbzip2 SHA-256 and the streaming hash and length for
each fixture. Measure the normal non-SHA consumer. Every timed child
must match the same length and streaming hash and exit successfully.

Use one warm observation then 24 paired rounds. Interleave eight
input and width cases in fresh random order. Each six-round group
per case uses a permuted balanced Latin square, each executable once
per position and before each other executable once. No sample removal,
no timing retries. Report wall, CPU, peak RSS and time to last byte,
with paired log-t 95% intervals. Display individual intervals as local
screens with no familywise or physical i9 claim.

Predict both dense 1T wall estimates below recency and both 1T
wall upper bounds below stock. The distance walk may reduce peak
memory more reliably than time. The main test is dates / recency.
Require for a transfer lead on this VM a 1T dense wall interval below
one versus recency on at least one dense input, a favourable point
on the other and both dense 1T wall intervals below stock. No
clear wall loss on any case versus either reference. Flag median
RSS or CPU increases above 10%. Test dates-lf separately against
recency-lf and stock under the same rule. Also disclose both LF
effects conditional on MTF and the direct comparison to #3505.
Keep the easiest successful representation unless the additional LF
step gives demonstrable incremental benefit. No rule here admits a
production change.
