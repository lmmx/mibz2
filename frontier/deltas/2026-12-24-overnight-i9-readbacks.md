claim: front-ranks-i9-queue
by: front-ranks-i9-queue
outcome: done
evidence: origin/evidence 295728ce (front-ranks, sha256 b9f4af46), 262cb197 (contiguous-large-output, sha256 998d1c76), ad89b75d (stream-source-pool, sha256 382965fa); all three attempts ended with exit 0

# Three i9 runs of 23 December: one PASS, one SMALL GAIN, one GUARD

Each bundle's SHA-256 matches its receipt, and each frozen scorer, rerun offline from its pin, gives the recorded result. Ratios are candidate over baseline wall time with 95% intervals. Nothing is merged or released on these.

**#3628, `bench-contiguous-large-output-i9` at 37026838: PASS.** Its cooperative bundle carries no verdict; `score.py` was run on its 288 samples (24 cells, 12 rounds each, no error, one hash a file).
- Wikidata x8 (1.68 GB out): 0.640 [0.633, 0.647] at 10 threads, 0.626 [0.620, 0.631] at 20. The second decode is gone; the call itself takes 0.27 s instead of 0.55 s.
- Wikidata x4: 0.997 [0.980, 1.013] and 0.995 [0.984, 1.007]. Text: 0.983 and 0.999, neither resolved from 1.
- `pattern` 0.60 and 0.57, `runs` 0.53 and 0.54. Peak memory level on Wikidata.

**#3940, `bench-front-ranks-i9` at 7e5f5508: SMALL GAIN.** Both deciding inputs gain in both builds, but not all by the 1.5% the rule asks for.
- Wikidata x4: 0.960 [0.952, 0.967] default, 0.967 [0.951, 0.983] jcc32.
- Distinct blocks: 0.987 [0.979, 0.995] and 0.988 [0.984, 0.992].
- Two guards pass the 1.015 point limit in the jcc32 build, neither beyond noise: `records` 1.019 [0.991, 1.049], `random` 1.020 [0.989, 1.052].
- Predictions: distinct was to be 0.950 to 0.975 and is not; x4 lands at its favourable edge. The registered next step is to compose it with other work first, not a production claim.

**#3923, `bench-stream-source-pool-i9` at 2d864b5a: GUARD (text-x8, pattern).** The primaries pass and two guards fail, so any admission is a question for each placement.
- 10 unrestricted threads: Wikidata x4 0.754 [0.731, 0.778] and 0.776 [0.758, 0.794]; distinct 0.762 and 0.765. CPU is 20 to 25% higher.
- Text x8 1.343 [1.297, 1.391], `pattern` 1.310 [1.280, 1.341]; also slower at 6 pinned (1.135, 1.057).
- Wikidata also gains at 8 unrestricted (0.80, 0.78), 6 pinned (0.92, 0.95) and 4 pinned (0.89, 0.91). It loses at 4 unrestricted: 1.156 and 1.153.
- Missed predictions: 6 pinned was to be 0.85, 4 unrestricted at most 1.1, and peak memory on Wikidata x4 0.6 (it is 0.98).

incidents: none
