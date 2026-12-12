# Crossing the interpretation with the public reader

12 December 2026. [Plan](PLAN.md) · [Archive transform](patch.py)
· [Decoder control](../replication/README.md) · [Width law](../widths/README.md)

**Some wall benefit over stock in this configuration, no convincing
increment over the tour from the new algebra.** These are full
decoders on the pinned workload on a four-CPU quota Xeon VM. The
question of physical size on the i9 remains open.

## Whole decoder comparison

Use the independent inverse-design researcher's [actual real-reader
driver](https://github.com/lmmx/mibz2/blob/a93a3c257086fa3bbe7f82fa9e6fbbc6900f543c/research/composition-probes/sentinel-tour-paid/driver.rs)
unchanged, with that experiment's code-generation flags, rustc 1.99.1
and fat LTO. The src trees match. In this experiment the five variants
are separate executables, each running as the driver's S mode. There
is no paired-binary control. This is a different build and consumer
from the [pool cross](../replication/COMBINATION.md). Neither the
effects of changes in code layout nor the thread schedule are isolated.

The four experimental variants all use the actual segmented tour
and single-pass direct writer of the first investigation in the
[pool adapter](../replication/adapt.py). Flat interprets contacts
on the immutable tape and carries the last byte separately for a long
word. Edit uses the early diagonal substitutions on the original
dictionary. Joined couples the two. To give the seam search a
contiguous spelling it allocates an extra two bytes when forming
each product of 16 or more bytes. One position holds the terminal,
one records whether the former has been taken. The first seal is
free. A request for an incompatible terminal receives a new copy.
The later order and write see ordinary final words. The guarded
kernel can refuse, replaying on the preserved runs. The test covers
this particular driver. No API or production source was changed.

[Untimed checks](check.csv) validate all 838,800,784 bytes in every
release build on all three routes against libbzip2. 1,724 blocks.
The additional diagnostic builds observe 932 marked cycles and
106,270,324 visits in **every** new variant on each route. All
edited routes take 932 seam compilations. All flat routes take 932
new inductions with no capacity failure. The reader driver folds
all bytes in order, summing final tail bytes individually, unlike
the padded tail in the old harness. Expected sum 2207528678264994632.
The public parallel path also checks combined CRCs. The seq driver
uses Scanner and decode_block with block CRCs, as in the original.

[All observations](times.csv). [Balanced schedule](run.py).
Ten rounds per route, each arm twice in each position and twice
after each different arm within rounds. A fresh process warms once
on the four copies before timing them. w3 forces three lazy workers,
window 12. d10 calls the public ten-thread constructor. On this VM
it reported ten lazy workers, window 40. d10 is oversubscribed.
seq runs a serial scanner with no worker handoff. The old pool used
neither this build nor this driver.

| Route | Stock ms | Tour ms | Flat ms | Edit ms | Joined ms |
|---|---:|---:|---:|---:|---:|
| w3 | 705.26 | 590.09 | 629.35 | 588.78 | 616.97 |
| seq | 1827.16 | 1631.65 | 1595.68 | 1763.87 | 1640.16 |
| d10 | 648.71 | 614.55 | 612.81 | 625.08 | 591.22 |

[Paired medians](summary.txt). These differ from quotients of
the median times above. Parentheses give wins vs tour out of ten.

| Route | Tour / stock | Flat / stock | Edit / stock | Joined / stock | Flat / tour | Edit / tour | Joined / tour |
|---|---:|---:|---:|---:|---:|---:|---:|
| w3 | .9075 | .8795 | .8619 | .9075 | 1.0075 (4) | .9614 (6) | 1.0126 (5) |
| seq | .8870 | .8604 | .9255 | .9082 | .9818 (6) | 1.0576 (1) | 1.0115 (3) |
| d10 | .9491 | .9400 | .9562 | .9303 | .9964 (5) | 1.0015 (5) | .9610 (7) |

w3 ranges vs tour for Flat, Edit and Joined were respectively
0.820–1.175, 0.777–1.263 and 0.796–1.187. No variant reached the
full screen vs both baselines. For whole process peak resident
size, paired medians of the four experiments vs stock are 1.056,
1.069, 1.058 and 1.085 at w3, 1.090, 1.123, 1.109 and 1.138
at d10. This includes input. Diagnostic capacities vary separately.

The serial direction of the tour benefit is clearer here, 10/10
wins, with substantial interference on individual comparisons.
The [other independent implementation](https://github.com/lmmx/mibz2/blob/a93a3c257086fa3bbe7f82fa9e6fbbc6900f543c/research/composition-probes/sentinel-tour-paid/ONE.md)
saw a smaller or unresolved parallel effect. This experiment does
not turn that effect into a guarantee. Across both builds there is
still a decision for every retained rank in the final spelling.
A new experiment asks whether the reader can operate on a fixed
grid that requires no such decision.

## Recheck

Use rustc 1.99.1 and absolute paths for a scratch directory w and
[fixture directory](../diagonal/replay.sh) data including gold. Run
here. The script uses the existing two pinned commits, checking
src identity against the earlier archive. It leaves the diagnostic
variants solely in w.

~~~sh
bash build.sh "$w"
python3 run.py "$w" "$data"
python3 score.py times.csv
~~~
