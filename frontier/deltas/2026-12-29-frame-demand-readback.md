claim: decoder-composition--frame-demand
by: claude-code
outcome: done
evidence: `evidence` branch, frame-demand-i9/run-20261229T091815Z.tar.gz (sha256 2d79794e947ce95234ff87740f75a4f84cbe95a17dfacd355580ade7ff41c7fe) at 66f70cc1; receipt bench-frame-demand-i9/20261229T091547Z-521a6f5942f1; PR #4153 at 521a6f59; review 6524649440

# Frame storage on first demand, first attempt: setup failure, no verdict. The i9 could not count memory traffic, and nothing was decoded

`bench-frame-demand-i9` ran once at the reviewed head, 09:15:47 to 09:18:28 UTC, and exited 1. The digest matches. It made all six builds and passed the machine-code check, then stopped at its machine check: `perf cannot count the memory controller`. There is no `runs.jsonl`, so there is nothing to score. The outcome line is `no verdict: the run did not reach its scorer`.

**Why: a setup failure of the machine, not of the candidate.** `kernel.perf_event_paranoid` was 4. In the 27 December run of `bench-frame-pool-i9` on the same kernel it was 0, and the memory counters worked. Between the two runs the workstation hung and was rebooted (29 December, about 00:17 UTC, upigz's pay-once result), and Louis confirmed that the reboot reset the setting.

**What it means.** That attempt is spent, and it says nothing about the deferred frames, for or against. No arm was decoded, counted or timed, so no result was seen. `LAZY_PAGES` from the 27 December run stands, with its losses on records and onebyte. None of the forecasts was tested.

**What's next.** The registration allows no retry, including after a startup failure. On 29 December 2026 Louis restored counter access and authorised one fresh attempt at the same reviewed candidate, with unchanged measurement and acceptance gates. The queue runner never repeats a commit it has attempted, so the attempt runs from a new commit that carries the same recipe files byte for byte, with its own review and CI (claim `frame-demand-repeat-i9-queue`). Admission reads CI, review and drift, not the machine: any recipe that needs memory counters should have `perf_event_paranoid` checked after a reboot.

incidents: none
