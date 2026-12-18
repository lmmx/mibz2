claim: consume-in-worker-cache
by: claude-code
outcome: dropped
evidence: branch research/consume-in-worker-cache (prediction frozen and pushed at 75bf6e06 before timing; CRC-32C fix 207bd0de; VM results and i9 recipe draft e8b2d302); research/explorations/consume-in-worker-cache/ (results/timing.tsv, summary.tsv, exact-*.txt, malformed.txt, ir-per-byte.tsv, simulated-i9-10t.txt); docs/journal/2026-12-18-consume-in-worker-cache.md; PR #3683

**What was asked:** run a consumer (hash, newline index, JSON tokeniser) on the worker that decoded each block, with no whole-output destination, against decode_parallel then the same consumer. Dropped by the owner amendment of 18 December (#3679) into worker-resident-decode. This is the handoff it asks for.
**What I found:** the VM stage was complete when the drop arrived, and all three consumers cleared the floor. At 4 workers on Wikidata x4, cb/baseline is 0.668/0.675 (hash, default/JCC-32B), 0.734/0.731 (newline index) and 0.723/0.787 (tokeniser). Every paired 95% interval is below 0.82, and none of the 36 cells (2 corpora x W 1/2/4 x 3 consumers x 2 builds) exceeds 1.085. The prediction frozen at 75bf6e06 said 0.88/0.89/0.93. Every deliverable is exact on every arm at W 1/2/4 against a sequential reference over libbzip2's bytes. Truncated, bit-flipped, block-CRC, stream-CRC and trailing-garbage streams give decode_parallel's exact error.
- **The win is the absent destination, not cache residence.** The hook with no consumer (cb0) runs at 0.71-0.73 of decode_parallel. The fresh 839 MB output costs about 211k minor faults and 0.43 s of system CPU per decode on the VM (THP madvise).
- **For cheap consumers the lent reader is as good.** Consuming each block on the calling thread after hand-over, with no destination, comes within a few percent of cb for the hash (0.678) and the newline index (0.719).
- **Placement matters only for an expensive consumer.** The calling-thread tokeniser is 1.15x the baseline at 4 workers against 0.72x in-worker. At 1 worker the idle calling thread wins (0.66).
- **Instructions barely move.** In Cachegrind the destination copy is 0.24 Ir per output byte (20.01 vs 19.78 Ir/B whole-process), and the consumers add 0.85, 0.24 and 12.4.
**What changed:** research/explorations/consume-in-worker-cache/ (the record) and the journal entry. No src/ change on master and no gate touched. The i9 recipe is kept as an unqueued draft under i9/, and its just wiring was removed, since the flagship queues its own (R6).
**What's next (for worker-resident-decode):** reuse these, all on master in this directory:
- harness/src/consumers.rs: the three consumers' per-piece kernels and in-order folds, with seam unit tests. The CRC-32C GF(2) shift combine, the newline base offsets, and the tokeniser that accumulates both entry-string assumptions plus the one byte whose escape an entry escape flips.
- The sequential references, and the `check`/`err` exactness and malformed drivers.
- summarise.py (paired ratios and bootstrap intervals).
- The i9/run.sh skeleton (void conditions, bundle, optional uncore IMC).
- The simulated-i9 check (`with_machine(Machine::service_target())`): StreamDecoder::new(10) there is the trimmed lazy workers, not the service core, so a hook in `worker` covers 10 threads.
- hook.patch shows the smallest hook point (after decode and CRC, before `insert_locked`).

Avoid these:
- Don't read the VM gain as cache residence. The lent arm is the control that separates them; keep it in the ablations.
- The callback sees a block before the reader knows earlier blocks are good. A file-order API must not expose consumption past a failing block.
- The VM destination cost is mostly 4 KiB first-touch faults. Expect less on the i9's direct contiguous route.
- Rebuild a GF(2) operator per stripe and you get ~5 ns/B. Use prebuilt tables.
**Caveats:** no i9 run was made. The VM cannot show the 7-10 worker regime, and this harness's streaming arms use the shipped StreamDecoder, not a reused per-worker arena. A pre-timing sizing round's rows (slow CRC-32C combine, fixed before any timed run) are kept and marked not evidence.
**Incidents:** none
**Utility:** 2 | an exact, measured screen of the consumer route with the attribution (destination vs placement) the flagship needs, and reusable consumers and harness
