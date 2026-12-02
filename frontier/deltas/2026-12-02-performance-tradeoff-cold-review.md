claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: master b7f148af (classifier from #2293, 83d71f3e); tests/test_performance_tradeoff.py (44 -> 50 tests); `performance_tradeoff.py replay tests/fixtures/performance_tradeoff` output unchanged for #1819 and #2274

**What was asked:** done_when items (2) CI coverage and (3) an independent read of the
classifier's authority and gate semantics before activation. A different session from the
author read the code, the fixtures and PERFORMANCE-POLICY §2/§2a.

**Authority holds.** The module is inert: no subprocess, network or file writes, and nothing
imports it. It only returns advisory dispositions. The §2a authorisation is keyed to one exact
candidate, its cells and its `max_ratio`. The 5-10% band routes to an assessment that applies
§2 rule 3's 2x-gain condition, never directly to admission.

**Three fail-open gate paths, fixed with tests that failed first:**
1. The trade-off veto matched cells to every failed gate, including a failed `gain` gate. A
   primary cell spanning parity could become the "isolated secondary veto" and set the routing
   ratio. The veto now uses only secondary-timing gates on secondary corpora.
2. `_screen` dropped declared controls before testing primary harm. #2274's adapter declares
   text/1 and wikidata/1 as controls, so an established primary slowdown there was ignored.
   It is now `unknown`: either instrument bias or genuine harm.
3. Gate kind ignored corpus class. A "secondary" timing gate or loss row on a primary corpus is
   now `other`, which fails closed; in the escalation class it is `unknown`, not `none`.

**Observations for activation (unchanged here):** `load_manifest` ignores
`context.dispositions`, so the live observer must supply them from durable records. The SHA-keyed
authorisation would send a rebased §2a candidate above 1.10 to `needs_louis`. That is narrower
than §2a, and widening it is the owner's reading to make. The fixture's blocker
(`segmented-scratch-decoupled-flush-rescue`) is `done`; the live hook must read current holds.

**What changed:** the fixes and six tests (50/50 pass); frontier.yml runs the suite on input changes.
`owned_paths` gains `.github/workflows/frontier.yml`, which no live hold owns.

**What's next:** the brief hook in `pressure_relief.brief_lines`, once `bootstrap-recovery-admission`
(#2291) releases that file. Then one focused read of the hook and these tightenings by a
different agent.
**Sensed:** I lost the draw for take-review #2253 (overlapped a live hold) and for
segmented-scratch-rss-trim-rescue (another session).
**Incidents:** none
**Utility:** 2 | Closes three fail-open paths in a P1 sensor before activation and puts its suite under CI.
