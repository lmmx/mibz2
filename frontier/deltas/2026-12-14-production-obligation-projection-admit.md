claim: production-obligation-projection
by: claude-code
outcome: done
evidence: master bee9c2e0; `frontier.py brief` on bee9c2e0 prints `UNKNOWN: trade-off reader unavailable (AttributeError)`; reproduction: loading frontier/tools/performance_tradeoff.py through importlib.util.spec_from_file_location + exec_module without a sys.modules entry raises AttributeError in dataclasses._is_type (`sys.modules.get(cls.__module__)` is None); #3221 (activation, merged bd236314 13 December 18:39Z); docs/journal/decisions.md 2026-12-14 (#3288)

**What was asked:** take one under the owner's 14 December research-to-production direction, thread (f): find why the existing trade-off and result-to-release projections did not carry the whole-output first-touch candidate 0a276e1a forward, and repair them.
**What I found:** the trade-off section has read UNKNOWN on every brief since it was activated. The hook in `pressure_relief.brief_lines` loads `performance_tradeoff.py` without registering it in `sys.modules`; the module's dataclasses, under postponed annotations, then crash on import. The unit suites import the module normally, so CI stayed green. Even when loading, the hook classifies only four hand-pinned fixtures, so a new §2b auxiliary-only result such as #3255 is never enrolled. The parent card `performance-tradeoff-pressure` is `done`, and `claim` refuses `done` cards even with `--consolidate`, so its unmet done_when had no acquirable route.
**Decision:** admit a narrow successor card at `open` (priority 1, within `max_open_claims = 25`) owning only the trade-off module, its fixtures and the brief hook, with three bounded slices and a frozen stop test.
**What changed:** this card and delta only. No code, gate, verdict or authority change.
**What's next:** `claim production-obligation-projection`, then slice (1), the loader fix with a regression test that exercises the real hook.
**Caveats:** `pressure_relief.py` is also listed by other open cards; none holds it live at 00:40Z (sensed-remedy-single-acquisition released, PR #3239).
**Incidents:** none
**Utility:** 2 | makes a blind P1 projection acquirable for repair under the owner's direction.
