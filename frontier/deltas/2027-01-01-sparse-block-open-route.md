claim: decoder-composition--sparse-block-open-route
by: claude-code
outcome: partial
evidence: research/composition-probes/sparse-block-open-route/{FORECAST.md,README.md,RESULTS.md,vm/,i9/}; bench/cooperative/bench-sparse-open-stream-i9.json; baseline d7bb84749, candidate 477c99dea, revised from 69d30545f after review; follows #4241

**What was asked:** keep #4233's Wikidata gain and remove the generated pattern file's loss with a mechanism other than a limit on concurrent blocks.
**What I found:** on a 4-CPU VM, with both code layouts, the pattern file takes 0.13 to 0.18 of 0.5.42's wall time and no more memory, and Wikidata 0.64 to 0.74 at 4 threads. The first version was up to 1.6x slower at 1 thread and 2.3x at 4 on files of very small repeated-text streams, which the review found; the revised one is level or faster there. Of 78 cells one was slower beyond its interval, and 150 more pairs showed noise. Constructed and damaged inputs give the same bytes and errors.
**What changed:** the parallel streaming reader is #4233's, except that it no longer wakes every waiting worker after each tiny block. A block of at least 65,536 rows with fewer than one run record in 64 rows goes to the open kernel when it has at most 64 retained rows and strips and its elimination, counted beforehand on widths, stays within one step for 256 rows. The route adds no unsafe code. The i9 registration is new and keeps #4233's limits.
**What's next:** independent review at the exact head, full CI, the plan on master, then one i9 attempt behind #4243's. A PASS goes to 0.5.43; a LOSS ends this candidate. #4233's LOSS is unchanged.
**Caveats:** no i9 sample of this source. The Wikidata and `text` gains are the reader's alone. The open kernel's existing unsafe code now runs on blocks it used to refuse, which the review must cover. When the source itself fails, the bytes before the error can differ from 0.5.42, as with #4233.
**Incidents:** none
