# Investigation record

## Frozen registration

Registration: 566d5cfae9aedf30f429ece857992bd59cf5b5b2.
Code: 6a0cf227cbf32fed001c86ea7b6b96a76f6c65a0.
Baseline: 460bed2c5f6de1b773fa58e0aeee76ccff84b551.

The exact byte-range consumer uses the existing word arena; no production,
canonical composition, canonical reversal or constructor code is changed.

## Execution, 2 December 2026

The first launcher attempted `/usr/bin/time`, absent in this image; the checker
did not start. The bounded invocation was then executed with Python `runpy`,
`resource.setrlimit(RLIMIT_AS, (512*1024*1024, 512*1024*1024))`, `signal.alarm(600)`
and stdout redirected to `data/finite.json`. Elapsed monotonic time and
`resource.getrusage(RUSAGE_SELF).ru_maxrss` are in `data/resources.json`.

All first executed checker cases passed; no failed scientific arm or altered
falsifier. Seed 20261202. Counts and occurrence/stack bounds are retained in the
raw JSON. Resource accounting is not a speed benchmark. The ordinary command
for repeating the identical deterministic checks is:

```
python3 research/permutation-product-probes/labelled-word-range-views/check.py
```

Source SHA-256:

- `check.py`: `1cf1564fca797424f914d0b8048ffcde0d62e81a13d87eea622bbbd55089175b`.
- Imported `labelled-band-composition/check.py`:
  `766c34b2b39646bfefe5f1a3f83d2f4de6b3f44763705dab3437f85ff8ce23ef`.
- `data/finite.json`:
  `de96c5862d173b2ec59f2a823ea6fba53893cf55c927da61630d2f22212046f4`.

Disposition: exact reusable word-range primitive and scoped proof, with no
claim of novelty, measured consumer gain, online constructor record or decoder
adoption. The named next discriminating comparison and all paid costs are in
the immutable product receipt. No additional hardware or experiment spending.

## Integration checkpoint

PR #2329 initially opened at 946066fcf6ddabbcebff9634292a2280a98b2723.
`frontier.py check` passes (existing open-claim-count warning); `git diff --check`
passes. The continuation tool rejects investigation IDs containing `--` before
writing a record; its manual exact-pin handoff fallback remains available.
This is recorded in guarded incident 2026-12-02T170805Z-7c9d61.md. The earlier
transient Git authentication failure is 2026-12-02T165800Z-d1e2a6.md; ordinary
acquisition subsequently succeeded, without global credential changes.
