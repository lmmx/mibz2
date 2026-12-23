# Read the one i9 attempt

Use the diagnostic checkout with this readback helper after the evidence continuation
becomes ready. Fetch the evidence branch, the reviewed recipe pin and complete history
for the archive. The helper reads local refs only. It checks the three receipts for a
single attempt, archive commit ancestry, sidecar and receipt digest, member identities,
toolchain, code pins, cell and time limit. It reruns the original scorer and requires
the archived score and disposition to match.

```sh
git fetch --no-tags origin +refs/heads/evidence:refs/remotes/origin/evidence
git fetch --no-tags origin refs/pull/3437/head
d=research/composition-probes/pool-ideal-delivery/readback
python3 "$d/test_receive.py"
python3 "$d/receive.py" target/pool-delivery-readback
```

On success `review.json`, `normalized_rows.jsonl` and `score.json` carry the exercise
into independent raw-control review. The matrix describes the public in-memory reader
and its own factors. The existing streaming receipt has a different route and cannot
be renewed from this comparison. The helper makes no model attestation, adoption or
release change. A missing receipt, failed run, bad digest, or different score calls for
inspection and preservation of the original outcome. Never rerun a consumed attempt.

For a terminal failure with all three receipts and an archived bundle use
`python3 "$d/receive.py" --inspect-failure target/pool-delivery-failure`.
This separately checks the failed exit, exact pin, receipt and archive digests.
It accepts an incomplete grid only to record surviving files and row counts in
`failure.json`. No score or review package is generated. For a missing bundle
follow the evidence recovery procedure before any interpretation.
