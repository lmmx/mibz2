claim: result-to-release
by: claude-code
outcome: partial
evidence: origin/master afa503ec; live `result_to_release` projection at that head lists `decoder-composition` and `explore` as `unknown: ambiguous recipe join (...)` (10 and 3 recipes, including bench-osf-adopt-i9) and has no line for done `decode-parallel-prefault-output`; frontier/tools/frontier.py `_claim_recipe` (`\b` join) and `result_to_release` (`if status in ("done", "dropped", "idea"): continue`)

**What was asked:** `take one` with the owner's research-to-production preference (#3288), thread (f): find out why result-to-release did not carry 0a276e1a and the OSF pool forward ("ambiguous recipe joins and terminal research claims with outstanding production work"), and repair the existing mechanism.
**What I found:** both causes are in `result_to_release`. (1) The `\b` regex treats `-` as a word boundary, so a programme id names each of its investigations' queue rows. The programme becomes one fail-closed unknown item, and every investigation run behind it loses its own line. (2) A `done` claim is skipped before any production check, so a completed research claim extinguishes its production obligation, the opposite of the owner's decision of 14 December.
**Decision:** reopen `result-to-release`, narrow `owned_paths` to `frontier/tools/frontier.py` and `tests/test_frontier.py`, and correct `performance-tradeoff-pressure` (reopened by #3289) to `blocked` behind #3295. That claim now carries its fix, so it must not attract duplicate work.
**What's next:** under the ordinary claim, once `frontier.py` is free of the live `anticipatory-research-flow` hold: programmes never join by name; investigations join through their frozen cooperative registration; `_names_token` for ordinary ids; a done card's declared `successor` keeps an advisory line until it is terminal; `decode-parallel-prefault-output` declares `decoder-composition--whole-output-first-touch-production`. An implementation with fixtures r2r-11/12 is preserved on origin at `frontier/r2r-programme-join-terminal-successor`.
**Caveats:** metadata only; no code changed in this PR.
**Incidents:** none
**Utility:** 2 | Makes the owner-named stranded result visible through the existing projection and removes two false unknowns from every brief.
