claim: whole-output-provisioning
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-22-direct-prefault-128k-readback.md; direct-prefault-128k-i9/run-20261222T203020Z; bench-direct-prefault-128k-i9 at 0dab3963ded0d13b81f68b6768cb3692a93da33b
verdict: SLOWER

# Requesting first-call output pages 128 KiB at a time gives no gain on the i9

- **Result (registered rule, one run):** SLOWER. Call time against first touch is 0.9911 [0.9701, 1.0126] on Wikidata x4 and 1.0103 [1.0012, 1.0194] on 1,200 distinct blocks. The margin is narrow and the aligned build is flat, so "no gain" is firm and "1% slower" is not.
- **Block-sized requests** lose again (1.0249, 1.0312), which replicates #3871. 128 KiB beats block-sized on both corpora.
- **Mechanism:** system CPU fell 33 and 46 ms a call, user CPU rose 11 and 33 ms. The predicted L2 benefit did not appear in the counters; offcore store requests rose 1.3 times over block-sized.
- **Closed:** batched page requests on fresh `decode_parallel` output. The VM gain did not transfer.

Next: buffer reuse on repeat calls, a separate question with its own rule (`bench-output-reuse-i9`, #3892). Huge pages for the output remain open.

incidents: none
