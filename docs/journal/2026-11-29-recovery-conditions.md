# Recovery conditions, not predetermined claim identities

29 November 2026. Owner clarification: regulatory laws encode conditions and general mechanisms, not the identity of a transient claim or PR as a predetermined answer. The sensor must derive available relief from fresh durable state, with existing acquisition/authority gates unchanged.

## Exact readback and correction

At master `67389e879ec57cdc64a969b70cad1ecfb159af13`, `frontier/tools/pressure_relief.py` has two special references to a particular claim: `integration_key` sets `repair = "pressure-relief-enablement"` after matching human-readable diagnostic text; `brief_lines` refreshes that one claim explicitly. The existing tests assert selection of that name. This is a hardcoded edge, not a sensed dependency.

There is a second, separate problem: `swarm.py regulate` obtains the general projection but then calls its own `regulation_frontier`, reconstructing actions with `integration_action` rather than using the general dependency graph. `regulation_ids` excludes idea cards, even when an unadmitted card has a pending PR. The one-sibling regulatory result cannot therefore be attributed to the hardcoded edge: the repair claim is itself an open regulatory root. The earlier inference that the run demonstrated dependency-propagated attraction to #1540 is withdrawn. The run demonstrated a bounded one-root admission, not a verified causal path from #1540.

## Implemented independently ownable seam

`frontier/tools/recovery_remedies.py` is an executable pure resolver. `integration_obstruction(card, lease)` identifies two structural conditions, independent of diagnostic prose: pending integration of an unadmitted card, and pending integration with no reservation. Call it only after the existing exact-head integration classifier returns blocked. `remedy_ids(obstruction, claims)` discovers candidates through reviewed structured declarations on live cards, not a hardcoded claim name. The optional card field is:

```toml
remedies = ["integration-admission", "integration-reservation"]
```

These are names of conditions, not work items. A declaration belongs in reviewed durable state, can be replaced, does not imply successful repair, and conveys no permission. Terminal and self remedies do not match; malformed and unknown declarations do not create supply. Held, owner-only and unadmitted matching candidates remain observable but must not be counted without ordinary legitimate acquisition. A generic exact-PR recovery action, once implemented, takes precedence over a systemic repair when it actually resolves the obstruction.

`tests/test_recovery_remedies.py`: six hermetic tests passed locally, including renaming/replacing a remedy while the old hardcoded name remains an unrelated decoy; missing, malformed, terminal, held/owner/unadmitted declarations; deterministic discovery; multiple independent candidate identities. No live acquisition, launch, dispatch or merge was attempted.

## Integration handoff (not yet operative)

The current `pressure-relief-enablement` holder owns `pressure_relief.py`, `tests/test_pressure_relief.py`, `frontier.py` and the frontier workflow. Do not edit or seize those paths concurrently. This contribution supplies the pure seam and tests in separately ownable files; the following precise adapter changes remain to be integrated through the existing owner/review path, with exact-head validation:

1. In `sensed_frontier.integration_key`, replace the string comparison and named claim with `integration_obstruction(claims.get(header), _lease(header, all_holds))` for a structurally blocked action, followed by `remedy_ids(obstruction, claims)`. Classify each result through existing legitimate acquisition: if it has a pending PR, classify its exact integration (with cycle detection); otherwise use the normal claim classifier, flags, capability, overlap and admission checks. Build dependency edges to these classified actions; never advertise an ordinary claim for a pending PR. No candidates means retain the blocked action and its cause. Deduplicate common dependencies and overlapping exclusive resources before admission; do not count alternative remedies as independent simultaneous work merely because their IDs differ. Direct exact-pin recovery, if available, is a normal action, not a claim lookup.
2. Replace the named refresh in `brief_lines` with a complete validated snapshot of claim cards at the same fetched master SHA (enumerate the tree, parse each card, fail closed on unavailable/invalid data). Use that same snapshot in admission; local stale card content is not evidence. In `frontier.py check`, validate declarations with `validate_remedy_declaration`, and add the new suite to the existing frontier regression job. Register applicable current remedies via reviewed card data, not Python constants. Remove declarations or mark them terminal when resolved.
3. Eliminate the second dependency builder in `swarm.py regulation_frontier`: derive the regulatory roots (including pending PRs on regulatory idea cards, without granting ordinary claim eligibility to ideas), then project them through the same classified action graph as `brief`. Include exact-head signals and reachable non-regulatory prerequisites only where required by a regulatory root. Preserve roots, reasons and unknowns. No fallback to all open claims when the scoped graph is unknown. Verify both selection and admission use the same graph.
4. Replace the name-specific assertions in the existing suite with synthetic declarations. Add live-adapter hermetic replays for renamed/replaced/absent remedies, independent and overlapping alternatives, flags/holds, a remedy's own pending PR, cycles, stale cards, unadmitted regulatory PRs, and ordinary/regulated projection parity. Run the full frontier/swarm suites. A still-observed obstruction must remain visible if a repair is closed without relief. Demonstrate a fresh #1540 replay without encoding its number or the current repair's identity.

This seam is not a second scheduler, a new role, a new launch allowance, or an exception to frozen review, authority or release gates. Do not report name-independent live regulation until both adapters and their tests pass. No automatic successor/convergence authorization follows.
