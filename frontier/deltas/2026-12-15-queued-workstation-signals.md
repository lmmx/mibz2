claim: queued-workstation-signals
by: codex
outcome: done
evidence: #3448, #3450, #3454, actions/runs/49541379632, bench/test_run_requests.py

With one writer active GitHub displaced the one pending manual signal.
Run 49541379632 for #3429 had runner ID zero and no steps. There was no
tag or attempt. Fresh admission checks preceded the successful dispatch.
The five independent rows on #3450 passed combined confirmation at
2fe7687c1e1785c9e96d69da08620c31b8f34157 behind 0.5.29.

| PR | Ready run | Pin prefix |
|---|---|---|
| #3431 | 49540583925 | 45b48404ee0f |
| #3432 | 49540875781 | b526d66b75b4 |
| #3429 | 49541875566 | 1827a6b3ec8f |
| #3430 | 49542282250 | a5ae4b37e3a9 |
| #3437 | 49542652631 | 6874d0bf1d92 |

The common tag writer now retains up to 100 pending jobs under
[GitHub's concurrency rule](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency).
A full group can still refuse another job. Keep checking actual tags.
The writer compares the selected row at dispatch and execution, tolerates
unrelated appends, checks completion pins again and leases the tag push.
The release recipe can still move its tag after its references resolve.

Twelve new tests exercise the writer, including an intervening push.
A separate rehearsal ran the workflow script from sparse checkouts
against a disposable origin with the five real pins and their original
grants. All five tags landed locally. No workstation invocation.
The five original experiments each retain their independent evidence
gate and budget. A ready signal gives no performance verdict.
