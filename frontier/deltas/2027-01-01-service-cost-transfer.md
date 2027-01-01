claim: service-cost-transfer
by: claude-code
outcome: done
evidence: `evidence` branch at 9f794c8d9ce, service-cost/run-20270101T183609Z.tar.gz (sha256 278d48430d68498a7fec8039f4061039d89632d583fcac10e085b33a69d0e1a1), run bench-service-cost-i9 at 382b6d858ecd293d0fa365f6ba4caa609cee14db; PRs #4247 and #4256; review 6584052644

**What was asked:** does processor time measured on some files give other files', by contract and number of threads, before any more scheduling rules are written.

**What I found:** DOES NOT TRANSFER, in 4 of 13 judged cells: in memory at 10 and 20 threads, and whole output at 2 and 4. Unseen files of the same Wikidata dump miss by 0.3% to 1.6% on average in 11 cells and by 2.5% and 3.3% in the
other two. x4, the one file from another corpus, is the worst miss in all four, by 7% to 9%.

A block the open kernel refuses costs 0.8 ms of extra processor time on one thread, and 3.8 (streaming) to 9.8 ms (in memory) at ten. c02's missing 15.6 ms is 20.9% more processor time and 4.3% fewer processors busy.

**What changed:** the result is in `research/explorations/service-cost-transfer/`, the page's list of costs the model does not price well says it, and the queue row is retired.

Noticed afterwards, and not judged: at 4 threads streaming and the in-memory reader take the same processor time (x4 835 ms both) with 4.8 processors busy. At ten the in-memory reader takes 14% to 22% more with 9.5 busy against about 6.

Whether that is the cause is not shown: a line through streaming's cells predicts memory at ten threads 12% to 15% too cheap.

**What's next:** change the number of busy processors on purpose, with the contract held still. Refused blocks are not worth a mechanism: none in 9,849 full blocks sampled across a dump (`difficult-block-fallback`).

**Caveats:** one machine and release. The refused-block price is fitted to two files. Only one file is from another corpus.

**Incidents:** the run's start signal was sent before CI had written the recipe's manifest. The signal job ran after it, and accepted it.
