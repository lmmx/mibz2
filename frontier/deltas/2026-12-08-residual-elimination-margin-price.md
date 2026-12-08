claim: permutation-constructor-golf--residual-elimination-margin-price
by: claude-code
outcome: done
evidence: frontier/atlas/constructors/2026-12-08-residual-elimination-margin-price.md; research/permutation-constructor-probes/residual-elimination-margin-price/README.md; research/permutation-constructor-probes/residual-elimination-margin-price/data/SHA256SUMS
verdict: STOP (CLOSED under the frozen rule)

**What was asked:** take one, preferring constructor golf. Lead 0 bars a new constructor without a pre-screen, so I took the `unknown` piecewise-pair-composition (#2795) left: can Open's elimination retain fewer, longer-worded rows on the thin-run residual for less than `LIMIT = 16` costs? The residual is width-1 runs, retained at every `LIMIT >= 1`; the pinned sweep stopped at 2.
**What I found:** CLOSED. At `LIMIT 1 -> 0` the elimination adds 13.03M steps (1.20 per strip) to remove 10.85M codes; C+E rises 361 ms (+59%) on 233 blocks, and construction costs 8.26× the walk it removes (frozen bar 2). The step would need to cost 9.1 ns rather than 36.7 ns to break even. Every margin below 16 loses; `LIMIT 0`, Open's own complete construction, is 3.54× production.
**Validation:** registration frozen at e3a01772 before data; 233/233 blocks × 5 arms byte-identical including `LIMIT 0` and `1`; counts at 2, 3 and 16 reproduce the pinned sweep exactly; all timing cells VALID (spread 1.04–1.21).
**What changed:** a standalone research crate (copy of examples/rauzy_output_census.rs plus a `margin` command), raw rows, summary, receipt and a dead-ends row. No `src/`, root `Cargo.*`, queue or catalogue edit.
**What's next:** nothing on the elimination route for the residual unless a step about 4× cheaper than endpoint.rs's appears; the pass route stays bounded by packed-pair-walk-l3.
**Caveats:** one 4-vCPU VM, wall clock, five repeats; the harness is the November mirror of the kernel, and production's A6b is cheaper now, which moves the bar but not by 4×. The per-strip step distribution was not measured, so "no subset pays" is an aggregate argument.
**Incidents:** none
**Utility:** 2 | Closes the last recorded producer for longer words on the thin-run residual with a measured exchange rate, and prices Open's own full contraction at 3.54× as a reference for complete constructors.
