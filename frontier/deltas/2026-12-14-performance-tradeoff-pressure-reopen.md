claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: origin/master bee9c2e0; `frontier.py brief` "Performance trade-off pressure" section; frontier/tools/pressure_relief.py (trade-off loader); frontier/tools/performance_tradeoff.py line 30 (`from __future__ import annotations`) and its frozen dataclasses

**What was asked:** `take one` under owner direction #3288: repair the existing result-to-release and trade-off-pressure mechanisms and find why they did not carry 0a276e1a forward.
**What I found:** The trade-off section has never rendered since activation (#3221). Every `brief` prints "UNKNOWN: trade-off reader unavailable (AttributeError)". The brief loads the module with `spec_from_file_location` and `exec_module` without putting it in `sys.modules`; `dataclasses` resolves string annotations through `sys.modules[cls.__module__]`, which is `None`, so class creation raises. The module's own tests import it normally and pass. With a one-line registration the section renders live: #1819 suppressed (discharged by segmented-scratch-rss-trim-rescue), #2274 suppressed (paths held by the release), #1795 and #2313 unknown. Neither 0a276e1a (#3255) nor the OSF whole-block pool (#3246) appears, because the manifest is a hand-pinned fixture set that new results never enter.
**Decision:** Reopen (`done` -> `open`) so an ordinary claim covers the loader repair, its regression test and the ingestion question. No other field changes.
**What's next:** `frontier.py claim performance-tradeoff-pressure --by AGENT`; register the module before `exec_module`; regression test through the brief's own load path; then extend manifest ingestion through the existing authenticated adapters.
**Caveats:** Metadata only; no tool code changed here.
**Utility:** 3 | The advisory signal the owner asked to repair has been dark since it was switched on.
**Incidents:** none
