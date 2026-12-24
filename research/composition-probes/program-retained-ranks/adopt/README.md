# `bench-front-ranks-adopt-i9`: may `front-ranks` be a default?

Frozen before any i9 run. This one decides a production default, under PERFORMANCE-POLICY section 2.

**Question.** With outputs over 1 GiB decoded once (#3628), does `decode_parallel` into a fresh output on the i9-10900K get
faster when the MTF front writes Open's first pass, at a cost elsewhere that the policy accepts?

**Arms.** One source, this commit's. The candidate is its default build. The base is the same defaults less `front-ranks`
(`score.py base-features`), which is master's route. Each is also built with branches aligned to 32 bytes. Whole process,
`mibz2-whole`, unrestricted threads, 12 paired rounds in rotated order after a warm-up.

**Cells.**
- 10 threads, both layouts: Wikidata x4, x8 (1.68 GB out), the 3,532 distinct blocks (2.67 GB) and x1; `text`; `runs`, `pattern`,
  `records`, `random` at scale 16.
- 20 threads, default layout: x4, distinct, `text`. Only 10 threads and more reach this route on ten cores, always with ten workers.

**Rule** (`score.py`, geometric mean of paired wall ratios, 95% t interval):

| verdict | when |
|---|---|
| ACCEPT | x4 and distinct wholly below 1 at 10 threads in both layouts, and nothing in the next row |
| OWNER OR REPAIR | any Wikidata cell wholly above 1 in either layout; `text` outside `bench/primary_tradeoff.py`'s envelope; another corpus wholly above 1 with its point over 1.015 in the default layout; peak RSS over 1.10 anywhere |
| NO GAIN | anything else |
| VOID | an error, a missing round, or outputs that differ |

**Why the aligned layout's guards are reported and do not decide.** The policy judges guards in the primary build. The first run had `records` 1.019
and `random` 1.020 in the aligned build, each interval including 1. Neither corpus enters this front: on both, the two aligned
builds execute the same instructions to within 0.02% (`results/guards-instructions.txt`). So those readings are noise or code placement,
which no change to the front can repair. A Wikidata loss in the aligned layout still decides.

**Predictions.** x4 0.95 to 0.97; x8 0.94 to 0.97; distinct 0.93 to 0.965 (0.987 last time, when it was decoded twice); x1 0.95 to
0.98. 20 threads within 0.01 of 10. Guards within 1%, peak RSS within 2%.

**After.** ACCEPT: merge this source with `front-ranks` on by default, its B5 review standing. OWNER OR REPAIR: diagnose the named
cell; no re-run to chase a pass. NO GAIN: turn it off by default again and record why.
