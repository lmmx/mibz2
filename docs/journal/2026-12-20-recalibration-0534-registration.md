# Worker-count recalibration for the 0.5.34 candidate

The 0.5.34 candidate is `7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b`, the master merge of #3801. Its `src/`, `Cargo.toml`, `Cargo.lock` and `.github/ci_scope.py` equal every later master head that changes only queue, bench and frontier files, through `64de3ae6`. The base for the §3.5 preflight that follows is `v0.5.33` (`3271d52f`). Three default-path changes have landed since 0.5.33:

- V6b register-resident Narrow elimination with direct link-word stores (#3781), on every route.
- The general dispatch (#3714): routes are chosen from core counts and affinity, never from the CPU's identity. The trims and their cells are unchanged on the i9, while whole-output direct placement now starts from eight shared cores.
- The scoped `par_fused` default of `BzReader::parallel_in_memory` at 6 pinned cores and 8 and 10 unrestricted threads (#3801).

Run `bench-recalibrate-0534`. The recipe verifies its decoder, Cargo files and `.github/ci_scope.py` against the pin by input digest `4c5bea2048e2b3bd…`.

## Why the sweep is required

V6b changes what a worker costs: it changes the Open endpoint's elimination work per block and its stores, even though admission is unchanged. So §5c.1's first trigger applies. `par_fused` changes the in-memory reader's architecture choice, which the sweep's guarded dispatch family (`mibz2-inmem` against `mibz2-mem`) already covers.

## Frozen design

The 0.5.33 design is reused unchanged (`2026-12-17-recalibration-0533-registration.md`, and through it 0.5.32's):

- pinned grid 4, 6, 8 and 10; unpinned grid 4, 6, 8, 10, 12, 16 and 20;
- Wikidata x4, with text and random as guards; twelve paired rounds;
- the same placements, guards and memory gate;
- every settle from `bench/settle_policy.json` by family (`settle_policy.py args`, recorded in `settle.txt`), as `bench/test_settle_policy.py` requires of every sweep after 0.5.33. Under the policy's current VALID NOT CLEAN verdict that is 2 s in both families, so pinned 4, 6 and 8 settle 2 s where 0.5.33's sweep used 0.25 s beside its spinner: about 13 more minutes, and no other change to what each run measures;
- each placement one Holm family at alpha 0.025, and the in-memory dispatch family scored by `bench/two_arm.py --primary-rule 2026-12-14`.

Beyond the settle source, only the recipe name, output directory, decoder pin and input digest change. The shipped trims named as references are unchanged in the candidate: 7/28, 6/24, 5/20 and 3/12 pinned, and lazy 8/32 shared from ten threads on ten cores (`src/parallel.rs`: `TRIMMED_WORKERS`, `TRIMMED_AT_*`, `SHARED_FROM_CORES`). `tests/recalibrate_arms.rs` is carried over unchanged. An ADOPT is recorded under C2 and needs its C6 review, then the §3.5 preflight on the retuned pin. A VOID family is repaired under the existing rule.

**The decoder's build (amended before any run).** The decoder is built in a worktree checked out at the pin. The worktree takes this commit's `examples/ab.rs` and `tests/recalibrate_arms.rs`, and `bench-recalibrate-0534` runs the arm checks there. The pin's tree entries are still frozen by the digest `4c5bea20…`. Before, the decoder came from the recipe commit's own tree after a check that it equalled the pin. The change is #3808's test fix in `src/` (`lent_blocks_recycle_within_the_window`, see the per-API registration), which lands on master after the pin. The bundle keeps `harness.diff`.

## Prediction, recorded before the data

V6b removes about 1.5% of single-thread wall at unchanged memory traffic and admission, so the best counts should not move. The likeliest finding is no adoption in any family. In the dispatch family, the shipped `mibz2-inmem` should now beat `mibz2-mem` by more than in 0.5.33, at about 0.73 of its wall at 10 threads, so that family stays NOT ADOPTED. No MONODROMY contention-model prediction is computed (§5c.3); that is recorded as not run, not as agreement.
