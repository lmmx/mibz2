# producer-emitter-split: re-screen after the i9 curve

*18 December 2026, owner direction (prototype batch 2, item 3): re-screen with the measured L3
latency and the corrected spill price, and register a prototype only if it passes. Paper only:
nothing built, nothing timed. Verdict: **KILL on paper.** The claim's `done_when` allows "a kill
on paper".*

The design (Neon round 1 B4): seven or eight producer cores stop at the Program tape (about
230–285 KiB a block) and two or three emitter cores spell from it into the destination. The
owner asked the screen to address two things the original figures left out: the three emitters
are the bottleneck, and handing each Program between cores was never priced.

## 1. Throughput on the claim's own figures

Per block, a producer core spends tP = 7 / 44 blocks a ms = 159 µs (Neon: the producer walk at
159.7 µs). An emitter spends tE = 133.6 µs (spell, long words, settlement; 3 emitters give
22.5 blocks a ms). A homogeneous pool of the same ten cores does both halves of each block on one
core, so it runs at 10 / (tP + tE) = **34.2 blocks a ms**. A split with p producers and 10 − p
emitters runs at min(p / tP, (10 − p) / tE):

| split | blocks a ms | ÷ homogeneous |
|---|--:|--:|
| 8P + 2E (frozen arm) | 15.0 | 0.44 |
| 7P + 3E (frozen arm) | 22.5 | 0.66 |
| 6P + 4E | 30.0 | 0.88 |
| 5P + 5E (best integer split) | 31.4 | 0.92 |

The split relocates work; it removes none. Even at its best balance it is 8% below the
homogeneous pool, before the hand-off is paid. The two frozen arms are 34% and 56% below. The
comparison is generous to the split: tP and tE already contain every cache saving B4 projected
for specialisation, while a homogeneous core would pay the unsplit costs.

## 2. What specialisation could save, re-priced

The split wins only if specialisation lowers the per-block cost by more than the hand-off adds.
Neon's figures put the specialised walk at 159.7 + 133.6 = 293.3 µs against 311.3 µs for the
unsplit ten-worker walk, a saving of 18 µs a block (5.8%). Three returned results shrink that:

- **The spill price was about 17 times too high** (#3666, measurement 1). The count of spilled
  lines is right, but at seven workers a spilled line costs about 3 cycles, not about 53, because
  it is prefetched. Most of B4's and B6's producer saving was priced as DRAM fills removed (B6:
  14,008 → 1,066 lines a block from out rotation), so at the corrected price it is a few µs a
  block.
- **L3 latency under load barely reaches the walk** (#3672). Inside the real ten-worker pool the
  walk costs 1.13 times its one-worker time, not the probe's 2.2 times. Any rearrangement of who
  walks when can recover at most that excess: 2.8–6.5% of the call on ×4, under the floor. B4
  still runs seven or eight concurrent walkers among ten busy cores.
- **The copy B4 removes is already gone on the measured cell.** `decode_parallel_direct`
  (#3486) decodes straight into one contiguous destination on the i9 (src/lib.rs).

## 3. The hand-off

Each block's Program (about 230 KiB by the owner's figure, 285 KiB by the claim's) is written by
a producer and read by an emitter on another core: about 3,600–4,500 lines a block written and
read again across cores, beyond what the homogeneous pool moves. The read is sequential, so it
streams at L3 bandwidth, roughly 8–12 µs a block. The extra writes cost about as much again. So
the hand-off costs about 15–20 µs a block, as much as the whole 18 µs specialisation saving
before re-pricing, and several times what is left after it.

## 4. Verdict

Under the frozen kill rule (both 8P+2E and 7P+3E must beat the reused-output baseline by more
than the 8.5% floor at ten cores on the i9), both arms lose by 34–56% on throughput balance
alone. No rebalancing reaches the homogeneous pool once the hand-off is paid. The corrected
spill price and #3672's in-pool exposure leave specialisation no saving large enough to change
that. **KILL on paper**; no prototype is registered.

Both designs also sit above the serial Huffman scan. That scan is 355.5M of 3,001.6M Ir on
Wikidata (#3674, results/cg), and the ten-worker shipped decoder is at or near scanner-bound. A
ten-core rearrangement of the workers is capped by it in any case.

**Re-opens only if** a measured per-block saving from keeping `out` out of the producers'
footprint exceeds the hand-off plus 8.5% of a block's core time. Worker-resident-decode's i9
fault and DRAM counts at 7–10 workers are the evidence that would show this, through its
follow-up claim. It is not re-opened by a re-projection under the old spill price.
