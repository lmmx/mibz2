[mibz2 · Research blog](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/index.md>)

# Letting go, III: the shape of the work

Splitting a hard search into small exact pieces lets waves of agents make real progress even when no single candidate yet beats the decoder.

1 December 2026 · 9 min read · [Meta](<#two-payoffs-of-decomposing-into-parts>)

*Letting go* is a series in five parts: [I. From coordinator to custodian](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-12-01-letting-go-1-from-coordinator-to-custodian/index.md>) · [II. Things fall apart](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-12-01-letting-go-2-things-fall-apart/index.md>) · **III. The shape of the work** · [IV. The stigmergic turn](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-12-01-letting-go-4-the-stigmergic-turn/index.md>) · [V. The splendour of the short-term Idea](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-12-01-letting-go-5-the-splendour-of-the-short-term-idea/index.md>).

## Policies, distance fields, and the effective geometry of a network

Return now to the London Underground, equipped with the rhizome's insistence that a network need not be read as a tree.

In an earlier project on simulated journeys across the London transport network, I worked with a graph attention neural network—as I recall it, using a shared model with separate heads or a similar setup, though the exact architecture and metrics remain to be verified against the original code. Simulating all-pairs journeys with realistic travel, interchange, and expected waiting times is computationally manageable on a modern computer; once you have those simulated timings, two outputs answer very different questions:

1. **A next-hop policy** takes your current station and your destination and tells you the single action to take *right now*—for instance, board the Northern line southbound from King's Cross. Because the policy is conditioned on the destination across the full graph, it can avoid locally tempting but globally inferior moves without ever prescribing a complete itinerary upfront. Compose the next-hop decision at each station and a full route emerges step by step. (In a natural extension I have not yet implemented, you could condition the same policy on perturbations—partial closures, delays, downed lines—simply by simulating the disrupted network during training.)
2. **A distance field** skips composing individual hops altogether and predicts the best achievable travel time directly between any pair of stations. It gives you an estimated arrival time, not a route.

What makes the distance field evocative is the **effective geometry** it exposes. Geographic distance on a street map is uniform; travel time across a rail network is not. Take a fast regional rail link—West Ham to Limehouse on c2c, or the high-speed Javelin link from Stratford International to King's Cross St Pancras, roughly seven minutes compared with half an hour or more via ordinary Underground connections (illustrative recollections rather than timetable checks). A fast connection *pinches* two geographically distant points tightly together. The relevant distance between two places depends on the accessible velocity of the medium connecting them—walking, driving, Underground, high-speed rail—and need not even be symmetric once direction and waiting times enter.

Why does a transport model belong in a series about autonomous coding swarms? Because for months I had been attacking algorithmic research in an **arborescent** way: start from the decoder as it stands, branch into candidate solution A, build it, time it, watch it fail, backtrack, try avenue B, iterate or backtrack again to avenue C. When an avenue works immediately, tree search feels brisk. When you are facing a hard combinatorial problem and the obvious large wins have already been harvested, serial branching turns into banging your head against a wall.

---

## The Macarena and the cost of compressed notation

The core bottleneck of bzip2 decompression is inverting the Burrows–Wheeler transform (BWT). Mathematically, the navigation table inside a bzip2 block specifies a **permutation**—a bijective rearrangement of rows—whose orbit recovers the original bytes one position at a time. Walking that table row by row means chasing one dependent memory address per byte, exposing cache latency at every step.

There are more compact ways to represent a permutation's structure. When we shifted from an explicit row walk to interval induction and labelled first-return maps, we replaced long stretches of single-byte steps with reusable symbols that emit whole words at a stroke (first explored in [From Bottlenecks to Better Algorithms](<https://lmmx.github.io/mibz2/blog/2026-11-26-from-bottlenecks-to-better-algorithms/>)).

To feel why that helps—and where the trap lies—imagine you are being timed on how fast you can get a stranger who has never danced the **Macarena** to perform it from scratch. One method is to spell out every move linearly: *left hand forward, right hand forward, turn left hand over, turn right hand over…* A compressed notation introduces reusable abstractions: *put left hand forward, repeat for the other arm; turn hand over, repeat for the other arm; repeat the chorus.* Once the dancer knows your shorthand, performing the dance is compact and rapid.

Now watch what happens to the stopwatch. You are not timed only on the performance; you are timed on *teaching the notation plus performing the dance*. If explaining your clever shorthand takes longer than simply calling out the steps one by one, you still lose.

That is the exact wall we kept hitting in [mibz2](<https://github.com/lmmx/mibz2>). Offline counterfactual studies on 116 held-out Wikidata blocks ([catalogue](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/catalog.json>) and [programme record](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-30-permutation-research-programme.md>)) showed that compact labelled first-return structures hold huge consumer value: against an 80.21 ms prebuilt four-lane control on a baseline virtual machine, three exact reused-word representations cut consumer time to 40.10 ms, 27.95 ms, and 25.88 ms—up to a threefold consumer speedup. The catch sat in the construction column: building those representations offline took between 8.8 and 11.3 seconds. A separate online constructor study pushed a native contraction down to 95.94 ms, yet even its bare preprocessing-and-chase floor (30.6 ms) already exceeded the roughly 24 to 25 ms matched budget available to beat the decoder. Candidate after candidate worked beautifully on the consumer side and died on total cost (construction plus execution).

---

## The Permutation Atlas and Constructor Golf

Throwing away every candidate that misses today's whole-decoder budget is arborescent thinking: pass or fail, keep or discard. The alternative—reorganising the research problem itself so it matches a rhizomatic swarm—is what we built as the [**Permutation Atlas**](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/README.md>).

Instead of treating each algorithm as an all-or-nothing race to production, the atlas separates the mathematical territory into **four independently acquired obligations** (ordinary work claims, *not* permanent agent roles):

1. **Product discovery** asks: *what exact mathematical object would be worth having if construction were cheap?* It produces contracts, structural censuses, obstructions, and prebuilt consumer witnesses.
2. **Constructor golf** asks: *what is the cheapest exact online way to build that object?* Like code golf, it keeps comparable records even while the production threshold stays out of reach. Cutting an online constructor from 523 ms to 313 ms—bringing combined construction and execution from 627 ms down to 414 ms—is real mathematical-software progress even while the shipped decoder sits at 256 ms total.
3. **Independent software incubation** extracts exact, generic permutation primitives into a standalone Rust crate—useful across distributions and workloads outside mibz2, without hiding application-specific transcripts inside the library.
4. **Atlas valuation** prices those records against the *current* decoder baseline and budget, keeping historical witnesses, online records, and production adoption distinct.

This is where the Underground distance field pays its rent. A new reusable primitive—a cheaper band-space composition, a faster cut sampler—*pinches* two representations closer together the way a high-speed rail link pinches Stratford International and St Pancras, collapsing the effort required to get from one form to another. Atlas valuation acts, in effect, as the travel-time metric across that terrain: it prices how many milliseconds still separate an intermediate representation from today's decoder budget. Of course the atlas is an organising structure for human and agent research rather than a learned neural policy or shortest-path solver, yet the shift in perspective is concrete: instead of walking one blind corridor from today's decoder to a hypothetical finished replacement, waves of participants map out reusable ingredients across several parts of the algorithm, and an improvement found while golfing one constructor can shorten the path to another representation altogether.

Arborescent Trial-and-Error versus the Decoupled Permutation Atlas

Escaping all-or-nothing branching. Instead of discarding every whole-system candidate whose constructor misses today's budget (top left), the Permutation Atlas (right) decouples product value, online construction cost, generic library incubation, and current decoder valuation into durable, independently takeable obligations. The travel-time geometry vignette (bottom left) shows the guiding analogy of fast links pinching distant points together, not a learned policy inside the repository.

Constructor golf is already more than a thought experiment. Within a single day of opening the programme on 30 November, independent participants ran six measured online iterations on a single-round disjoint-class contraction within the short-word envelope (a distinct product and regime from the full multi-round offline RePair witness, verified byte-exact across thousands of synthetic and real Wikidata blocks; see the constructor receipts for iterations [two](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md>), [three](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v3-interval-replay.md>), [four](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v4-bipartite-wiring.md>), [five](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v5-packed-rank-wiring.md>), and [six](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v6-sampled-cut-direct-elim.md>)). On a quiet cold baseline virtual-machine cell over 116 held-out Wikidata blocks, online construction fell steadily from roughly 523 ms at the second iteration down to 313 ms at the sixth—a 40% reduction in comparable online construction cost—while total time (construction plus execution, 414 ms) still sat openly above the shipped decoder's 256 ms control. Just as important, the frozen gates held firm: an [independent valuation audit](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/valuations/2026-12-01-multi-interval-and-v6.md>) formally *refuted* the sixth iteration's registered rule because one native wiring threshold improved by 4.75% instead of the pre-registered 15%, and a [seventh coarse-directory attempt](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-12-01-band-bipartite-v7-coarse-directory.md>) was stopped when saving 3 ms in sorting cost more in census overhead. Progress stayed on the ledger without faking a production win.

The Macarena Ledger — Constructor Golf Progression on 116 Held-Out Wikidata Blocks

The Macarena ledger in chart and table form. Constructor golf tracks comparable exact online construction progress (iterations 2 through 6) without confusing an intermediate record for a production speedup or comparing the offline multi-round witness and single-round online contraction as like-for-like regimes.

| Measured stage (116 held-out Wikidata blocks, single thread, VM) | Construction (ms) | Consumer (ms) | Total (ms) | Status |
| --- | ---: | ---: | ---: | --- |
| Offline RePair witness (multi-round short-word map, warm VM) | 8,772.0 | 40.1 | 8,812.1 | Offline witness, not comparable |
| Online constructor, iteration 2 (cold baseline, literal-only arm) | 522.8 | 103.2 | 626.6 | First online record |
| Online constructor, iteration 3 (interval replay) | 431.6 | 99.0 | 530.2 | 17% less construction |
| Online constructor, iteration 4 (bipartite wiring) | 392.3 | 100.1 | 492.0 | Wiring 115.7 → 35.3 ms |
| Online constructor, iteration 5 (packed rank wiring) | 378.7 | 97.8 | 476.4 | Comparable record |
| Online constructor, iteration 6 (sampled cut, direct elimination) | 313.4 | 99.5 | 413.9 | 40% less construction; one bar refuted |
| Shipped forward control (same cold baseline cell) | 136.6 | 119.9 | 255.6 | Shipped decoder |

---

## Two payoffs of decomposing into parts

Decomposing the problem into small exact components yields two further advantages that whole-system branching misses.

The first is **ideal-parts interaction analysis**. Before pouring weeks into optimising one stage of a parallel decoder, we built counterfactual zero-copy oracles that substitute an instantaneous ideal answer for each stage individually and in pairs (reported in [Complementary Bottlenecks](<https://lmmx.github.io/mibz2/blog/2026-11-26-complementary-bottlenecks/>) and [True Floor and Pooled Scan](<https://lmmx.github.io/mibz2/blog/2026-11-26-true-floor-and-pooled-scan/>)). On my desktop workstation at eight workers—the shipped configuration—making the serial scanner instantaneous saved only 3% (195 ms to 189 ms), and making table construction instantaneous saved only 6% (195 ms to 184 ms). Tested one at a time, both looked nearly dead. Idealising *both together* cut wall time by 36% (195 ms down to 125 ms), exposing a coupled bottleneck that hid behind each stage until they were measured jointly.

The second is **signal-to-noise ratio**. A whole parallel decoder carries real run-to-run variance; a 1% improvement to one internal kernel vanishes inside whole-program confidence bounds, pushing you to gamble only on giant rewrites. Measure that component in isolation under controlled inputs, and small exact improvements—or memory reductions shown not to degrade speed—become readable. Whether uneven local wins across an atlas will eventually combine into an unexpected whole-decoder breakthrough remains a research hypothesis, not a theorem; small component gains never add linearly without checking interactions and adoption gates.

Notice the shared cast of mind beneath both payoffs: a **systems-biological** approach to software—modelling the coupled system, decomposing it into interacting parts, and intervening where those interactions actually offer leverage rather than pushing harder on one isolated knob. In [Part IV](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-12-01-letting-go-4-the-stigmergic-turn/index.md>), that exact same instinct turns inward onto the swarm itself, asking how an acentric collective senses when its own cadence is drifting and upregulates the missing step. Then [Part V](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-12-01-letting-go-5-the-splendour-of-the-short-term-idea/index.md>) returns to the deeper question waiting behind the atlas: how partial, discontinuous contributions can outlive the session that wrote them.

---

[← II. Things fall apart](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-12-01-letting-go-2-things-fall-apart/index.md>) · [IV. The stigmergic turn →](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-12-01-letting-go-4-the-stigmergic-turn/index.md>)

**Sources:**

- The series' journal sources: the [owner's reflection](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-01-autonomous-swarm-reflection.md>), [editorial intent](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-01-autonomous-swarm-editorial-intent.md>), [narrative structure](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-01-autonomous-swarm-narrative-structure.md>) and the [draft with its source audit](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-01-autonomous-swarm-article-draft/editorial-apparatus.md>).
- The [permutation research programme](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-30-permutation-research-programme.md>), the [Permutation Atlas](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/README.md>) and its [catalogue](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/catalog.json>).
- Constructor receipts for iterations [one and two](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md>) through [six](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v6-sampled-cut-direct-elim.md>), whose replay table gives every figure in the ledger above; the [independent valuation audit](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/valuations/2026-12-01-multi-interval-and-v6.md>) and the [seventh attempt](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-12-01-band-bipartite-v7-coarse-directory.md>).
- The ideal-parts matrix: [Complementary bottlenecks](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-11-26-complementary-bottlenecks/index.md>) and [The decoder's true floor](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/blog/2026-11-26-true-floor-and-pooled-scan/index.md>).
