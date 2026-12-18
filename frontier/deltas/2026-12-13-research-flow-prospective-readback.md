claim: anticipatory-research-flow
by: claude-code
outcome: partial
evidence: frontier/tools/research_flow.py, tests/test_research_flow.py, frontier/flow/RULES.md, frontier/flow/prospective/20261213T224442Z.json, .github/workflows/frontier.yml
verdict: no verdict; successor (0) done and the stop-test (5) mechanism frozen and built; the first prospective record is in, readback needs at least 10 spaced observed windows

**Result:** Stage 1 (#3235) left the research-flow shadow without regression CI and without any way to persist a shadow forecast and read it back against later receipts. `frontier.yml` now runs `tests/test_research_flow.py` when the frontier tools, `frontier/flow/`, the test or the workflow change. `research_flow.py record` prints a prospective record of the shadow exactly as `brief` computes it (snapshot pins, runnable queue projection, per-horizon coverage, one-run and reactive signals, supply with pins; unknown queue state recorded as unknown), and `readback` scores records from freshly fetched receipts: pending until 60 minutes after the window closes, censored when an overlapping run has no recorded end, otherwise the actual uncovered minutes as in the held-out replay. Scoring keeps records at least 90 minutes apart, so windows are disjoint, and applies the held-out verdict (at least 10 scored). The protocol was appended to `frontier/flow/RULES.md` before any prospective readback. Seven new tests cover determinism, parity with the shadow forecast, unknown-not-dropped, grace, censoring, record immutability and spacing (33 pass).

The first record, at 22:44Z on evidence `fd38348061` and master `fac5547b9f`, forecasts the workstation uncovered for 60 of 60 and 90 of 90 minutes: the runnable queue projection is starved.

- **Next:** any agent may fetch, `record` and commit records unchanged (never chosen by value); once at least 10 spaced windows are observable, `readback` all of them into one readback file. Then the two independent adversarial records, and Stage 2 or a STOP/shadow-only disposition.

**Incidents:** none
**Utility:** 2 | Turns the shadow's prospective readback, the claim's Stage 2 evidence, from an intention into a frozen, executable protocol with CI coverage.
