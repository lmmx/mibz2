# General dispatch on the i9: whole machine and 4, 6 and 8 whole cores

Registration, frozen before data, 17 December 2026. Claim `cpu-identity-free-dispatch`
(#3635). Owner direction of 17 December 2026 and its amendment (`docs/journal/decisions.md`):
the library chooses its tuned routes from general properties, never CPU identity. It is
measured on the i9 only (the whole machine and runs restricted to 4, 6 and 8 physical cores)
and on CI's free runners (`.github/workflows/general-dispatch.yml`). Where the evidence does
not support the new route, the older route is kept by core count. Any i9 loss is reported to
Louis before merging.

## Question

The general rule has two thresholds, registered at ten cores in `src/parallel.rs`:
- `SHARED_FROM_CORES` gates the shared trim: a shared affinity (every SMT sibling) of P cores,
  at least P threads asked, the plan a worker a core, runs P−2 lazy workers.
- `DIRECT_FROM_CORES` gates the whole-output routes: `decode_parallel`'s direct contiguous
  attempt and the in-memory pool, on min(T, P) workers.

Two questions:
1. At 4, 6 and 8 whole cores of the i9, does either rule beat the older route (the plan's
   decoder, the stream route)?
2. Does the branch's shipped dispatch lose anything to master (the frozen 0.5.33 candidate
   `c85b6d2c`) at any of these placements?

## Contract

| | |
|---|---|
| pin | `5004c300` (the code) or a later pin of this PR where `git diff --quiet 5004c300821d1a9c8e9669aa0821a709b1da9089 <pin> -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs research/composition-probes/general-dispatch-i9/child.sh research/composition-probes/general-dispatch-i9/score.py research/composition-probes/general-dispatch-i9/wikidata-x4.concat` must hold (this README may change) |
| arms | `child.sh`: `general-stream` / `older-stream` (the pin's `mibz2+general` / `mibz2+older`), `general-whole` / `older-whole` (`mibz2-whole+general` / `+older`), `master-stream` / `master-whole` (c85b6d2c's own `ab`, `mibz2` / `mibz2-whole`, built once by `child.sh` into a cache keyed by both commits and the compiler) |
| placement | each run on every CPU of the first N cores (`ab cores-list N`, set by `child.sh` with `taskset`): 4 and 8 threads on 4 cores, 6 and 12 on 6, 16 on 8, 10 and 20 on all 10 (the whole machine) |
| files | `corpora/wikidata.bz2` (82f65ace…), `wikidata-x4.concat` (its four copies, c98e9a39…; the base reads a materialised copy of the same bytes), text (ef63d469…), random (69a37c69…) |
| harness | `ab run`, fresh process a run, `--settle 2 --prespin-ms 100 --sysfs-state`, outputs hashed; the arms' order rotated and reversed (`arm_order`) |
| batches | 2 batches × 4 rounds, 1 warmup round each, ≤ 3000 s a batch, 6000 s in all |

## Decision rule (frozen)

A cell is arm A over arm B at (corpus, threads). Its estimate is the geometric mean of the
paired rounds' wall ratios, with a 95% Student t interval on the logarithms (`score.py`).
Any run's error, or any pair's output hashes disagreeing, makes the attempt INVALID.

1. **Thresholds.** For each family (stream: primary corpus Wikidata x1; whole: Wikidata x4)
   and each of 4, 6 and 8 cores, the general rule is *supported* at N cores when both hold:
   - at every thread count of N (4: 4 and 8; 6: 6 and 12; 8: 16) general over older has its
     upper bound below 1.00 on the primary corpus;
   - no corpus has its lower bound above 1.02 (a confirmed loss over 2%).

   The family's threshold becomes the smallest N of 4, 6 and 8 that is supported, with every
   larger one of them supported too. Otherwise it stays at 10. The 10-core cells replicate the
   evidence the rule was set on and are reported, not judged. A threshold moves only by this
   rule; no threshold is chosen after the data.
2. **i9 loss.** The branch's shipped route at each placement (general at or above the
   family's threshold, older below it) is compared with master's arm. Any cell whose lower
   bound is above 1.00 is an i9 loss. It is reported to Louis with its estimate before any
   merge, whatever rule 1 says, and the identity check is not restored to avoid it.

Nothing here is a production verdict by itself: rule 1 changes two constants in the PR, under
its own review; rule 2 is reported.

## Budget

168 runs a round (6 arms × 7 placements × 4 corpora), about 3 s each with the settle, so
about 8–9 minutes a round; 10 rounds with the warmups, about 85 minutes. Queue with `expect=90m`.
