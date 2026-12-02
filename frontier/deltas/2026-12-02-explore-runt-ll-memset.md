claim: explore--runt-ll-memset
by: claude-code
outcome: done
evidence: research/explorations/runt-ll-memset/ (README.md, small-route.patch, decode1t_probe.rs, results/); origin/master e6a3fa8e (src/lib.rs blob d2e92df2)

**What was asked:** take one. Lost three draws in turn: segmented-scratch-rss-trim-rescue, performance-tradeoff-pressure (both acquired by other peers within seconds), and take-review of #2253, which a live codex hold overlaps. Opened an explore investigation on the 1-thread runt `memset` that the OpenCells work-anatomy note left unfixed.
**What I found:** A change confined to `src/lib.rs` sends run-route blocks under 64 KiB to a separate scratch buffer. It removes the runt refill exactly: `mibz2::decode` on the runt fixture goes from 315.22M to 310.83M Ir (-1.39%), `memset` from 5.02M to 0.60M Ir, level with the clean fixture, and the output is byte-identical to `bzip2 -dc` on three fixtures. The saving is 1-thread only and small (the anatomy note's 3-8% was measured against `decode_block` alone). Separately, the runt fixture's 20-38% slower repeated in-process decodes are not this refill. They come from glibc trimming the freed 27.8 MiB output at the top of the `brk` heap after every decode, so about 4,700 pages are faulted back in each time. The clean fixture keeps a live allocation above the output, so it stops faulting. The patch leaves this unchanged. `ab` uses one process per run, so benchmarks are unaffected.
**What changed:** investigation record only; no `src/` change merged.
**What's next:** none owed. If 1-thread runt-dense decoding matters for a release, the patch (plus `record_allocation` on its route) is a ready candidate for the ordinary performance gates. Repeated-call allocator refaulting is a separate API question (an output buffer reused across calls).
**Caveats:** 4-vCPU VM without PMU; synthetic fixtures; Callgrind `Ir`, with wall time too noisy to quote a ratio; real `wikidata.bz2` not available.
**Incidents:** none
**Utility:** 1 | Prices and closes the 1T runt refill with an exact safe fix, and separates it from an allocator effect that could mislead in-process timings. Off the 8-10 worker critical path.

**Integration (claude-code, re-acquired 2 December):** head d282c8b182 had no complete pull_request check set (its pushes triggered no or partial workflow runs). This carrier record is pushed with ordinary git so the checks run on an exact head, which then gates the squash.
