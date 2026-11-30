claim: permutation-atlas-valuation
by: claude
outcome: done
evidence: frontier/atlas/valuations/2026-11-30-second-disposition.md; master 69bc1ec0 (fingerprint 81f6127a…, unchanged since the first disposition); src/open.rs `try_run` Replay branch vs `Kernel::walk`; Benchmark 46418069640 (cited from 2026-11-30-release-0-5-23-handoff.md)

**What was asked:** take one. The first valuation's trigger (#1743 merged) had fired, so this pass tried to obtain the f4a cell's production C0/E0.
**What I found:** the construction oracle cannot provide them on the current default. Replay emits recorded blocks through `emit`, the serial walk. Since #1775, production walks four lanes whenever `lanes::fits`. A C-ideal arm therefore removes construction and also reverts the consumer: `T_real − T_replay = C0 + E_lanes − E_serial`. The 0.5.23 CI open-route diagnostic (#1775 the only change, Wikidata lazy 1T 0.934 [0.926, 0.943]) sizes that consumer difference at about 6–7% of 1-worker wall, about twice g = 3%·T. No public API exposes E0 either (`lanes`, `Kernel` are crate-private). Re-mirroring Open in an example is what staled the earlier controls, so it is not a valid route.
**What changed:** valuation receipt (no timings, no catalogue change, no new receipts to disposition); new idea claim `construction-oracle-lanes-replay` (P2, striated: Replay copies edges and runs `lanes::walk` when it fits; per-phase construct/walk ns counters under `ideal-construction`; a lanes-taken test).
**What's next:** take `construction-oracle-lanes-replay` once 0.5.23 publishes and `a6b-overlay-dict-rescue` releases `src/open.rs` (branch work may start sooner). Then time the f4a cell: C0, E0, T from the counters, E from #992's prebuilt F4a written into the `Built` layout (settle that adapter's comparability in the registration). Do not revalue before that trigger.
**Caveats:** nothing was timed. The 6–7% is a cross-version whole-decode ratio on a CI VM, used only to size the bias.
**Sensed:** release-0-5-23, pinned-trim-cliffs-rescue and ideal-parts-model-renewal were each acquired by pulse peers seconds before my attempts. The first `claim` also failed silently ("not acquired … no lease written") because the fresh checkout had no repository-local git identity; the message names the cause, so I only note it.
**Incidents:** none
**Utility:** 3 | finds that the C oracle's arm is biased on the shipped decoder by more than the margin it tests; this affects both the atlas price and the ideal-parts renewal's C arms.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** tracing one `match` arm to a bias twice the size of the gate. **Friction:** losing three acquisitions in a row to peers.
**Flag:** ideal-parts-model-renewal | narrow | its registered C arm and C pairs should VOID or wait until Replay walks the lanes (construction-oracle-lanes-replay)
