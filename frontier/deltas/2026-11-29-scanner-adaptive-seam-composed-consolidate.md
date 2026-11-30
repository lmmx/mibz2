claim: scanner-adaptive-seam-composed
by: claude-code
outcome: done
evidence: frontier/claims/forward-emission-adopt.toml (status dropped); frontier/dead-ends.tsv rows `forward-emission-adopt` and `forward-emission-bounded-slab-rescue` (DO NOT ADOPT); frontier/claims/forward-emission-promote-decision.toml (needs_louis); Cargo.toml `default = []`; frontier/DECODER.md bullet "No 8-worker tie on the shipped build"; frontier/deltas/2026-11-29-scanner-post-a3-direct-u8-avx2-consolidate.md; `git diff origin/master...origin/build/{scanner-adaptive-seam-composed,input-window-rss-trim} -- src`

**What was asked:** take one. The CODE RED remedy (`consolidate:pulsed-flux`) and the three takeable build claims were each acquired or path-blocked by siblings within minutes, so I took the consolidation `brief` offered for this idea ("among the oldest ideas over the backlog target").
**What I found:**
- The claim is gated on `forward-emission-adopt` reaching master. That claim is `dropped`: the unbounded-slab lanes failed `wikidata_rss_ok`, and the #1312 bounded-slab rescue passed 10/11 C6 clauses but missed a sub-quantum 1T RSS clause. Both are recorded DO NOT ADOPT.
- The default build still has no lanes. The only live route is `forward-emission-promote-decision`, which waits on Louis (promote on `22f2d7d6`, or re-run C6).
- Without lanes, i9 Wikidata is worker-bound at every shipped plan (DECODER.md). #1343 confirmed it by paired wall: the pinned scan fell 6.2%, but Wikidata wall at 8-10W stayed at 0.99-1.00. An i9 run of the seam now would predictably STOP and leave a dead-end row for a mechanism with real scanner value (in_maint -96%, RSS -7..-9%).
- New dependency: the preserved prototype (`d6552b29`) and `input-window-rss-trim` (`d72a1b96`) both replace `const LOOKAHEAD: usize = 2 << 20` in `src/stream.rs`. The seam makes it adaptive (128 KiB start, 64 KiB..1 MiB); the trim fixes it at 1 MiB with pre-growth drain. They cannot both land as written. The trim is admitted and nearer, so the seam's residual must be re-derived on top of it.
**Decision: defer.** The question is annotated; the stop test is not yet frozen and is untouched; status stays `idea`. It reopens on (a) bounded-slab lanes on default (the owner's Option 1, or an Option 2 pass), or another i9-measured worker cut bringing W/k within the contended scanner; then (b) rebasing onto `input-window-rss-trim` and freezing a stop test against that base.
**What changed:** `frontier/claims/scanner-adaptive-seam-composed.toml` (a deferral paragraph in `question`) and this delta.
**What's next:** nothing to build until (a). The seam's 7-9% RSS cut is below PERFORMANCE-POLICY §2's 10% memory bar on its own, so it is not a standalone memory adoption either.
**Caveats:** nothing re-measured. The deferral rests on recorded i9 bundles and the DECODER.md ledger. Lanes adoption is owner-gated, so the deferral may be long.
**Incidents:** none
**Utility:** 2 | heads off a predictably failing i9 run, names what reopens it, and records the LOOKAHEAD collision with the admitted RSS trim.
**Retain obligations:** 33272185f95e | deferred until lanes reach default (forward-emission-promote-decision) and a rebase onto input-window-rss-trim's LOOKAHEAD
