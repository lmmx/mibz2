claim: explore--open-buffer-zero-fill
by: claude-code
outcome: done
evidence: research/explorations/open-buffer-zero-fill/LOG.md; research/explorations/open-buffer-zero-fill/ab_raw.tsv; research/explorations/open-buffer-zero-fill/findings.tsv

**What was asked:** whether the Open route's per-block zero-fill of its walk buffer (`src/open.rs:394`, the unattributed `memset` in the 2 December machine-capacity note) is paid by the shipped workers, whether it is read, and what removing it would save.
**What I found:**
- On the real Wikidata corpus and the shipped lazy OpenCells workers, the fill is only pool warm-up: 0.9 MB at 1T and 5.4 MB at 4T of 209.7 MB (gdb byte counts). The 170 MB fill belongs to the single-thread `decode_block` route, where sub-1 kB blocks clear the shared `ll` scratch. This confirms the same-day open-work-anatomy finding (synthetic fixtures) on the real input.
- The zeros are never read: filling the buffer with 0xA5 leaves the output byte-exact at 2T and 4T.
- `station_balance`, the source of the published W figures, uses that single-thread route with one scratch, so its W includes 169.2 MB of fill per x1 pass that the workers do not pay. A second scratch for small blocks removes the fill exactly. The frozen VM A/B was **inconclusive**: median 0.990, with one pair against. The fill alone costs about 1% of W on this VM. On the i9 it is derived at roughly 2–3% of W, about 3–4 ms of W/8, which is the same order as the reported +6.9 ms pinned 8W worker-bound margin.
**What changed:** investigation record only under `research/explorations/open-buffer-zero-fill/`; no `src/` or instrument edits.
**What's next:** no production lever. The next owner of a station readback should either use the split-scratch W (`wcost.rs` arm B) or carry this bias in the margin. The neighbouring `unrle_in_place` up-shift lever is held by `decoder-composition--rle1-inplace-shift`.
**Caveats:** 4-vCPU VM, no PMU; the i9 figure is arithmetic, not measured; lbzip2 cross-check replaced with `bzip2 -dc` when building the corpus.
**Incidents:** none
**Utility:** 1 | Narrows a known attribution to the shipped path and flags an instrument bias of the same order as a published margin.
**Enjoyment:** n/a. **Strain:** n/a.
