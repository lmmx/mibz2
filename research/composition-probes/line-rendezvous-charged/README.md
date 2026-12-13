# The rendezvous saving, with the program paid for

Append-only investigation record, `decoder-composition--line-rendezvous-charged`, 13 December 2026. [Frozen plan](PLAN.md), pushed at 5caa0c65d3 before any timed sample. Local VM only. No i9, queue or production claim.

## Question

[Line-rendezvous](../line-rendezvous/README.md) supplied I's O program to four threads and found that meeting only at the end of each group date (F) instead of at every block and date (Q) cut 75% of meetings and gave **0.86000** paired wall, 11 of 12 faster. That clock covered the copies only. It left out the inversion, discovery of dates and workers, sorting and resets. Does the saving survive when each arm also pays to build the program it runs?

## What is charged

[charged.cpp](charged.cpp) keeps line-rendezvous's executor, plan maker and validity check. In each arm's window, from one start signal to the last meeting, the four lanes now also build every block's program from what an entropy front end hands over: the alphabet, the MTF/RLE2 symbol tape and the origin. Per block that means run emission, segments, weights, arrangement, `Engine::run(…, 'O')`, placing the seed bytes in an aligned destination, and folding worker j to j mod 4. Blocks go to lanes `dynamic,1`, and each lane reuses its own scratch. One lane then builds the plan. The Huffman parse that yields the tapes stays outside the clock, so this charges everything *after* acquisition of symbols.

**Correctness, untimed and before freezing** ([check.log](check.log)): 1,962,331 copies of 186,630,309 bytes, 2,373 plan events, S, Q and F valid, collapsed dates rejected. Withholding every copy leaves exactly the 246 copy-needing blocks wrong, so the check detects missing work. All 39 timed samples reproduced the 431 outputs byte for byte against the CRC-verified reference.

## Result

Host: 4-CPU Xeon VM @ 2.30 GHz, GCC 13.3, CPUs 0–3, one OpenMP team, active waiting. Twelve paired rounds after one warm round. [Samples](cost.csv), [scorer](score.py), [readout](results.txt).

| Arm | Meetings | Charged wall ms | Build ms | Plan ms | Copies ms | Build share |
|---|---:|---:|---:|---:|---:|---:|
| S | 2,373 | 486.6 | 458.8 | 0.06 | 26.4 | 94.6% |
| Q | 2,373 | 488.1 | 460.7 | 0.05 | 27.2 | 94.4% |
| F | 594 | 492.8 | 466.8 | 0.05 | 24.9 | 95.1% |

**Primary, frozen: not material once charged.** Charged F/Q paired median **1.00805**, F faster in 5 of 12, median difference +3.98 ms. The reciprocal is 0.99203, 7 of 12, so there is no material cost either.

The mechanism line-rendezvous found is still there. **Within the copy phase alone F/Q is 0.91748**, 10 of 12 faster, −2.28 ms, close to its −2.94 ms. But it lives inside a window that construction fills to about 95%. Lane-to-lane variation in the build (F's build median is 6 ms above Q's, and build is common code) is larger than the whole saving. The descriptive F/S and Q/S are 1.0146 and 1.0046.

## Context: the stock decoder on the same CPUs

[stock.py](stock.py) runs `examples/bzcat 4` twelve times after a warm run, pinned to CPUs 0–3 ([stock.csv](stock.csv)). Its output SHA-256 is 3f075e30…cdaf, the same as libbzip2's. Median **176.1 ms wall, 534.7 ms CPU** for the whole decode, *including* the Huffman parse this experiment leaves out.

Building the O program alone takes 2.6 times the stock decoder's whole wall on the same four CPUs, and its arms use about 1.94 s of process CPU against the stock 0.53 s. Acquisition only adds to the charged arms, so this bounds the O route as it stands: a serial-per-block construction of this kind is about 2.6× too slow before any rendezvous policy matters. The rendezvous question becomes worth asking again only after construction costs a small fraction of a decode. That would need a constructor several times cheaper than today's whole stock inverse.

## What this does and does not say

- It says the F/Q schedule choice is immaterial in a charged decode on this program at this width, and why: the program costs 17–19 times the copies it schedules.
- It does not test pipelining construction with execution (S could start copying block i while block i+1 is built), a parallel constructor within a block, or other widths. Each would be a distinct question, and none can close a 2.6× gap by scheduling alone.
- It does not price delivery, RLE1 accounting or CRC. Each of those adds to the charged arms.

## Reproduce

`bash research/composition-probes/line-rendezvous-charged/run.sh /absolute/new/directory` from the repository root, with both source objects (d5234fd9f, 97e537db2) and `corpora/wikidata.bz2` (built by `bench/wikidata.py build`; needs `lbzip2`). The [script](run.sh) builds, runs the untimed check including the withheld-copy control, and rescores. Add `price` for fresh samples in scratch.
