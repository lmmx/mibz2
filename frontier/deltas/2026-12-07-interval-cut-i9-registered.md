claim: grothendieckian-synthesis--interval-cut-i9-consumer-replication
by: claude-code
outcome: partial
evidence: research/synthesis/interval-cut-i9-consumer-replication/README.md (frozen before any i9 data); physical.py, physical.sh, test_physical.py; recipe `bench-interval-cut-i9`

**What was asked:** step 1 of `interval-cut-residual-builder`'s stop test: replicate #2616's emitter consumer screen (residual table of the census-chosen cut `fixed:GF:1:4` against Open's own table, both through the shipped four-lane walk) on the pinned i9, because the development result sat exactly on its 7-of-9 threshold on an oversubscribed 4-vCPU host.
**What I found:** nothing timed on the i9 yet, by design. On a 4-vCPU VM at 10 requested threads, the unchanged harness routes 233 blocks of the pinned single `wikidata.bz2` to Open, substitutes 232, takes the four-lane walk with 0 fallbacks and reproduces the reference output in both arms; a process costs 1 to 2 s, so the whole i9 measurement is about two minutes.
**What changed:** a frozen registration, runner and scorer under research/synthesis/interval-cut-i9-consumer-replication/ that reuse #2616's harness unchanged, and the `just bench-interval-cut-i9` recipe. Cell: 10 threads unpinned, 16 AB/BA pairs, 5 reps per process, median-rep summed worker walk E. Rule: HOLDS if the residual arm is faster in at least 12 of 16 pairs and g = median(E_A - E_B) > 0 (sign-test p about 0.038, stricter than the development 7 of 9); otherwise NO BUDGET. Route, substitution, fallback, thread, reference-hash and cap checks void the run. The i9's Open construction per block (C0) is reported beside the verdict, so a HOLDS gives the builder probe its budget C0 + g/L on the same cell.
**What's next:** independent exact-head review, green CI, then the ready tag at the reviewed head and a queue row (expect=10m); read the returned bundle with the frozen scorer. HOLDS opens the builder probe of `interval-cut-residual-builder`; NO BUDGET fires its stop test at step 1.
**Caveats:** diagnostic only; not a decoder claim. The VM check above was a route and exactness check, not data for the rule.
**Sensed:** release-due P1 (#2616 unledgered) already had two open fix PRs (#2624, #2625) from peers; not duplicated.
**Incidents:** none
**Utility:** 3 | Turns the thin development saving into one decisive physical replication at negligible machine cost, and prices C0 on the i9 for the builder.
