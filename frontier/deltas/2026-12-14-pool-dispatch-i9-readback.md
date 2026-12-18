claim: decoder-composition--pool-osf-production-dispatch
by: claude-code
outcome: done
evidence: origin/evidence:bench-pool-dispatch-i9/20261214T110835Z-e7810b5b35c2-batch-0001.tar.gz (final, SHA-256 65774b52ba0afc0e09a4dc9bca46c9720bfc16ace1ecea52b701f087f6a129f3; batch-0000 c0bb4ffd8954e9ffa654a88be98ad85cf28797bac844d8abf35e759e0c1099d7; evidence commit 470e4e98), receipts/bench-pool-dispatch-i9/20261214T110835Z-e7810b5b35c2/, pin e7810b5b35c2a9ebe5188250405b1816613fb11c, full table in research/composition-probes/pool-osf-production-dispatch/README.md on #3317 at 6923cda106c565712bc8269023b18095bf8f570c
verdict: BLOCK. The pool dispatch in production decode_parallel loses on text, a primary corpus, against the shipped decode_parallel at the whole-Vec contract on the i9 unpinned: text 10T 1.1583 [1.1383, 1.1788] and 20T 1.1384 [1.1149, 1.1625], at about 1.4x CPU and +10 to +13 MiB peak. Wikidata gains 0.9416 [0.9201, 0.9637] at 10T and 0.9414 at 20T; random 0.96 to 0.97.

**Checks:** ended exit 0; both batch bundles' SHA-256 verified; frozen score.py from a clean worktree at the pin: verify_grid ok, 288 runs, every hash as registered, so the self-checking arm refused none. No rerun.

**Reading:**
- **The 4T A/A cells drift by about +1 ms** (text 1.053, random 1.051, Wikidata 1.011, inconclusive). That is the candidate arm's own post-decode self-check, `pool_workers` on `Machine::here()`, which reads sysfs. It is instrument cost, not decoder cost.
- **Text still loses about 11% after that.** The input is small (2.4 MB in, a few blocks), and nine workers plus a parallel finder cost more than they return: the size effect #3296 named.
- **Wikidata gains much less than the lent-contract run.** Under the whole-Vec contract it is −7 ms (0.94), against −24 ms (0.845) lent: the delivering thread's serial copy takes most of the margin.

**Disposition (frozen rule):** #3317 stays unmerged at its pin with this scope. 0.5.26 ships without the pool dispatch: first-touch (#3294) remains decode_parallel's path, and the pinned-4 retune is unaffected. The release holder was told before this record.

**Next, each a distinct registration and never a rerun:**
- a size or block-count dispatch threshold, with its self-check outside the timed region;
- the pool's sink feeding `whole::assemble`;
- the owner's post-0.5.26 pool + OSF + first-touch composition (journal 59e0233c).

**Queue:** the completed `bench-pool-dispatch-i9` row is removed and its run card `pool-dispatch-i9-queue` marked done; the bare ready tag waits for the guarded batch `retire`.

Utility: 3 | Stops a primary-corpus regression from shipping in 0.5.26, and localises the pool's production shortfall to small inputs and the serial whole-Vec copy.
