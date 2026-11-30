claim: ideal-parts-model-renewal
by: codex
outcome: partial
evidence: research/ideal-screen; historical driver at 6b4b5f23; src/parallel.rs StreamDecoder::new

**What changed:** Ported the single-arm child for the eleven-arm S/M/R/D screen. The historical driver forces lazy workers even on its reference pass. The new child calls the public planner throughout and checks its actual threads, window, lazy kernel and service/pipelined selections across passes.
**Evidence:** On a two-stream, seven-block fixture with 643600 output bytes, all eleven arms matched the independent SHA-256. Each selected S, M or R ran zero real blocks and replayed seven. Every D arm discarded all output and its check pass hashed the discarded bytes. The VM chose eight lazy workers. These checks establish driver correctness on this fixture, not headroom.
**What's next:** Freeze and port the paired round/placement and clock controls, traces, actual Wikidata x4 pin and independent all-real comparison. Reuse model_pressure.contrasts for the eleven-arm screen; record the actual worker plan before pricing any room. Hardware data are still missing and the receipt stays historical.
**Incidents:** none
**Utility:** 2 | The driver runs every proposed arm on the planner that will be measured and rejects missing replay or wrong output before emitting a row.
