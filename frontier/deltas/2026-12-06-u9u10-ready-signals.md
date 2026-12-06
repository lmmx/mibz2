claim: decoder-composition--u9-u10-i9-transfer
by: claude-code
outcome: partial
evidence: research/composition-probes/u9-u10-i9-transfer/README.md; ready/bench-u9u10-{wiki,text,runs} at 79c87a3214edadced5a6e0ce80297e36c86ac48f

The three U9/U10 cooperative i9 panels (#2506) are now runnable: their ready tags point at the
reviewed, green pin 79c87a32, set by manual `run-signal.yml` dispatch after the scheduled
reconciler refused every request on the head (expired lease, then the zero-job
`pull_request_target` startup_failure that now affects every PR head; #2551). Queue rows were
already on master. No data yet. Next action: read each bundle through its
`evidence:<recipe>@79c87a32` continuation, verify its SHA-256 and score it with `score.py` under
the frozen PROTOCOL.md. The workstation suspends when idle, so the runs start once it is next woken.
