claim: decoder-composition--pool-adaptive-dispatch
by: claude-code
outcome: done
evidence: origin/evidence:bench-pool-adaptive-dispatch-i9/20261214T150525Z-ed9d7efa0582-batch-0001.tar.gz (final, SHA-256 e3e09cf514c8734519c8945eb1d9a136b4b095cbe829f0b4cdf677a19421ee9d; batch-0000 39b97b8ebe5fb558ae13f600e2cf3f8be8967bcacc8fd222137152ca78e9e172; evidence commit 972cc193), receipts/bench-pool-adaptive-dispatch-i9/20261214T150525Z-ed9d7efa0582/, pin ed9d7efa05829e8a2dff83ed169b76e9de0e6d01, full table in research/composition-probes/pool-adaptive-dispatch/README.md on #3340 at e61a26af
verdict: BLOCK. The whole-block pool, size-gated (8 MiB) and assembled first-touch, against the shipped decode_parallel (first-touch) on the i9 unpinned:
- text ×8 (9.5 MB, above the gate): 1.1271 [1.1083, 1.1462] at 10T and 1.1411 [1.1298, 1.1525] at 20T, at about 1.24× CPU;
- Wikidata ×1: 1.0104 [0.9997, 1.0213] at 10T and 1.0145 [1.0038, 1.0253] at 20T;
- the below-gate A/A guards (text 1.19 MB, random 1.77 MB): 0.99–1.01.

**Checks:** ended exit 0; both batch bundles' SHA-256 verified; frozen score.py from a clean worktree at the pin: verify_grid ok, 384 runs, every hash as registered, so the self-checking arm refused none. No rerun.

**Reading:**
- **Size is not the cause.** The text loss that #3317 showed at 1.19 MB recurs at 9.5 MB, so the gate cannot fix it.
- **On Wikidata, shipped first-touch has taken the pool's place.** Under decode_parallel's whole-Vec contract, wall time is bound by producing 210 MB of fresh output (91 ms either way), not by decoding. The pool's extra CPU (1.05×) and +7–10 MiB buy nothing.
- **The sysfs-free self-check removed #3317's A/A drift.**

**Disposition (frozen rule):** the dispatch is dropped and #3340 does not merge. The shipped decode_parallel stays first-touch alone. Both pool verdicts (#3317, #3340) stand. This closes the owner's 14 December pool recovery (#3336): the proportionate dispatch was built, independently reviewed and measured, and it does not pay under decode_parallel's contract.

**For later work, as distinct investigations and never reruns:**
- delivery is now the bound for decode_parallel: blocks placed straight into the output (placed.rs, research), or lent delivery through BzReader's fill_buf, where #3296's pool won;
- the pool's text CPU cost (about 1.24–1.4× on the same blocks) is a mechanism question.

**Queue:** the completed bench-pool-adaptive-dispatch-i9 row is removed and its run card pool-adaptive-dispatch-i9-queue marked done; the bare ready tag waits for the guarded batch retire.

Utility: 3 | Settles the pool's production route under decode_parallel's contract, and shows that output delivery, not decode, now bounds it.
