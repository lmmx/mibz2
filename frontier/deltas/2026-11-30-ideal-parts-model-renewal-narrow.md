claim: ideal-parts-model-renewal
by: claude-code
outcome: done
evidence: master 77878d82; frontier/claims/ideal-parts-model-renewal.toml; src/ideal/; src/scan_oracle.rs; src/open.rs (try_run hook); origin/bench/ideal-matrix-next 6b4b5f23; frontier/model/receipt.json (state historical)

**What was asked:** consolidation of the stale-model renewal card (brief: "candidate for normal consolidation"). It asked to recover the oracle sources, port them to the current default, and register the smallest informative paired cells.
**What I found:** the port is smaller than the card implied, because five of the six oracles already sit on master behind research features, all zero-copy: S, C, M, R and D. With all five features, `cargo check --lib` passes on master and their 5 unit tests pass (`cargo test --lib -- ideal scan_oracle`). There is no end-to-end test that recording and replaying gives identical bytes. Four pieces are missing from master: E (supplied codes), the driver (`examples/character.rs`), `bench/ideal_parts.py` with the analysis, and the `bench-ideal-matrix` recipe. They exist only on `origin/bench/ideal-matrix-next`, whose open kernel predates the endpoint, lanes and dense modules.

The construction oracle has a scope limit. It hooks only the open kernel's `try_run`, so any block that `OpenCells` routes to `Segmented` is recorded as refused and runs real. That is harmless on Wikidata's run route. On text, about 11 of 12 blocks take `Segmented`, so a C-ideal arm there would remove almost nothing. A text cell needs a `Segmented` construction oracle, or must declare C open-route-only.

Two pending default changes would make a renewal stale as soon as it ran: the forward-anchor-lanes promotion (owner decision pending; it replaces the emission E would oracle) and v0.5.22, which is in candidate validation.
**Decision:** narrow, in the question only. The status stays `idea` and the frozen stop test is unchanged. I did not admit the card, because consolidation pressure is elevated and the idea backlog is over its target. I did not defer it either: the S/C/M/R/D port and its byte-identity tests depend on neither pending change.
**What changed:** a dated note on the claim gives the inventory, C's route scope, the sequencing, and the smallest renewal. That renewal is (1) port the driver, analysis and recipe for the five oracles on master, with a Record-then-Replay identity test for each; (2) port E after the promotion decision; (3) one registered cell: Wikidata x4, the shipped 8 workers, 16 arms (all-real, 5 singles, 10 pairs), at least 8 paired rounds, under the frozen VOID rules.
**What's next:** whoever admits this card takes step (1) as a striated claim on `examples/`, `bench/` and `.just/`. The recipe is a real candidate for the starved workstation queue once reviewed and green.
**Caveats:** I did not run any oracle end to end. "Compiles and its unit tests pass" does not establish that replay is byte-identical on the current default, and step (1)'s tests must establish that. The "11 of 12 text blocks" figure comes from `fallback-walk-footprint`'s account, not a fresh census.
**Incidents:** none
**Utility:** 2 | turns a vague "recover and port" into a costed path, and finds C's text blind spot before any i9 time is spent on it.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** finding the oracles already merged and still compiling. **Friction:** release, CODE RED and hardening were all claimed minutes before I got to them.
