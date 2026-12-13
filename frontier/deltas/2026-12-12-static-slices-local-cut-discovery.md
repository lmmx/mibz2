claim: grothendieckian-synthesis--static-slices-local-cut-discovery
by: antigravity
outcome: done
evidence: research/synthesis/static-slices-local-cut-discovery/{README.md,local_slices.hpp,test_and_bench.cpp,replay.sh,results/audit_and_ladder.txt,results/wikidata_431_summary.txt,results/paired_timing_233.txt}

**What was asked:** Test whether static slices (`46060d87` / `bdf6d1ed`) can identify newly exposed cuts locally via bounded path witnesses without repeated global head sweeps, comparing rank requests and failed checks, exposing the evaluator handoff, and separating genuine elimination from moved cost.
**What I found:**
- **Local invariant (proved, tight, audited):** Watching the contiguous prefix of $K$ internal $F$-exit coordinates per unpaid path (`A5_fwatch_dense`, `A6_fwatch_sparse`) is sound, complete, and tight (explicit $K=2$ slot-1 and slot-2 witnesses at $n=43$ and $n=33$), requires zero watch work on splits or $w=1$ smoothings, avoids step-$K$ projections, and passes ASan+UBSan on 5,403 primitive trials (31,461 stages) and all 431 pinned Wikidata blocks (exact bytes, CRC, and $K$-cores). On Fibonacci $F_{22}$ it cuts visits 5,473x (119.83M to 21,893) and rank calls 5,475x.
- **Rank attribution & pure elimination (`A2_cached_global`):** 87.3% of `bdf6d1ed`'s 110.43M rank requests on the 233 large Wikidata blocks were not from global sweeps (`expose` 74.02M, `coincide` 21.21M, `first` 1.22M). Carrying `(lu, fu)` + `twin` + single-$F$-strip zero-rank projection + skipping redundant unsplit-glue `expose` eliminates **93.66%** of all rank calls (110.43M to 7.01M), **90.44%** of duplicate full-match offers (13.33M to 1.27M), and **22.6%** of paired construction wall time (7,214 to 5,582 ms).
- **Elimination vs moved cost on Wikidata (`A5_fwatch_dense` vs `A2_cached_global`):** `A5` eliminates all 3,722 global waves, -53.0% gap visits (27.17M to 12.76M), -50.3% directory probes (60.58M to 30.08M), -49.0% failed path checks (10.84M retries to 5.53M reparks), and reaches 6.38M rank calls (-94.22% vs `B0`), **but moves** coordination into 10.41M watch inserts/removes + 2.05M $w>1$ range queries (8.44M probes, 57.8% empty), making `k2+` +35.6% slower than `A2` (2,528 vs 1,865 ms paired median) because Wikidata averages only 16.0 waves/block and 3.80 contractions/head. Compact hash-table `Directory` (`A4`) saves 40.5% directory RAM (7,255 to 4,319 KiB) at 305.91M hash probes.
- **Evaluator handoff:** Full closure ($K=5$) hands one 100%-live binary SLP per block (16.60M rules, 12.63 B/rule, max depth 283) with **95.87%** of BWT bytes under 1.63M shared rules (9.82%) and zero exterior walk; early stop at $K=3$ leaves only 719,501 live slots (0.343% of $n$).
- **Paid Open comparison (VM screen, 1T):** Shipped `Open` decodes `wiki_431.bz2` (incl. scan+MTF+I/O) in 980.78 ms vs `A2` 11,077 ms (11.3x, excl. scan+MTF; naive bytewise `spell+rle1+crc` alone is 5,495 ms).
**What changed:** Added `research/synthesis/static-slices-local-cut-discovery/` and this delta. No decoder, queue, or claim-text change.
**What's next:** Pair `A2`/`A5` with width-ordered $K=1$ closure (attacking `init+k1` 3.81s and the 7.2 MB dense directory) and shared-rule SLP emission (attacking the 5.5s bytewise `spell` on the 95.87%-shared SLP). No i9 request warranted at 11.3x VM gap.
**Caveats:** VM timing screen only; excludes Huffman/MTF scanning for static-slice arms; no production or i9 speed claim.
**Incidents:** none.
**Utility:** 3 | Quantifies exact rank attribution (-94.2% total), proves and audits exact $F$-side bounded local witnesses (breaking $\Theta(n^2)$ blowup), separates genuine elimination from watch-maintenance cost on Wikidata, and measures the 95.87% shared-rule SLP evaluator handoff.
**Enjoyment:** 5. **Strain:** 2.
**Most enjoyed:** Catching that $F$-side watching eliminates step-$K$ projections and `open_path` rank calls simultaneously.
**Friction:** None.
