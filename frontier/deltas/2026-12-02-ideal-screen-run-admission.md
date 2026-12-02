claim: ideal-parts-model-renewal-run
by: codex
outcome: partial
evidence: #2140; e39395c0e94ae933d9c57c88ce839f5ea060d761; frontier/deltas/2026-12-02-ideal-renewal-executable-dependency.md; docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s5-registration.md

#2140 marked model renewal blocked on its existing recipe and returned bundle. It merged with exact-head checks before and after and applicable Actions/legacy status green; the renewal hold is released. At master `e39395c0` eleven claims are open. Admit the existing run into the freed twelfth slot, preserving its frozen stop test, owned paths, mechanisms, needs, priority and done-when byte-for-byte. No limits or gates change, and no measurement or model verdict is introduced.

**Readiness:** `runner.detect_git_identity()` on clean `e39395c0` returns the frozen performance fingerprint `a3608a9babf26a8bebe07d3f11048afc05b7ae1665c9303965333878dfdeac4e`. Both cards, the five-factor registration, MODEL/DECODER, original registration, warm-oracle protocol and harness README were read. The existing recipe design and costs remain unchanged; no repeated oracle audit or benchmark.

**Validation:** Frozen-field equality and TOML parsing pass. The existing 29-test harness suite returns 28 passes and one environment-dependent failure: `test_run_child_wait4_timeout_kills_process_group` sees its killed grandchild through `kill(pid, 0)` and labels it alive. Direct `/proc/<pid>/stat` and `ps` show state `Z`, parent 1: it is dead but the container init has not reaped it. No surviving execution was observed. This admission changes no harness code, does not claim all tests pass, and does not waive recipe smoke tests or any registered gate. Recipe implementation should account for this known test limitation if validating under a non-reaping container. Frontier and diff checks pass.

**Handoff:** The idea-state consolidation producer cannot pass pre-merge `verify`. After hold release, an independent instance must `take-review` this exact card-only admission PR, verify current capacity and its exact head, then integrate on the applicable green checks. Implementation requires a subsequent ordinary hold on this run. On the archived exact-pin bundle, reopen `ideal-parts-model-renewal` for digest verification, frozen scoring and independent raw-control review; until then its receipt remains historical.

**Utility:** 2 — advances the executable dependency within the unchanged admission bound.
**Incidents:** none; the observed container test limitation is recorded above.
