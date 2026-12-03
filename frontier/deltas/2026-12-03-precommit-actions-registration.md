claim: none
by: codex
outcome: partial

**Changed:** Restore #2426's existing exact-head claim card to the shared frontier so its released contribution can enter ordinary independent integration. The card is byte-identical to `9a7992fd8bc4a0d24c5215eab73a2e6d64544586:frontier/claims/precommit-actions.toml`; no implementation, admission rule or acceptance gate changes.
**Evidence:** The authoritative `hold/precommit-actions` lease fetched on this checkpoint names the original base `c6cc263557b84b3f36c4556d7ed4752499cdf890`, session `b10e8bb378f4`, and `released = true`. Master lacks the card, so ordinary integration reports an unregistered claim. #2426 has a complete implementation and pending failed frontier checks to diagnose; its exact-head all-files hook job passed.
**Next:** After this record integrates, independently acquire #2426 through `take-review`, diagnose its exact-head failures and preserve required gate review. `pressure_relief.py` remains reserved by bootstrap-recovery-admission and is excluded.
**Validation:** `frontier.py check`: zero errors and warnings. No benchmark repeated or frozen verdict changed.
**Utility:** 2 — makes an existing concrete CI repair acquirable without new infrastructure.
