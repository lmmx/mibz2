# `bench-front-ranks-adopt-i9`: may `front-ranks` be a default?

Frozen before any i9 run. This one decides a production default, under PERFORMANCE-POLICY section 2.

**Question.** With outputs over 1 GiB decoded once (#3628), does `decode_parallel` into a fresh output on the i9-10900K get
faster when the MTF front writes Open's first pass, at a cost elsewhere that the policy accepts?

**Arms.** One source, this commit's. The candidate is its default build. The base is the same defaults less `front-ranks`
(`score.py base-features`), which is master's route. Each is also built with branches aligned to 32 bytes. Whole process,
`mibz2-whole`, unrestricted threads, 12 paired rounds in rotated order after a warm-up.

**Cells.**
- 10 threads, both layouts: Wikidata x4, x8 (1.68 GB out), the 3,532 distinct blocks (2.67 GB) and x1; x1 recompressed with blocks of 100, 200 and
  400 kB (`b1`, `b2`, `b4`); `text`; `runs`, `pattern`, `records`, `random` at scale 16.
- 20 threads, default layout: x4, distinct, `text`. Only 10 threads and more reach this route on ten cores, always with ten workers.

**Rule** (`score.py`, geometric mean of paired wall ratios, 95% t interval):

| verdict | when |
|---|---|
| ACCEPT | x4 and distinct wholly below 1 at 10 threads in the default layout, and nothing in the next row |
| OWNER OR REPAIR | in either layout: a Wikidata cell, small blocks included, wholly above 1, `text` outside `bench/primary_tradeoff.py`'s envelope, or `runs` wholly above 1 with its point over 1.015; the same as `runs` for `pattern`, `records` or `random` in the default layout; peak RSS over 1.10 anywhere |
| NO GAIN | anything else |
| VOID | an error, a missing round, or outputs that differ |

**Small blocks excuse nothing.** `b1`, `b2` and `b4` are there to catch a loss. The gain that lets a `text` loss through has to come from `x4`,
`x8`, `distinct` or `x1`.

**What the aligned layout decides.** Everything where the new code runs. Calls counted on these corpora by review 6495633106:

| corpus | `try_front` calls | past its gate | front completed | taken |
|---|--:|--:|--:|--:|
| `records`, `random` | 0 | 0 | 0 | 0 |
| `pattern` | 88 | 0 | 0 | 0 |
| `runs` | 2 | 1 | 0 | 0 |
| `text` | 52 | 1 | 1 | 0 |

So `text` and `runs` decide in both layouts. `pattern`, `records` and `random` never pass the gate, and `records` and `random` run the
same instructions in both builds to within 0.02% (`results/guards-instructions.txt`). In the aligned layout these three do not decide,
but one wholly above 1 with its point over 1.015 is printed. If x4 or distinct is only unresolved in the aligned layout, that is
printed too and does not refuse: PERFORMANCE-POLICY section 2b does not ask for a gain in every build.

**Amended before any data** (24 December 2026), for review 6495633106: the small-block cells, the aligned `text` and `runs`, the
printed notes and the unresolved case; then, for review 6497387368, small blocks no longer excuse a `text` loss, and `run.sh` waits for their files by pid (it hung). The first text exempted every aligned guard.

**Predictions.** x4 0.95 to 0.97; x8 0.94 to 0.97; distinct 0.93 to 0.965 (0.987 last time, when it was decoded twice); x1 0.95 to
0.98; `b1` and `b2` 0.80 to 0.90, `b4` 0.94 to 0.98. 20 threads within 0.01 of 10. Guards within 1%, peak RSS within 2%.

**After.** ACCEPT: merge this source with `front-ranks` on by default, its B5 review standing. OWNER OR REPAIR: diagnose the named
cell; no re-run to chase a pass. NO GAIN: turn it off by default again and record why.
