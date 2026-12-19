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
2. Does the branch's shipped dispatch lose anything to master (`d9b58c32`, the commit the
   candidate merges onto) at any of these placements?

## Contract

| | |
|---|---|
| pin | `1fba9400` (the code) or a later pin of this PR where `git diff --quiet 1fba94007ba9d6ca61fd6513939b5365070767f0 <pin> -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs research/composition-probes/general-dispatch-i9/child.sh research/composition-probes/general-dispatch-i9/score.py research/composition-probes/general-dispatch-i9/wikidata-x4.concat` must hold (this README may change) |
| arms | `child.sh`: `general-stream` / `older-stream` (the pin's `mibz2+general` / `mibz2+older`), `general-whole` / `older-whole` (`mibz2-whole+general` / `+older`), `master-stream` / `master-whole` (d9b58c32's own `ab`, `mibz2` / `mibz2-whole`, built once by `child.sh` into a cache keyed by both commits and the compiler) |
| placement | each run on every CPU of the first N cores (`ab cores-list N`, set by `child.sh` with `taskset`): 4 and 8 threads on 4 cores, 6 and 12 on 6, 16 on 8, 10 and 20 on all 10 (the whole machine) |
| files | `corpora/wikidata.bz2` (82f65ace…), `wikidata-x4.concat` (its four copies, c98e9a39…; the base reads a materialised copy of the same bytes), text (ef63d469…), random (69a37c69…) |
| harness | `ab run`, fresh process a run, `--settle 2 --prespin-ms 100 --sysfs-state`, outputs hashed; the arms' order rotated and reversed (`arm_order`) |
| batches | 4 batches × 2 rounds, 1 warmup round each, ≤ 1800 s a batch, 7200 s in all |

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
about 8–9 minutes a round; 12 rounds with the warmups (three a batch, about 26 minutes), about
105 minutes. Queue with `expect=110m`.

## Correction before data (19 December 2026)

No run of this registration had started (no `ready/bench-general-dispatch-i9` tag, no queue
row, no receipt). Reconciling #3635 with master (claim `cpu-identity-free-dispatch`) changed
three things, all before data, none of them the question or the decision rule:

- **Pin.** The code is now #3635 merged onto master `d9b58c32` (0.5.33 tagged, and the 91
  commits since), so the candidate is `1fba9400`, the merge plus this correction's `child.sh`.
  Measuring `5004c300` would have measured code that does not merge.
- **Master.** The master arms build `d9b58c32`, the candidate's first parent, in place of the
  0.5.33 candidate `c85b6d2c`: rule 2 then compares the dispatch change alone, not the dispatch
  plus everything master gained after 0.5.33.
- **Batches.** The plan as first frozen failed the cooperative lifecycle's own validation
  (`validate_registration`: `batch_seconds` above its 1800 s bound, and a role named `base`
  where the roles are `candidate`, `baseline`, `reference` and `recovery_base`). The same eight
  measured rounds now run as four batches of two, each with its warmup round, ≤ 1800 s a
  batch; the baseline role is `baseline`. Score and decision rule are unchanged: `score.py`
  pairs by global round across batches as before.

The independent review this registration needs (claim `stop_test`) reads this corrected form.

## Harness fault (after data, 19 December 2026)

Rule 2 of attempt `20261219T135934Z-00b78383de72` reported three whole-output Wikidata x4
cells slower than master at 4 and 6 cores (1.0238, 1.0405, 1.0270), where both builds take
the same route. The arms did not read x4 the same way. `ab child` times from `t0`, set just
before `decode`, and `mibz2-whole` reads its input inside that region. The pin's arms read
`wikidata-x4.concat` through `read_input`, which reads each member and copies it into a `Vec`
grown from empty. `child.sh` gave master's arms a materialised single file, read with one
`fs::read`. Whole x4 on the pin's arms carried about 40 MB more RSS in every cell.

`bench-general-dispatch-x4-i9` measured the same placements with every arm reading one
prepared file, joined before any timing (attempt `20261219T175222Z-30136eaccde7`): no cell
of either build was slower (4 and 6 cores 0.994–1.008, every interval spanning 1.00), and
RSS was equal. The three losses were the harness. `child.sh` now gives every arm the
materialised file, and `ab` no longer joins a `.concat` for an arm that reads its input
whole: such an arm reads one file, and a `.concat` given to it fails with a message naming
it. Only the streaming arms chain a `.concat`'s members. The attempt's evidence and its
rule-1 thresholds stand unchanged.
