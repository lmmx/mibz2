# u10-one-thread-port-production: frozen C6 i9 adoption registration

**Frozen 12 December 2026, before any physical data of this recipe.** This is a C6 adoption
registration (`purpose = "transfer-confirmation"`) for claim
[`u10-one-thread-port-production`](../../frontier/claims/u10-one-thread-port-production.toml).
It requires one independent review by a different agent before queueing.

## Scope of the production port

Candidate commit `d1c9d4d80ec96b15cd98d9672d78ee43201b0deb` on merge-base `origin/master`
`0cdde4240e076476d9f3967e044dfd2bd6f942e7` (post-`#2663`, guarded A6a V2):

- Adds `pub(crate) struct SeqRouted` and `sym_open` in `src/open.rs` implementing the admitted
  `R_rec_sym` per-block routing rule: a run-route block goes to shipped `OpenCells` iff
  `0 < n <= 900_000`, `1/64 <= r/n < 0.21` (`OpenCells::cap(records, n, p).is_some()`), and
  `syms.len() * 100 < max_len * 32`; every other run-route block and every column-route block
  goes to shipped `Cells` without touching `OpenCells`.
- Wires `SeqRouted` through a plain `sym_open: bool` field set by `decode_routed_block`
  (`src/lib.rs`) and cleared on consumption (`std::mem::take`), eliminating the prototype's
  `thread_local!` with **zero new `unsafe`** (B5 not required) and without touching `src/bwt.rs`
  or `src/parallel.rs` (kept strictly separate from 2-/3-worker `low-thread-open-unification`).
- Routes all three calling-thread one-thread default entry points consistently through
  `SeqRouted`: `BzReader::new` / `BzReader::with_kernels` (`Seq<R>` in `src/read.rs`), `decode`
  (`src/lib.rs`), and `decode_blocks` (`src/lib.rs`). Explicit `decode_with::<bwt::Cells>`,
  `decode_block::<I>`, `BzReader::parallel`, `StreamDecoder`, and `decode_parallel` are
  unchanged.

## Recipe (`bench/cooperative/bench-u10-one-thread-adopt-i9.json`)

One multi-corpus cooperative plan (supported by `bench/coop_measure.py`'s per-file hash check
in `verify_grid`, `#2767`):

| corpus | class | path | input sha256 | expected `ab` hash |
|---|---|---|---|---|
| `wikidata` | primary | `corpora/wikidata.bz2` | `82f65ace…` | `a8830caee5c511a6` |
| `text` | guard | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2` | `ef63d469…` | `fc777964fd9417b8` |
| `runs` | guard | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2` | `24141e11…` | `2327458fba6bc7db` |
| `records` | guard | `research/pooled-division/corpora/records.bz2` | `616e54bd…` | `077c6c54f38afda7` |
| `random` | guard | `research/pooled-division/corpora/random.bz2` | `69a37c69…` | `bb2c86aa2b3fdab2` |

- **Arms (registered order):**
  - `mibz2`: dispatched `target/release/examples/ab` built at `HEAD` by `measure.prepare`
    (`cargo build --release --example ab --locked`); runs `BzReader::new` at `threads = 1`
    (A/A twin of `cand`).
  - `cand@research/u10-one-thread-port-production/child.sh`: `git archive HEAD` built with
    `cargo build --release --locked --example ab` (same commit and toolchain), execs
    `ab child mibz2 1 FILE ...` (`BzReader::new`).
  - `base@research/u10-one-thread-port-production/child.sh`: `git archive 0cdde4240e07…`
    (merge-base `origin/master`) built identically with the same toolchain, execs
    `ab child mibz2 1 FILE ...` (shipped master `BzReader::new`).
- **Grid & budget:** `threads = [1]`; 4 batches × 6 paired global rounds (`n = 24 >= 20`, an
  exact multiple of 6 for 3-arm rotate-and-reverse balance), 1 discarded warmup per batch;
  `--settle 0 --unpinned --prespin-ms 100 --sysfs-state`; 60 s pre-batch settle;
  `batch_seconds = 600` (allows batch 0's one-time `child.sh` builds in warmup without
  overrunning), `budget_seconds = 1200`, `investigation_budget_seconds = 3600`.
- **Pin invariant:** dispatch only where
  `git diff --quiet d1c9d4d80ec96b15cd98d9672d78ee43201b0deb <pin> -- src Cargo.toml Cargo.lock`
  holds.
- **Coverage limits (stated before data):** `onebyte` and `pattern` are not pinned files in
  this i9 recipe and are covered by CI's paired bench at 1, 2 and 4 threads (`pattern.bz2` also
  verified locally for byte/hash parity at 1T and 4T via `child.sh check`).

## Frozen decision rule (`score.py`)

Matches the frozen `stop_test` in `frontier/claims/u10-one-thread-port-production.toml`:

1. **Bundle validity (otherwise `INVALID`, nothing concluded):**
   - Bundle passes `bench/cooperative.py verify_bundle` and `bench/coop_measure.py verify_grid`.
   - Bundled `plan.json` has the exact same `registration_digest` and `roles` as committed
     `bench/cooperative/bench-u10-one-thread-adopt-i9.json`.
   - Zero run errors; `n = 24` paired global rounds for every registered corpus at `threads = 1`.
   - Every sample's output hash matches the expected hash table above.
   - **A/A and stability gate (every corpus):**
     - `mibz2 / cand` paired wall geometric mean (`bench/coop_decoder.py` `geo_ci`) is in
       `[0.98, 1.02]` (`[0.97, 1.03]` for `runs`, a ~5 ms decode) AND its 95% CI contains `1.00`;
     - reference `base` wall `IQR / median <= 0.20`.
   - If any corpus fails validity, the verdict is `INVALID` (neither `PASS` nor `STOP`; do not
     merge or chase a pass; diagnose before any redesigned registration).

2. **Decision rule on a valid bundle (`cand / base`, paired by global round, `geo_ci` 95% CI;
   peak RSS ratio = `median(cand.rss_kb) / median(base.rss_kb)`):**
   - **`PASS`** iff ALL THREE hold:
     - Wikidata (primary) `cand / base` wall 95% CI upper bound `< 0.98`;
     - No guard (`text`, `runs`, `records`, `random`) has `cand / base` wall 95% CI lower bound
       `> 1.02`;
     - Peak RSS ratio `<= 1.05` on every corpus (`wikidata`, `text`, `runs`, `records`, `random`).
   - **`STOP`** otherwise (naming every failing clause). CPU ratios and paired RSS intervals are
     reported as diagnostics.

## Integration and release-gate conditions

- On `STOP`: close the production adoption path with a scoped `frontier/dead-ends.tsv` row and a
  delta; do not merge the `src/` diff.
- On `PASS`: the i9 bundle qualifies the branch for integration only together with:
  1. Exact-head CI green (including `rust`, `miri`, `fuzz-smoke`, and paired CI `bench` passing
     `PERFORMANCE-POLICY.md` §2 rules 2–4 across all seven corpora at 1/2/4 threads);
  2. Default-build inputs unchanged between the measured `candidate` pin and the merge head;
  3. Respecting `docs/RELEASING.md` §2a (do not merge default-path `src/` changes while an active
     release candidate is in final recalibration/preflight/publication unless the release gate
     permits it);
  4. A `CHANGELOG.md` entry, ledger row, delta, and exact-head merge checks.

Score: `python3 research/u10-one-thread-port-production/score.py BUNDLE.tar.gz`
