# ColumnDirect C1a i9 wall screen: readback at ready 64702cee

**Verdict: VOID** (frozen rule: "text A/A geometric mean outside [0.97,1.03]"). The screen did not measure; this is neither a regression nor a transfer, and nothing about ColumnDirect's wall effect is inferred.

## Evidence
- Attempt `bench-column-direct-transfer/20261203T112345Z-64702ceea98c`: started 11:23:45Z, ended 11:31:50Z with exit 1. The waiter's exit 1 is the readback raising the frozen validity rule inside the run (console tail), not a failure to measure or to bundle.
- Bundle `column-direct-transfer/run-20261203T112350Z.tar.gz` on origin/evidence at d36fe8a50120e21c7ddb828a5064a0dda09423c4 (published 3 Dec 23:16:43Z): 100582797 B, sha256 `09b17112fc98d6a633d0eb0eba17fc2a66f221024626572c7fcbb44708a1097e`, equal to its `.sha256` file and to `receipts/.../evidence.json`. `commit.txt` is 64702ceea98cc99e9d9116c3ed947e8b225f805c; `outcome.txt`/`summary.json` say VOID.
- Reproduced in the cloud workspace with the frozen `research/composition-probes/blockpair-fused-open-scan/transfer.py DIR --readback` from `git archive 64702cee`. It passes source pin, completeness (no missing, duplicate or unexpected sample), byte parity against the reference corpora, finite positive timing/RSS, no fallback, achieved worker concurrency and CPU steal at most 0.5%. It then raises at the A/A gate, as on the workstation.

## A/A controls (8 threads, 5 pairs, aa1/aa0 wall; geometric mean [95% CI])
| corpus | ratio |
|---|---|
| wikidata | 1.019 [1.001, 1.037], inside the band |
| text | 1.104 [0.683, 1.785], outside [0.97, 1.03] |

Candidate/base and RSS cells are not reported: the frozen readback stops before computing them, and any figure from the raw `rows.jsonl` would be a retrospective rescoring of a VOID screen. The raw rows stay in the bundle.

## Disposition
- Claim `column-direct-i9-transfer` done: digest verified and verdict recorded (its `done_when`). The queue row is retired; the `ready/bench-column-direct-transfer` tag stays where it is as history, and the runner never retries an attempted pin.
- No unchanged rerun. The text A/A interval spans 0.68 to 1.79 over 5 pairs, so the noise is in the control itself. A distinct rescue would need a justified change to the measurement design (for example more A/A pairs, or settling between text pairs), registered before data under a fresh pin and budget.
