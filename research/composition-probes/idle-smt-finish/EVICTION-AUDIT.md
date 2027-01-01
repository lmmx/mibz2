# Audit: evicting finished output from the shared cache

**Result (section 5): not excluded by traffic, no price obtained, and the STOP stands.**

Written on 26 December 2026, before #4104's memory-controller run returned any figure. The reading rule in
section 4 is frozen here so that the figure cannot choose it.

## 1. It is the mechanism #3936 stopped

Two of the swarm's branches propose `clflushopt` over each 32 KiB output tile once its CRC is taken:
`C2` (`research/ten-worker-l3-residency`, 68dcc974) and `F1` (`research/direct-multicore-scaling`, 578e0e12).
#3936 (`decoder-composition--direct-output-residency`, 23 December) built the same thing at the same place, with the
same tile, and recorded a STOP by a rule frozen before its timing. Its row in `frontier/dead-ends.tsv` is on #3936's
branch and has not reached master, so a search of master does not find it.

`C2` argues that it differs from `K2_tile_nt_stream` (it copies nothing and has no fence). That is right, and it is
not the relevant precedent. Neither branch prices itself against #3936. A third branch of the same swarm
(`decode-parallel-scaling-heterogeneity`) lists the STOP and leaves the mechanism alone.

## 2. What the two records say about price

Wikidata x4 has 13.1 M output lines. Cycles become wall time at 4.9 GHz over ten workers.

| | #3936 | `C2` |
|---|---|---|
| lines kept from being fetched again, per line flushed | 0.65 (ten-worker replay) | 0.89 (745 MB, one worker on a 2 MiB cache) |
| cost of a flush | 17 to 22 cycles, measured on a VM that has the instruction | "about 1 to 3 ms" of wall, from issue slots; its VM has no `clflushopt` |
| whole call | 1.065 [1.035, 1.097], VM with 260 MB of L3 | not timed |
| forecast for the i9 | none | 0.945 [0.905, 0.995] |

At the measured price the flushes cost 223 to 288 M cycles, or 4.5 to 5.9 ms of wall. The saving depends on what a
refetched line costs, and the repository holds two answers:

| price of a refetched line | saving at 0.65 | saving at 0.89 | net wall, best to worst |
|---|--:|--:|--:|
| 32 cycles: all of the direct route's 495 M extra cycles charged to refills (#3936) | 273 M | 373 M | 3.1 ms faster to 0.3 ms slower |
| about 3 cycles: spilled lines are prefetched at seven workers (#3666, in `producer-emitter-split/SCREEN.md`) | 26 M | 35 M | 3.8 to 5.4 ms slower |

`C2`'s forecast counts the saving at the first price and leaves out the measured cost of the flush. Even its larger
line count at the dearer price fails #3936's rule, that a flush may cost at most half of what it saves: 223 M is more
than half of 373 M.

## 3. Disposition

**The STOP stands. `C2` and `F1` are not registered.** The simulated "ceiling" arms are not decoders and their
figures are not gains. What was not known on 23 December, and is still not known, is the i9's price for either side.

## 4. How #4104's figures will be read (frozen)

Let `R` be the median bytes read at the memory controller by `base` at 10 threads, in GB. A fresh output of this size
read 0.215 GB in the matched control and the input is 0.047 GB, so at most `R - 0.262` can be refetched lines.
#3936's rule needs a saving of twice 223 M cycles; at 32 cycles a line that is 13.9 M lines, or 0.892 GB (rounded up).

1. `R < 1.154`: there are too few refetched lines at any price the repository has ever used. **Closed by traffic.**
2. `R >= 1.154`: A2 gives a price. Take the upper end of its saving in user time as cycles at 4.9 GHz, over half
   the central traffic it removed as lines. It is an upper bound, because A2 also saves the zeroing instructions. If
   that price times `(R - 0.262) / 64 bytes` is under 446 M cycles: **closed by price.** If A2 removes no traffic
   beyond noise there is no price, and this step is skipped.
3. Otherwise the traffic does not exclude it. **The STOP still stands**: the record says "not excluded", and reopening
   takes Louis's decision and a flush price measured on the i9 first. No arm is added to any run on this reading.

## 5. The reading (26 December, after the run)

From `ten-worker-memory-traffic/run-20261226T191212Z.tar.gz` on the evidence branch (sha256 `0e7f4aafc014…`), valid and
rescored here with #4104's scorer:

| x4, 10 threads | |
|---|--:|
| `base`: read, written | 1.414 GB, 1.840 GB |
| `A2 - base`, traffic | +151 MB [+127, +175] |
| `A2 - base`, user time over all cores | +9.6 ms [+4.6, +14.6] |

1. `R` is 1.414, not below 1.154: traffic does not close it. At most 1.152 GB, or 18.0 M lines, can be refetched.
2. A2 removed no traffic, so it gives no price and this step is skipped, as written. (Its sign was the other way: 151 MB
   more traffic came with 9.6 ms more user time. Both have other causes, so no price is read from that either.)
3. **Not excluded. The STOP still stands**, no arm is added to either run, and reopening takes Louis's decision and a flush
   price from the i9 first.

For scale: with 18.0 M refetched lines *all* saved, the flushes at 17 to 22 cycles over 13.1 M lines pay for themselves
only if a refetched line costs over 12 to 16 cycles. The repository's two answers are 3 and 32. That one number decides it.
