claim: release-0-5-31
by: claude
outcome: partial
evidence: Benchmark run 49681858443 (head 6c86a9648a027c5ef7c033a6648f069cf6577511, base 93b115bb4d762c13f052dc874b8626c327c4bd72), #3528

Section 3.2 paired Benchmark, dispatched on master at the pin with `base` set to the v0.5.30 commit: head 6c86a96 against base 93b115b, ten paired rounds, one runner, Intel Xeon Platinum 8370C, 4 cores, rustc 1.99.1. All corpora, same bytes everywhere.

Neutral, as the route predicts: this runner is neither the i9 nor at ten threads, so the guarded direct placement does not fire and the decoder is the 0.5.30 path. Wikidata wall 1 thread -0.8% (-2.2%, +0.6%), 2 threads +0.2% (-1.2%, +1.6%), 4 threads -0.6% (-3.1%, +2.0%) with CPU -2.0% (-3.7%, -0.2%); peak RSS within 1.2%. No cell is slower. onebyte and pattern are within noise (pattern 4 threads -7.8% faster); random within noise (4 threads -2.4% (-6.9%, +2.3%)). This CI result is a no-regression check on the unchanged routes. It carries no evidence about the i9 direct route; that is the section 3.5 preflight's and the 5c sweep's job.
