# Worker-count recalibration for the 0.5.35 candidate

The 0.5.35 candidate is the head of PR #3858, the release branch, pinned by the queue row. The §5c
evidence is judged by the candidate's worker-cost inputs (`src/`, `Cargo.toml`, `Cargo.lock`,
`.github/ci_scope.py`), whose digest the recipe records in `pin.txt`. So the sweep holds for the
master squash merge of the same tree, which the release chain then names as the candidate.

The base for the §3.5 preflight that follows is `v0.5.34` (`49ca845b`). The candidate's
default-path changes since 0.5.34:

- retained ranks: Open construction keeps the sort's rank cursors instead of rebuilding them;
- the AVX2 bm8 narrow elimination;
- the settle-v6 RLE1 and CRC settle;
- the AVX2 magic block scan;
- worker-kernel-stack: the inline long-run speller, branchless link wiring and the
  constant-width wide chase;
- `decode_parallel` constructs Open blocks with retained ranks instead of capturing Programs.

Run `bench-recalibrate-0535`.

## Why the sweep is required

Every one of these changes per-block worker work on every route: construction, elimination,
settle and the scan. That is §5c.1's first trigger. The in-memory dispatch family (`mibz2-inmem`
against `mibz2-mem`) covers the routes' relative costs.

## Frozen design

0.5.34's design (`2026-12-20-recalibration-0534-registration.md`) is reused unchanged:

- the same pinned and unpinned grids, corpora, guards, rounds, placements and memory gate;
- every settle from `bench/settle_policy.json` by family;
- each placement one Holm family at alpha 0.025;
- the dispatch family scored by `bench/two_arm.py` with its default primary rule (`absolute`), as the 0.5.34 recipe ran it. 0.5.34's registration named `--primary-rule 2026-12-14`, which its recipe never passed; this text follows the recipe.

Only these change:

- the recipe name and output directory;
- the decoder pin, now the checkout's own HEAD;
- the input digest, which is recorded rather than frozen in advance, because the pin is the row's
  commit.

The shipped trims named as references are unchanged in the candidate (`src/parallel.rs`:
`TRIMMED_WORKERS`, `TRIMMED_AT_*`, `SHARED_FROM_CORES`), and `tests/recalibrate_arms.rs` is
carried over unchanged.

An ADOPT is recorded under C2 and needs its C6 review, then the §3.5 preflight on the retuned pin.
A VOID family is repaired under the existing rule.

## Prediction, recorded before the data

S* removes roughly 4% of 10-thread wall time in the whole-block pool, mostly in construction and
settle, while admission and memory traffic are unchanged apart from M's scan. Cheaper workers
cannot move the knee by more than a step. The likeliest finding is no adoption in any family. In the
dispatch family, the shipped `mibz2-inmem` should keep its 0.5.34 margin over `mibz2-mem` or
widen it slightly, because M and the recycled pool favour it, so that family stays NOT ADOPTED. No
MONODROMY contention-model prediction is computed (§5c.3); that is recorded as not run, not as
agreement.
