claim: reconcile-screens
by: claude
outcome: done
evidence: docs/journal/2026-12-18-reconcile-screens.md; research/explorations/reconcile-screens/ (FROZEN.md at c12abef6 before any measurement; bench/, zipq/, results/*.tsv, results/cg/, results/interleave/); decoder pin e1f06c29500b91aaffcb96991ea312517b7a12c8, recordings at 9a5bb2f5, corpora/wikidata.bz2 (82f65ace)

**What was asked:** owner direction, tier 3. Settle three disagreements between Neon (rounds 1 and 2) and #3661, rerunning both methods side by side at one pin, without building anything new.
**What I found:**
- **Backward-search counting.** The two numerators measured different representations. #3661 materialised the move-to-front column (0.40 of a decode) and built twelve full-length bit vectors (0.57). Neon used `runs::front` (0.15) and checkpoints for one query's alphabet (0.07–0.16).
  - The like-for-like single-query count is **0.21–0.31 × `decode_block`** with the scan excluded, which is under #3661's frozen 0.5 bar; with the scan on both sides it is 0.36–0.44.
  - Instruction counts agree: 3.47 against 12.62 Ir per output byte.
  - Neon's 2.98× left the checkpoints out and used a denominator that includes output growth, at a median.
  - #3661's four-pattern contract with four separate tables is 0.597; a union table was not measured.
  - The two routes' counts agree on every block. Against the output, only `\n` differs (+111, the RLE1 count bytes).
- **Two walks on one core.** Neon's `--interleave` changes only the cache simulation and replays each log's latency alone, so it cannot show overlap. It gives +10.6–12.3% at every quantum, including 1. Its +1.1% did not reproduce.
  - #3661's merged zip reproduces at 0.783 (its table: 0.7886).
  - Merged at Neon's quanta the gain is gone at Q = 64 (0.99–1.00), and Q = 512 costs +10%.
  - The two arms answer different questions, and both kills stand.
- **Settlement.** #3661's 36.5 µs is the mean over all 431 blocks, including 197 tiny ones. A full block settles in 68.5 µs (CRC 46.9), about 105% of the latency projector's 65 µs residual, not half. Timing per piece adds only 1.3 µs.
**What changed:** new research/explorations/reconcile-screens/ (harness, a copied `xform` with `zipq`, raw tables) and the journal note. No src/, gate or queue change. The frozen verdicts in both journals are not edited; the note supersedes their figures by citation.
**What's next:** run-level backward search for a query at a time is the cheapest exact counting route measured on the VM. Neon's C3 i9 rule (≥ 2.5× `parallel_slice` + `memmem`) is the next test, under a claim of its own. Settle fusion should be priced from 68 µs a full block.
**Caveats:**
- VM only, one thread. The scan is timed once a block, so it is noisy.
- Neon's arms were reconstructed from its journal. Its 185.6 ms numerator and 308.1 µs interleaved figure were not reproduced.
- The first run of the 32-byte-aligned build's settlement measured 104 µs; two repeats gave 69 µs (VM noise, disclosed).
- Predictions P1a, P1c and P2a failed, as recorded in the note.
**Incidents:** none
**Utility:** 2 | corrects three premises later claims use; reopens backward-search counting with a measured route under the frozen bar
