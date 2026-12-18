claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: origin/master bee9c2e0a3; `frontier.py brief` prints "UNKNOWN: trade-off reader unavailable (AttributeError)"; reproduced by loading frontier/tools/performance_tradeoff.py with importlib.util.spec_from_file_location + exec_module as pressure_relief.brief_lines does (dataclasses._is_type: sys.modules.get(cls.__module__) is None)

**What was asked:** `take one` with the owner's research-to-production preference (#3288), thread (f): diagnose why the existing performance-tradeoff-pressure projection did not carry 0a276e1a forward, and repair it rather than build a parallel system.
**What I found:** the claim was marked `done` after #3221, but its done_when ("integrated into ordinary shared-state checkpoints … exposing the actual Segmented scratch remedy or its truthful blocker") has never held on master. The brief hook loads the module without registering it in `sys.modules`; with `from __future__ import annotations`, `@dataclass(frozen=True)` looks up `sys.modules[cls.__module__]` and raises AttributeError at import. The hook's guard turns that into an UNKNOWN line, so every brief has shown nothing. The integration check imported the module normally and so never exercised the hook. A second, independent reason the 0a276e1a auxiliary-only CPU veto (#3255) is not sensed: the manifest is a hand-pinned list of four 2 December items, and nothing adds new results to it.
**Decision:** reopen (`done` → `open`) with this evidence; stop_test, done_when, priority and depends_on unchanged.
**What's next:** the ordinary `claim performance-tradeoff-pressure`: register the module before `exec_module`, add a regression test that drives `brief_lines` through the real loader, then pin the 0a276e1a r1 item if an existing adapter can read its structured scorer output (else a scoped obstruction).
**Caveats:** metadata only; no code changed in this PR.
**Incidents:** none
**Utility:** 2 | Restores a P1 sensor that has been silently dead since activation; the owner named its failure to carry 0a276e1a forward.
