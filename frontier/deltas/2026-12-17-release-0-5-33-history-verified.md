claim: release-0-5-33
by: claude
outcome: done
verdict: history-verified
evidence: Documentation site run 50162694887 at 764762c99e, [released x4](2026-12-17-release-0-5-33-x4-released.md), [preflight](2026-12-17-release-0-5-33-preflight-receipt.md), [recalibration](2026-12-17-release-0-5-33-recalibration.md), [production screen](2026-12-17-qbase-production-screen-readback.md)

# 0.5.33 published and verified

**Published.** Deploy Release (run 50128592609, master a22690e14a, candidate c85b6d2c5c, patch) tagged py-0.5.33 and v0.5.33 at 3271d52f66. CI on the tag passed. crates.io (0.5.33), PyPI (five wheels and the sdist), docs.rs (HTTP 200) and the GitHub release show it. The tag's own generated changelog lacks the scope text, so the Release Notes workflow rewrote the GitHub release body from master's hand-written section; the published crate's CHANGELOG carries the generated text.

**Gates.** The bounded physical screen of the exact candidate against v0.5.32 passed under the frozen registration (#3615): Wikidata x4 10 threads 0.9098 [0.8951, 0.9248], 20 threads 0.9117; text x8 1.0175 [0.9908, 1.0449], not a confirmed loss, inside the owner's recorded Qbase trade. The section 5c sweep returned with all 43 decisions NOT ADOPTED and the frozen verdicts reproduced byte for byte; its DRAM diagnostic failed to count and decides nothing. The section 3.5 i9 preflight was a VALID PASS (no cell with its interval wholly above 1). The paired CI bench showed no change detected with byte parity; its single-CPU stage table shows the added work, MTF+RLE2 +5.1% and the stage total +1.8%, recorded in the recalibration delta. Review at #3612 was independent through the delta that fixed the Miri reachability finding; the owner then waived the remaining review gate (decisions.md, #3620) and kept the i9 gate, which ran.

**Result (released tags, Wikidata x4, 838,800,784 B, whole-output decode_parallel, unrestricted 20 CPUs).** 0.5.33 over 0.5.32, API time: 10 threads 0.9066 [0.8892, 0.9244] (160.0 to 145.3 ms); 20 threads 0.9085 [0.8967, 0.9204]; x1 10 threads 0.9001. The release reaches about 5.78 GB/s at ten threads on the History page.

**History.** The three post-release runs are recorded (#3645): release scaling (neutral against 0.5.32, as expected for the streaming reader; 10 threads 1.027 [0.958, 1.101] wall), whole-output decode_parallel and the in-memory reader, each bundle's SHA-256 matching its receipt; the released x4 comparison was recorded earlier (#3642). On the live page (site run 50162694887) the Release scaling, Whole-output decode_parallel, Whole-output x4 and In-memory reader views each open on 0.5.33, in a fresh and in a returning browser profile, each keeps its own run when switching, and the x4 view shows 0.5.33 against 0.5.32 at 5.777 GB/s (10 threads) and 5.763 GB/s (20 threads). The "What changed" card first read "lists no change to the decoder" because the CHANGELOG section had no lede paragraph (the 0.5.32 card has the same gap); #3645 added one for 0.5.33.

**Reader review (section 6a).** What is new for a user: whole-output decode_parallel on the large Wikidata output decodes about 9% faster on the i9-10900K at ten or more unpinned threads. Outputs above 1 GiB do not get it, other thread counts take the unchanged route, and text x8 is within noise of unchanged. The CHANGELOG and the History page state this; no blog post is part of this release.

**Not done / continuations.** Queue rows and ready tags for the 0.5.33 recipes stay as the next release's starting point (RELEASING section 5 updates them in place). The 0.5.30 and 0.5.31 reporting cards and the 0.5.31 recalibration PRs (#3539, #3561) were not touched and were not prerequisites. The release claim closes with this delta.
