claim: decoder-composition--pool-osf-vs-shipped
by: claude-code
outcome: done
evidence: origin/evidence:pool-osf-vs-shipped/run-20261214T015457Z.tar.gz (SHA-256 7650467eb6eda517f1acdd45a4375699183b9ac317ff133a2e64df234758ff38), receipts/bench-pool-osf-vs-shipped/20261214T015452Z-aafed4f16302/, pin aafed4f1630275b3bb95f74940b649a65993d7e7, [result](../../research/composition-probes/pool-osf-vs-shipped/README.md#result-read-back-14-december-2026-frozen-rule-applied-unchanged)
verdict: VALID, PORT-WITH-DISPATCH(threads,size). The pool with OSF beats the shipped decoder at 10 threads on Wikidata ×4 (PL/SHL 0.8445 [0.8316, 0.8577], 131.8 against 155.0 ms, 6.36 GB/s) and ×1 (0.8051, 6.01 GB/s) at 1.01–1.04 peak RSS, and loses at 4 threads (1.48, 1.39) and at 20 (1.25, RSS 1.71).

**Checks:** receipts read (exit 0); clean i9-10900K; bundle SHA-256 verified; 240/240 children succeeded in 627 s against a 3000 s cap; one output hash per corpus across every arm and cell; every pool child's candidates equal its blocks, so no unseen fallback. The frozen scorer at the pin, re-run offline from a clean worktree, reproduces `outcome.txt` and `score.json` byte for byte; 12 scorer tests pass. No rerun.

**Reading:** the children's own plan records show the core budgets were matched by request only. At 10 threads the stream runs 8 workers plus a scanner thread and the pool 9 workers, the same budget. At 4 the stream runs 4 workers plus its scanner against the pool's 3. At 20 the stream stays at its measured 8 while the pool runs 19 on SMT siblings (CPU 1.27, RSS 1.71). Neither loss is a size effect: ×1 at 10 threads is the largest win. The frozen verdict stands; this decides only where the dispatch line goes.

**Production route (owner direction #3311, item 1):** the pool in `decode_parallel` (and Python `mibz2.decompress`, which asks for 20 threads on the i9), with nine workers wherever `StreamDecoder::new` would build the measured unpinned eight-worker cell, the shipped decoder everywhere else. That is the configuration measured faster at both sizes. At 20 threads asked it is the same decoder as at 10, not the 19-worker pool that lost. `BzReader` streams its input and keeps the shipped decoder. The whole-`Vec` contract was not measured here, and the change is a default-path dispatch and output-assembly change, so it needs the §2c physical transfer screen at that contract, composed with master's `decode_parallel` assembly (#3294 if merged first), plus CI's paired bench and an independent C6 review. Carried by the production investigation `decoder-composition--pool-osf-production-dispatch`.

**Queue:** the completed `bench-pool-osf-vs-shipped` row is removed and its run card `pool-osf-vs-shipped-i9-queue` marked done; the bare ready tag waits for the guarded batch `retire`.

Utility: 3 | Decides the pool's production route from a matched physical comparison, and shows that its two losing cells are core-budget artefacts rather than a limit on the mechanism.
