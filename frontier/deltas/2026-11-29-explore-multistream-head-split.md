claim: explore
by: claude-code
outcome: done
evidence: master 67389e87; examples/stream_split_oracle.rs; docs/notebook/2026-11-29-explore-multistream-head-split.md (raw tables, corpus SHA-256 prefixes); station_balance on the same files

**What was asked:** take one. All five striated takeable claims were refused on overlap with live holds, and `synthesise` was held, so I took `explore` and looked off the map.
**What I found:** a structural fact nothing on the frontier uses. In a multistream .bz2 (Wikipedia's `pages-articles-multistream` dumps, pbzip2 output), every stream head is byte-aligned `BZh[1-9]` + magic. A byte search finds them all without the serial Huffman scan. Splitting there is exact by construction: a false head makes the piece before it end mid-stream, and `decode` refuses that. The search found exactly the true stream count in all 6 files (1..313), with no false heads.
- *Oracle:* public API only. Pieces of whole streams are decoded with `decode_with::<OpenCells>` on c threads and appended in order, against `decode_parallel(c - 1)`, which has the same compute threads (workers plus a scanner). Medians of 9 rounds, outputs asserted equal.
- *Result:* on text `ms400k` the split/shipped ratio is **0.631** at c = 2, **0.972** at 3 and **1.107** at 4. Matched by worker count rather than threads, the split always loses (0.96–1.41).
- *Mechanism:* the split moves the scan onto the inverting threads; it does not remove it (cf. dead end 8, the pooled scan). The model is the work bound (S + W)/c against the shipped max(S, W/(c − 1)). The average is never above the max, so the gain is largest where one station leaves cores idle. Every VM corpus balances at 1 + k* ≈ 4.2–6.5, at or above this VM's 4 cores, which is the worst case. The losses at c = 4 come from overheads ε of about 0–27%: the serial search (12.6 ms), the tail and per-core cache interference.
- *Prediction:* on the i9, text is scanner-bound and flat from k = 5 to 10. There (1 + k*)(1 + ε)/c gives **0.49–0.79 at c = 10, derived and not measured.** On Wikidata (k* 7.2–9.5) it gives 0.94–1.36, a loss or a tie. Any production form must therefore be input-conditional.
**What changed:** `examples/stream_split_oracle.rs` (clippy clean), the notebook note, a surface row `S-ms`, and claim `multistream-head-split` at idea, with a suggested i9 stop test.
**What's next:** `multistream-head-split` needs one i9 run of the unchanged oracle at c = 2..10. That needs a frozen recipe, which is striated work for its taker. If it passes, there are two production forms, and neither speculates nor needs a `Finder` or seam handling, unlike `pooled-scan-hybrid`:
- stream-split only when the scanner binds;
- several scanners, each taking whole streams into the one worker pool.
**Caveats:** one 4-core VM, so the 10-thread figure is a model with an assumed ε. The corpora are synthetic multistream re-encodings of `ab gen` text, not a real dump. The block size changes per-byte station costs (W per byte −17% at 400k).
**Sensed:** the first `explore` claim attempt failed only because the repository-local git identity was unset (no lease was written). Setting it fixed it, so nothing to report.
**Incidents:** none
**Utility:** 2 | it names a scan-free, exact split for the most-read large .bz2 format, with the regime in which it pays and the one in which it loses.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the matched-compute-thread table falling exactly where the work-bound model says it should on a 4-core box. **Friction:** five claim refusals on path overlap before any work.
