# Cadence validation recovery

The first CI-status read for #2465 returned GitHub HTTP 503. No merge followed
that unknown result. A later fresh read returned exact-head validation success;
the before/after merge checks passed at 4ed704b90bb4bd0783cc1ce715f720eb7d112ae2.

At #2466 head 03940783c87c1e1ceb04d27879a70117f6ab9c99, frontier check job
144373698590 failed in the project check: "incident reports are immutable and
receipts never deleted (M)". Class A: I had appended the status-read incident to
an already merged incident. Restored that file byte-for-byte and recorded the
new event here instead. No gate was bypassed. Pre-commit and typing had passed;
queue submission tests were still running at diagnosis.

The CLI log download was denied by the network proxy at the Actions results
host. The connected GitHub job-log tool supplied the log; no denied command was
retried or network policy changed.

At head 53697100, check job 144375917365 rejected the delta outcome `implemented`
(the schema accepts done/partial/blocked/dropped). Class A; corrected to `done`.
Local plain check had not validated the PR-only delta schema; use PR-event validation.
