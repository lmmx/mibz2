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

A2 stops zeroing 133.65 MB of page tape that the chase then overwrites. The campaign's replay treats that fill as ordinary stores, which read each line first. The i9 says it does not:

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

What is left over: 0.6 M more lines are read than were zeroed, 0.3 to 0.9. A2 also gives the tape an allocation of its own and copies small blocks.
Those are confounds, and part of the 0.56 ms may be theirs. A separate tape had also read slower on a cloud VM, 1.014 [1.002, 1.026] (`chunk-congruent-placement`): the same sign, not evidence here.

## The first i9 price of a line

- Zeroing 2.09 M dead lines in one sweep before the chase is worth 0.24 to 0.88 ms **after paying for the sweep**: 6 to 21 core cycles a line, centre 13.
- A dead line that must be read costs 12 to 32 cycles of stall, centre 22. That replaces 17 to 32 (assumed) and the 3 to 13 of older records, for
  lines first stored in an order the prefetcher does not follow. For lines written in sequence it is still unknown.
