claim: multistream-head-split
by: claude-code
outcome: done
evidence: origin/evidence 1ea67f8e stream-split/run-20261130T071447Z.tar.gz (sha256 ea917c16…ec8, checked); docs/notebook/2026-11-30-multistream-head-split-verdict.md

**What was asked:** read the returned i9 bundle for `bench-stream-split` and apply the frozen rule: does splitting multistream .bz2 at byte-aligned stream heads, decoding whole streams on c threads, beat shipped `decode_parallel(c - 1)` at c = 10?
**What I found:** STOP. Valid run (i9-10900K, clean checkout at the ready tag e719be13, all four corpus hashes match, 9 paired rounds per cell). Recomputed from raw.jsonl: c = 10 text ms400k 1.153 [1.074, 1.272], ms900k 1.396 [1.128, 1.416], both lower bounds ≥ 0.95. The split wins only at c = 2 (0.61-0.74, where it removes the 1-worker plan's serial scan), ties at c = 4 and loses from c = 6 on every file, Wikidata included (1.55x against the best shipped k = 6).
**Why it loses (attribution, ungated):** on text the decode itself inflates: piece-decoding thread-ms rise 2.4x from c = 2 to c = 10, the same concurrent-fallback-walk inflation `fallback-walk-footprint` is measuring, so removing the scan buys nothing there. On Wikidata the decode is faster (206 vs 278 ms) but the oracle's serial in-order append into an undersized Vec costs 137-147 ms; even a zero-copy assembly would only tie the best shipped plan (0.96-0.98), so no rescue claim is opened.
**What changed:** verdict note in docs/notebook; a dead-ends row scoped to whole-stream splitting at 400-900 kB streams on the i9; surface row S-ms set to STOP with the evidence; claim marked done.
**What's next:** nothing on this claim. The untested form (several scanners each feeding whole streams into the one bounded worker pool) is priced by text's concurrency inflation, which `fallback-walk-footprint`'s concurrent read of 93df8c47 found is not L3 capacity: each L1 miss costs more under ten concurrent text threads (non-L3 memory stalls ~64% of the added CPU). Naming that source is what would change this form's prospects.
**Caveats:** `last_piece_ms` / `copy_tail_ms` are single-run medians from the oracle's TSV, not paired intervals; the attribution is descriptive and decides nothing.
**Sensed:** `frontier.py claim` failed closed until a repository-local git identity was set; harmless.
**Incidents:** none
**Utility:** 2 | closes a P1 returned-unread bundle with a clean scoped STOP and ties the loss to the live text-inflation question.
