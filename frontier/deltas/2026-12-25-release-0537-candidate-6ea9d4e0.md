claim: release-0-5-37
by: claude-code
outcome: partial
evidence: candidate 6ea9d4e0bc38cecf38baa075ea9140d6bd8f2e3d, base 8915673701f3867c67e6155d46f53c3b4095dbf7; paired Benchmark run 51701333026; bench/release_inputs.py on v0.5.36..6ea9d4e0

# 0.5.37 is requalified at 6ea9d4e0, with #4028 and #4046

`fbc95900` is superseded: its sweep adopted 7 workers at exactly 12 unpinned threads, which #4046 ships. `src/parallel.rs` is the only worker-cost source changed since v0.5.36.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | running on the push of 6ea9d4e0bc38cecf38baa075ea9140d6bd8f2e3d |
| 2. paired Benchmark against v0.5.36 | running, 51701333026. The one at fbc95900, 51658498283, flagged no wall-time loss: Wikidata at 2 threads −31.1% (−31.9%, −30.2%), `pattern` at 4 threads +1.6% (−5.0%, +8.6%) |
| 3. feature retention review | unchanged from 2026-12-24-release-0537-candidate-fbc95900.md: `[features]` has not moved |
| 4. worker-count sweep | `bench-recalibrate-0537-retuned`, registered in #4046 before its data, one attempt at the candidate |
| 5. i9 preflight | queue row names this candidate; the ready signal is left to the release chain, which is not armed |

**From #4046's independent review (6502458589, no objection), recorded here:**
- Three more sweeps of the 12-thread cell agree with the adoption and were left out of its delta. 7/28 over 8/32 on Wikidata x4 and text: 8f0c0224 0.9611 and 0.8796, 0.5.34's sweep 0.9678 and 0.8803, 0.5.33's 0.9836 and 0.8979.
- The sweep's memory-controller diagnostic does not run, because `bench/counters.py` rejects `--events imc`. It decides nothing. The new recipe inherits it.
- No contention-model prediction (section 5c.3) was made for either 0.5.37 sweep.
- `decode_parallel_reaches_the_deferred_interval_tour` fails intermittently when the plan tests run in parallel: 9 of 25 runs before #4046, 10 of 25 after.

**Next:** signal the sweep, read the paired Benchmark and the checks, then arm the chain.

incidents: none
