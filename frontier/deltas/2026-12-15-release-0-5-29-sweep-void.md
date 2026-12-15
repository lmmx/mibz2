claim: release-0-5-29
by: claude-code
outcome: partial
evidence: recalibrate-0529/run-20261215T110558Z (evidence branch; sha256 37409f3cf52f123dfc866922d6e3097239edd7ddde0744a3f5b7477c486c6560; pin 6245adca3ec9111deb1b8f84175bfdf337efe5b9; decoder dc53aebfd981); repair bench/recalibrate-0529 9ed0a3f8; paired Benchmark run 49532435366 (master 3746a0d against v0.5.28 233673b9)

**What was asked:** the §5c worker-count recalibration for the 0.5.29 candidate.
**What I found:** the first sweep ended exit 0 but is **VOID in every family**: `pinned-verdict.txt` (288 problems), `unpinned-verdict.txt` (286) and `dispatch-verdict.txt` (864) all report `unknown arm ... (in this build of the harness)`. The recipe used `mibz2-oce-*` (a 0.5.25 harness hunk never merged to master) and `mibz2-dp-*` (never implemented). The DRAM diagnostic also failed (`counters.py` rejects `--events imc`); it decides nothing. No verdict, no adoption, no retune.
**What changed:** nothing in production. The repair is on `bench/recalibrate-0529` at `9ed0a3f8` (oce arms added, dispatch family dropped and declared NOT RUN in `docs/journal/2026-12-15-recalibration-0529-r2-registration.md`); `ready/bench-recalibrate-0529` re-signalled there. It runs after the §3.5 preflight (started 12:08Z, ETA 13:08Z).
**§3.2 paired Benchmark (CI runner, AMD EPYC 9V45, 4 cores):** master `3746a0d` (src identical to the pin) against v0.5.28: every output hash equal; no cell slower beyond its interval; faster: wikidata 4T −2.6%, pattern 4T −6.6%, text 4T −4.6%, random 2T −4.1%, records 2T −3.9%; peak RSS lower on random, records and text (−3% to −12%).
**What's next:** read back the preflight and the repaired sweep; the dispatch-family question (arms to build, or accept NOT RUN with the named risk) is with the owner; then Deploy Release.
**Caveats:** this CI Benchmark is not the §3.5 gate. The first run's hour of i9 time produced no evidence; the harness check was missing from the first registration.
**Incidents:** none
