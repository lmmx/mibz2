claim: decoder-composition--sparse-block-open-route
by: claude-code
outcome: partial
evidence: research/composition-probes/sparse-block-open-route/{FORECAST.md,README.md,RESULTS.md,vm/,i9/}; bench/cooperative/bench-sparse-open-stream-i9.json; baseline d7bb84749, candidate 69d30545f; follows #4241

**What was asked:** keep #4233's Wikidata gain and remove the generated pattern file's loss with a mechanism other than a limit on concurrent blocks.
**What I found:** on a 4-CPU VM, with both code layouts, the pattern file takes 0.12 to 0.20 of 0.5.42's wall time and no more memory, and Wikidata 0.77 to 0.79 at 4 threads. No file is slower beyond noise. 250 constructed inputs, 186 damaged, give the same bytes and errors.
**What changed:** the parallel streaming reader is #4233's. A block with fewer than one run record in 64 rows goes to the open kernel when it has at most 64 retained rows and strips and its elimination, counted beforehand on widths, stays within one step for 256 rows. The route adds no unsafe code. The i9 registration is new and keeps #4233's limits.
**What's next:** independent review at the exact head, full CI, the plan on master, then one i9 attempt behind upigz 0.1.6. A PASS goes to 0.5.43; a LOSS ends this candidate. #4233's LOSS is unchanged.
**Caveats:** no i9 sample of this source. The Wikidata and `text` gains are the reader's alone. The open kernel's existing unsafe code now runs on blocks it used to refuse, which the review must cover. When the source itself fails, the bytes before the error can differ from 0.5.42, as with #4233.
**Incidents:** none
