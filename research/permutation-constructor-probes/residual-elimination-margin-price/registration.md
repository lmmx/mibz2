# Registration: the price of eliminating Open's width-1 residual

- **Investigation:** `permutation-constructor-golf--residual-elimination-margin-price`, mechanism
  `width-one-strip-elimination-marginal-price`. Frozen before any data on branch
  `claude/project-thread-ufwmd6`, base `origin/master` `de58e8b8`.
- **Kind:** counts and a diagnostic VM timing of Open's own elimination at the narrowest margins.
  No constructor variant, no `src/` change, no catalogue row, no workstation run.

## Question

`piecewise-pair-composition` (STOP, #2795) closed per-piece composition of the doubled map and left
one `unknown`: *whether the elimination could retain fewer, longer-worded rows on the thin-run
residual at a lower total cost than LIMIT=16 already achieves.* The thin-run residual is mostly
width-1 `L`-runs (open-residual-run-floor: 62.7% of Open's held-out visits sit in U_1, at the run
floor). Under Open's kept-set rule a width-1 run is retained at every `LIMIT >= 1`; it is eliminated
only at `LIMIT = 0`, where every run is a strip and only the primary row is kept.

The pinned LIMIT sweep (rauzy-census results-2, 233 Open blocks, 2-vCPU Haswell VM) stops at
`LIMIT = 2`. It shows the elimination's marginal price rising as strips narrow, but never prices the
width-1 margin, which is the residual itself. This investigation prices the margins `2 -> 1` and
`1 -> 0` with the same harness, and states the per-step cost a selective residual elimination
would have to reach.

## Method

A copy of `examples/rauzy_output_census.rs` at `de58e8b8` (the production-mirroring harness that
produced the pinned sweep), with one added command, `margin`, running the arms `limit_0`,
`limit_1`, `limit_2`, `limit_3`, `limit_16_prod` under `DispatchMode::Prod`, `WordMode::Prod`,
`StepMode::Prod`. Every arm on every block is checked byte-identical to `bwt::walk` before timing.
If `limit_0` or `limit_1` fails exactness or trips a harness invariant, that is reported as found,
and the margin is priced from counts only.

Input: canonical `wikidata.bz2` (SHA-256 `82f65ace…c29915`) rebuilt from `bench-data` `a0692452`
windows; all 233 Open-admitted blocks (the pinned sweep's population); counts also reported for
the held-out 116 (Open blocks `[117..233)`).

Timing: 5 interleaved repeats, one thread pinned with `taskset`, ns per row of `n` for A6a, A6b,
A6c, A7 and C+E. An arm's cell is VALID if its C+E max/min over repeats is at most 1.25, otherwise
retried once; a cell VOID after retry is reported and not used for a verdict.

## Quantities

For each margin `a -> b` (`b < a`): `Δm` retained codes removed, `Δstrips` strips added, `Δsteps`
elimination steps added, and the timed deltas. Derived:

- `steps/strip = Δsteps / Δstrips` and `steps/code = Δsteps / Δm`;
- elimination price per displaced code `e = (ΔA6a + ΔA6b + ΔA6c) / Δm`;
- walk saving per displaced code `w = −ΔA7 / Δm`;
- exchange rate `X = e / w`; and the required per-step reduction `F = X` (a selective route
  using the same step must make each step `F` times cheaper to break even).

## Frozen decision rule (margin `1 -> 0`, on VALID cells)

- **CLOSED** (elimination route for the width-1 residual): `ΔC+E(1 -> 0) > 0` **and** `X >= 2`.
  A selective residual elimination built from Open's endpoint step cannot pay; it needs a step at
  least `X` times cheaper, which is named as the bar.
- **OPEN**: `ΔC+E(1 -> 0) <= 0` or `ΔC+E(2 -> 1) <= 0` (eliminating narrower strips pays outright;
  this would contradict the pinned sweep's trend and is reported as a lead).
- **MARGINAL**: otherwise (`1 <= X < 2` with `ΔC+E > 0`): a selective rule could plausibly pay on a
  subset; name the subset statistic needed.

If timings are VOID, the rule is applied to counts alone with the pinned sweep's per-step and
per-code prices (A6b ns per step, A7 ns per code at `LIMIT = 2` and `16`), and the verdict is
labelled counts-only.

## Budget

Two active hours, this session, local CPU only; no queued hardware, no spending.
