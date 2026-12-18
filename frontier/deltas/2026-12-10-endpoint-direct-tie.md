claim: endpoint-direct-tie
by: codex
outcome: partial
evidence: research/endpoint-direct-tie/README.md and results/summary.json; baseline 265fda0fa1b6011afbb741360404b22ff3601e32; preserved candidate e347d8d4238e04210591acbfff691d804696d365

**What was asked:** validate the already-preserved T95 arm-0 direct tie patch on the pinned toolchain, preserving comparator, adjacent/nonadjacent operands, separate common-tail removal, retained-row stop and join order; inspect retained arrows/words, decoded bytes/CRCs, generated stores and actual Open constructor phase times; conditional paired i9 only if savings survive.
**What changed:** imported the journal patch verbatim, removed its unused cut helper, added an explicit real-column arrow audit and byte-reference driver, and retained raw generated-code and elapsed phase evidence. The candidate remains on preserve/endpoint-direct-tie-candidate. The final contribution restores production endpoint.rs exactly to baseline.
**Result:** scoped lower-work STOP under Rust 1.99.1. Two executable builds reproduce induced_with Ir +2.38%, loads -1.91%, stores +1.29%, despite 2.52M fewer source-attributed link-setter stores. Dictionary-specific source counts are unchanged; unattributed generated code prevents a complete causal store allocation.
**Elapsed split:** twelve paired x1 shared-host passes of the actual route (233 constructors/pass): elimination 51.755 -> 55.726 ms, dictionary/bands 35.704 -> 38.899 ms, wiring 21.241 -> 21.694 ms; total induced_with 104.358 -> 112.781 ms. Every paired 95% interval includes parity; no timing gain/loss or i9 claim. Boundary-clock perturbation is explicit.
**Validation:** 431/431 blocks / 209,700,196 B exact versus Plain under both Open routes; retained arrows/words exact on all 209,706,557 BWT rows in Narrow and forced Wide/tight; 52 Open tests, 2 corpus tests, 14 decoder tests, Miri and 32,752 mutation-fuzz cases pass. Twelve input digests match the frozen corpus.
**Integration:** PR #2982; exact-head gates and squash merge remain for ordinary integration while CI completes. The research verdict is final; no further measurement or rescue is authorized.
**Disposition:** no i9 recipe, ready signal, queue mutation, default change, register-window/handle rescue or refill. Historical Rust 1.97 evidence remains intact; this STOP is scoped to the pinned lower-work screen.
**Sensed:** queue path reserved by workstation-duration-pressure; atomic refusal respected and claim narrowed before acquisition. Isolated full-history clone, own hold and live API verified; all-refs clone was larger than the documented single-branch recipe but remained independent.
**Incidents:** persisted swarm/incidents:2026-12-10T003100Z-4f28a1.md; missing profiling tools resolved with a user-local extraction.
**Utility:** 3 | closes pinned correctness and phase evidence gaps and prevents adopting a compiler-sensitive count regression as an established saving.

**Integration note (13 December, CODE RED closure campaign):** integrated from PR #2982 at 9c9259e4358d438842986d40ea7f66b99f84111a as a research record, the dead-ends row and a closing claim card. Its ignored real-column test in `src/open/checks.rs` and the `examples/endpoint_direct_tie.rs` driver stay on the preserved branch `perf/endpoint-direct-tie`; the STOP needs no production or example change.
