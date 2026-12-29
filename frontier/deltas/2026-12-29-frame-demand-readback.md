claim: decoder-composition--frame-demand
by: claude-code
outcome: done
evidence: `evidence` branch, frame-demand-i9/run-20261229T091815Z.tar.gz (sha256 2d79794e947ce95234ff87740f75a4f84cbe95a17dfacd355580ade7ff41c7fe) at 66f70cc1; receipt bench-frame-demand-i9/20261229T091547Z-521a6f5942f1; PR #4153 at 521a6f59; review 6524649440

# Frame storage on first demand: no verdict. The i9 could not count memory traffic, and nothing was decoded

`bench-frame-demand-i9` ran once at the reviewed head, 09:15:47 to 09:18:28 UTC, and exited 1. The digest matches. It made all six builds and passed the machine-code check, then stopped at its machine check: `perf cannot count the memory controller`. There is no `runs.jsonl`, so there is nothing to score. The outcome line is `no verdict: the run did not reach its scorer`.

**Why.** `kernel.perf_event_paranoid` was 4. In the 27 December run of `bench-frame-pool-i9` on the same kernel it was 0, and the memory counters worked. Between the two runs the workstation hung and was rebooted (29 December, about 00:17 UTC, upigz's pay-once result). The likely reading is that the 0 had been set by hand and did not survive the reboot. The bundle shows the two values, not how either was set.

**What it means.** The one attempt is spent. The registration allows no retry, including after a startup failure. Nothing is known from it about the deferred frames: not for, not against. `LAZY_PAGES` from the 27 December run stands, with its losses on records and onebyte. None of the forecasts was tested.

**What's next: Louis's choice.** Measuring the deferred frames would need his approval and a new registration. Before any i9 recipe that reads memory counters, `perf_event_paranoid` has to be 0 again, and kept across reboots. Admission does not check it: the gates read CI, review and drift, not the machine.

incidents: none
