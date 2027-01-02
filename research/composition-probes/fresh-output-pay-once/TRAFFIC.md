# What the memory-traffic run says

`bench-ten-worker-memory-traffic-i9` (#4104), i9-10900K, 26 December, bundle `ten-worker-memory-traffic/run-20261226T191212Z`, sha256
`0e7f4aaf…ec20`. Base is `a60552acc`, whose direct route is this campaign's pin. Script `model/score_traffic.py`, output `data/traffic-score.txt`.
#4104's own verdict is its author's: its scorer prints `STOP`, and `OWNER` for shipping.

## Scores

| | predicted | read | |
|---|---|--:|---|
| R1, S1 reads, base x4, ten threads | 0.93 to 1.45; 1.05 to 1.65 GB | 1.414 | in both |
| R2, S2 writes | 1.45 to 1.95; 1.60 to 2.10 GB | 1.840 | in both |
| R3, S3 both | 2.4 to 3.3; 2.7 to 3.7 GB | 3.254 | in both |
| R4, R5 eight threads | void | 2.307 / 2.240 GB, the streaming route | not a test |
| **S4** A2 less base, reads | within 0.08 GB of 0 | **+0.172 [0.154, 0.190]** | **missed** |

- **The levels stand.** The refetching is there, about 18,400 to 19,200 scratch lines a block, and no price is withdrawn under the rule set before the run.
- **They favour the replay in which pools save least.** Random victims said 1.52 GB, LRU 1.28, QLRU 1.14. Correcting all three for the
  fill below gives 1.39, 1.15 and 1.01 against 1.41 read. So read the stage pools' random row, 2,822 to 3,488 lines a block, first.
- **The miss matters more than the hits.** The pools' claim is a difference between two builds, and this was the one difference tested.

## Why A2 reads more: a large fill takes a line without reading it

A2 stops zeroing 133.65 MB of page tape that the chase then overwrites. The campaign's replay treats that fill as ordinary stores, which read each line first. The i9's counts say it probably does not:

| A2 less base, x4 | six pairs, 95% | |
|---|--:|---|
| lines no longer zeroed | 2.09 M | #4104's census |
| L2 misses for ownership | -2.09 M [-2.33, -1.86] | the fill had asked for each line once |
| last-level misses | +2.66 M [2.32, 3.01] | |
| lines read at the controller, 24 pairs | +2.69 M [2.41, 2.97] | the chase's own first stores now read them |
| cycles stalled on memory | +58 M [32, 84] | 22 a line [12, 32] |
| instructions | -9 M | |
| wall, 96 pairs | **+0.56 ms [0.24, 0.88]**; other layout +0.54 [0.13, 0.95] | |

If the fill read its lines, removing it would leave reads unchanged. glibc sends a fill of 2 KiB or more to `rep stosb` on this processor, and that
instruction can take ownership of a whole line without its contents. The kernel's page clear was known to do this (1.05 KiB read a 4 KiB page). **For ordinary
memory in user mode it was an open premise**: ClaimDead (`paid-inversion-climb`, handoff H1) was stopped 24 December partly for want of it.

**This is an inference, about nine in ten, not a direct reading.** Wave 4 attacked it (`waves/wave-4.json`). Modelled as ordinary stores, the fill's removal changes reads by
-28 to +9 MB in the replay, against +172 on the i9; modelled as taking lines unread, by +61 to +102, and +97 on a longer run. What that leaves open:

- **It cannot explain all of it.** 16.9% of the tape is never stored by the chase, so at most 111 MB of the 172 can come from the fill. The rest, about 0.95 M lines
  [0.67, 1.23], has no known cause. A2 also gives the tape its own allocation and copies small blocks out. Part of the time lost may be theirs.
- **The last-level-miss row is no support.** This processor counts a line taken unread as a miss too, in the first-touch rows.
- glibc 2.39 uses `rep stosb` only strictly above 2,048 bytes, and the bundle does not record the i9's glibc.
- A clean test exists: the unchanged binary with `GLIBC_TUNABLES=glibc.cpu.x86_rep_stosb_threshold` set very high.

A separate tape had also read slower on a cloud VM, 1.014 (`chunk-congruent-placement`), and a separate flat tape raised traffic by 19% on an older decoder
(`dead-ends.tsv`, compact-flat production port): the same direction, neither a measurement of A2.

## What a line and a fill cost, on the i9

All from A2 less base, so for lines stored in the chase's scattered order. Lines written in sequence are still unpriced and should cost less.

| | cycles | from |
|---|--:|---|
| a dead line in memory rather than in L3 | about 20 to 24, 10 to 33 | load stalls, per extra line read: 22 [12, 32]. It is a difference, so **no L3 hit is to be subtracted again** |
| filling one line | 15 [11, 19], about 12 after the faults A2 saves | cycles outside memory stalls; six pairs, and assumes nothing else changed |
| the fill, net, per line filled | 13 [6, 21] | wall, 96 pairs, all of A2's changes credited to it |

The stall is on loads. Stalls on a full store buffer *fell* by 23 M cycles. Over all 240 x4 pairs, a pooling nobody registered, A2 is slower by 0.59 ms [0.36, 0.82].

## What follows

- **Claiming more dead scratch this way is closed** (`claim/README.md`): the fill costs as much as the reads it saves.
- **Today's fill should stay.** Any change that gives the tape its own buffer and drops the fill repeats A2. The stage pools keep it. **Corrected 27 December: this is wrong.** Two changes that drop more fill than A2 ran on the i9 and both were faster, one of them while reading more (`i9-frame-pool/`). A2's own loss is unexplained.
