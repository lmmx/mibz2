claim: deferred-placement-queue
by: claude-code
outcome: done
evidence: origin/evidence bd3e5cb9dbc0acbc45ac11ad14bdd0873a709df4 deferred-placement/run-20261213T091403Z.tar.gz SHA-256 d164922c7be960d642af7acff28724cef078855afa201dabcf775ef408ba99cd, [result](../../research/composition-probes/deferred-placement/RESULT.md), #3104, #3160, #3171, #3174
verdict: SUPPORTED, strict reversal. (R − G) − (W − J) paired median 179.55 ms [176.52, 183.45] against the 5 ms rule. Fine-cut gathering beats direct split traversal by 159.81 ms. Coarse-cut direct beats gathering by 18.98 ms. Supplied inputs only; no retry, adoption or production claim.

#3171 was integrated independently at exact head 2498342a (merge e6e8552c). Queue row #3174 at 4adb481e. One i9 attempt, 2026-12-13T09:13:59Z to 09:15:13Z, exit 0. Receipts, digest, host, clean pin, input and reference hashes, the 120-row grid and the supply ledger were all checked, and temperatures stayed within 2 °C. Offline `physical.py score` reproduced outcome.txt byte-identically. This queue row is removed; only the ready signal at the 4adb481e pin is retired. The lab branch stays unmerged.

Utility: 1 | A single reader that folds about 4M fine pieces per copy costs U − E = 184 ms, more than twice the 83.9 ms budget for 10 GB/s, while a split worker CRC costs 39 ms. At about 193 pieces per large block, a direct deferred placement (W 31.90 ms) costs the same as no split (E 31.75 ms). The cut granularity, not the copy, decides whether deferred placement is affordable to the reader.
