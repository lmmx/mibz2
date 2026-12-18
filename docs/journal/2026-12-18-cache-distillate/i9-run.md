# The cache distillate on real hardware: right counts, wrong prices

*18 December 2026. Claim `cache-distillate`. Research only: no decoder change. One workstation
run (`bench-distillate-i9`) on the i9-10900K. Predictions were frozen at `05c92d65` before it
ran. Full tables are in
[research/distillate/README.md](../../../research/distillate/README.md#the-i9-run-step-5s-frozen-numbers-scored-and-the-missing-curve-measured).*

The [recorded distillates](README.md) replaced a guessed scratch size
with a counted memory footprint. They then projected how much of each decode worker's data
spills from the shared L3 when six or seven workers run at once. Those projections had never met
the hardware. This run took three measurements in one recipe, each in a default build and a
32-byte branch-aligned build. The two builds agreed throughout.

**The spill counts were right.** Last-level-cache misses per decode, less the same block's
misses when decoded alone, came out at 0.98–1.25 times the projected DRAM line fills. That held
for all four cells (v0.5.9 and v0.5.10, at six and seven workers), and every pre-registered shape
check held. A true-LRU simulation of the L3, fed the recorded accesses, counts what the i9's
adaptive L3 does for these blocks.

**The price was wrong, by more than an order of magnitude.** The same counters show that a
worker at six costs the same number of cycles as a worker alone. At seven, the worst case costs
2.3% more, about 3 cycles a spilled line, where the model charges about 53. The spilled lines do
travel to DRAM and back, as the memory controller's reads show. But six to thirteen times fewer
loads wait for them than the model assumes. The hardware prefetches them ahead of demand. The
real cost of adding workers in this range is the clock: it falls from 5.26 to 4.89 GHz. One
consequence reaches past the tool. In isolation, the v0.5.10 memory diet saves 0 and 2.4% on the
kernel it was aimed at. The release measured 5–9% CPU. Most of that gain comes from somewhere
else.

**L3 latency against busy cores is flat, then steep.** A latency probe on one core, with up to
nine others chasing pointers through the L3, gives 11.0 ns alone and 12.9 ns with six busy cores,
then 15.6 ns at eight and 24.6 ns at ten (2.2×, or 2.05× in cycles). DRAM latency moves only 12%.
The steep part lies exactly where v0.5.1 went from eight workers to ten and lost 10% CPU, which no
projection has reproduced.

**The walk's timing confirms a fixed cost seen on a second machine.** Open's settled tour, timed
on all 233 Open blocks, ran 10% over the latency projection at one worker and 15% over at ten,
with a correlation across blocks of 0.99. A frozen secondary prediction added the fixed cost of
about 46 µs a block that the same test had found missing on the research VM. It came within 4% at
both worker counts.

**Post hoc, the curve does not settle v0.5.1.** With the measured curve as a load-dependent L3
and DRAM latency, read at the number of workers, v0.5.1's projected CPU ratio crosses 1 (1.052
and 1.014, against measured 1.104 and 1.289). It is the first projection with the right sign.
But the same rule overprices the ten-worker walk by half (621 µs against 404). Read at the L3
request rate a decoding worker actually generates (55% of the probe's), the sign flips back. The
mechanism is real, but a curve indexed by core count cannot carry it to code with different
traffic. The next input is each worker's L3 request rate, which perf already counts, with
latency indexed by total request rate.

While the run waited in the queue, the projectors' what-if options priced moonshot idea 1, "write
output once". On the i9 model it would cut 16% of the walk's memory time. That saving comes mostly
from keeping the output from evicting the links table in L2, not from the fixed per-output-byte
cost. The idea's 2 MB pages cannot be priced without a TLB model.
