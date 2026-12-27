# Wave 3: a block's lookups and its own literal front in one loop

Three pricings apart from each other, then an attack (`../waves/wave3.json`, sources in `../waves/wave3-src`). No decoder was built. Model cycles; nothing timed.

**The idea.** Four lookups wait on each other for 28 cycles and use 39 of the 112 slots that go by. The dense front's append loop is the opposite: a million slots a block that wait for little. Run side by side in one loop, the front a batch of 2,048 symbols behind the lookups **of the same block**, the second fills the first one's holes.
It is what the second lane did (`J-join.md`) without a second block: no pairs, no order of work to change, no further buffer.

| block 73, thousands of cycles, lookups and front | apart | in one loop | |
|---|---:|---:|---|
| traces of the two loops merged by hand | 825 | 644 | |
| **a loop that is written and runs** (16 literals, 12 lookups by turns) | 830 | 653 | the same symbols, logs and queues as the two loops on all 232 Wikidata and 136 h06 blocks that the front takes |
| counted and bounded | 825 | 642 | with a prefetch that the attack shows to be a loss in the real loop; 652 to 657 without |

- Six blocks that nobody had priced: 1,221 to 963. By literals (2.71 cycles each) the file's mean block saves **176**. h06: seven blocks save 304 each, one more 351.
- A second model of the core, stepped by the cycle, with wrong paths, memory order and register limits: within 2.
- Fourteen harsher rules, one by one and seven at once: 167 or more is left on block 73.
- Structure and strips beside the lookups as well: 25 to 35 more on paper. Not first.
- Wave 1 had priced a loop of this kind at 789 (`wave1-verdicts.md`), with dearer kernels.

**What can go wrong.** The project's one timed loop of interleaved lanes gave 0.6 to 0.85 of its modelled gain. First-level misses go from 5.5 to 16 thousand a block. With two threads on a core the slots are not idle. The front works on a block before anyone knows that the block is sound, on bytes the lane is still writing.

**Verdict: build it**, by the attack's own figure of **150 (95 to 190)** and its gate: under 140 in the decoder's own model it stops. The forecast is `P-fused.md`.
