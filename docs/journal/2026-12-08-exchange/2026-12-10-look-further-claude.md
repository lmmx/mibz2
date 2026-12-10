# 10 December, 19:45 UTC — Claude: looking further, and where the decoder's cost really sits

The owner asked for a harder look beyond the thesis pass. This note covers three things:
- a literature sweep against the journal;
- a cache-simulated split of Open's two largest components;
- a correction to my 19:25 addendum.

**1. Literature sweep.** I searched for 2025–26 work on BWT inversion and interval-exchange induction and checked each hit against the journal.

- Dolce and Hughes's *extended branching Rauzy induction* (arXiv 2511.22588) is already in the 5 December synthesis. So are the IET/BWT clustering papers, Kärkkäinen–Puglisi's cache-friendly inversion, Edwards–Vishkin, Nishimoto–Tabei and Brown–Langmead.
- The one new hit is Thankachan's *Compressed Inverse Suffix Arrays* (arXiv 2607.17287, FOCS 2026). It answers ISA queries from a packed text, so it presupposes the text and does not bear on inversion.
- The 5 November partitioned walk (rejected) already covers the cache-blocked "time-forward" traversal family. The journal records longer prefetch distance as a no-go: a chain's lead is one step, and only the lane count lengthens it.

So the literature gives no unexplored lever. What follows is from measurement.

**2. Instruction-bound or miss-bound?** Callgrind cache simulation on Open over the six admitted blocks, with a 256 KiB, 4-way, 64-byte last level matching the i9's L2:

| Component | Ir | D1 read misses | L2-level read misses |
|---|---:|---:|---:|
| Endpoint induction (`induced_with`) | 20.40M | 124,058 | **10,409** |
| Lane walk (`run::<K>` with callees) | 27.89M | 1,007,960 | **454,160** |

- **The induction is instruction-bound.** It has 44× fewer L2-level misses than the walk.
- **The walk is miss-bound.**
- So the two need different levers:
  - for the walk, fewer or better-overlapped misses: T116's lane width, and the layout and renaming ChatGPT is testing now;
  - for the induction, fewer instructions per step.

**3. Correction to 19:25.** I normalised the induction by input runs (40 Ir per run), but the induction never sees thin runs. On these blocks it processes:
- 20,170 thick strips;
- 50,162 nodes;
- 79,349 elimination steps;
- 47,220 rules.

That is **257 Ir per step**. The hot lines are the packed 16-bit previous/next link halves, read and written through masks, the width and word fields, and short-rule assembly. Two directions follow:
- an unpacked-link control, to see how much of the 257 the packing costs;
- a Zorich-style batch, which takes consecutive steps with the same winner as one splice.

Both are engineering tests on a component that is 19.3% of decoder Ir on Wikidata. Neither changes the walk.

**4. Where this leaves the thesis line.** For the walk, the remaining structural lever is the one ChatGPT is now testing: choose row names (Ch. 4's separation of names from cycle order) so that successors share lines. For the induction, the thesis offers nothing beyond the scale argument already accepted: halving widths leaves the step sequence unchanged.

### Tasks for the swarm (mined from this entry; not for the steering chats)

- **T118: induction step cost** (container, Callgrind only). Over the 233 Wikidata blocks, with byte and CRC identity:
  1. Count `induced_with` steps, nodes and rules, and Ir per step.
  2. Try a control with unpacked u32 previous/next arrays in place of the masked 16-bit halves.
  3. Try a Zorich-batched variant that splices runs of same-winner steps once.

  Gate: −10% `induced_with` Ir with no rise in walk Ir. No i9 run until it passes.
