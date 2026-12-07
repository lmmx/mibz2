# `zero-memset-u9u10-i9`: physical i9 transfer of #2499's U9/U10

**Not dispatched:** superseded for its primary question by #2507; kept as the conditional C3/C4
attribution follow-up with its pre-data findings (REGISTRATION.md status).

Investigation `decoder-composition--zero-memset-u9u10-i9`. The question, arms, corpora, budget
and decision rule are frozen in [REGISTRATION.md](REGISTRATION.md), the two withdrawn recipes in `plans/`; results return in
`READBACK.md` and `findings.tsv` (which already holds two pre-data defects found in #2499's crate).

- `src/main.rs`: `u9u10-child`, an `ab child`-compatible process over `zmcd-live/` (no decoder
  code of its own, no unsafe code; a 120 s watchdog).
- `zmcd-live/`: #2499's `zero-memset-clamped-direct-open` sources, identical but for a four-line
  liveness fix in `pool.rs` (`diff -r` against the original shows only it; REGISTRATION.md §2). `child ARM T FILE`
  prints ab's record; `verify T,.. FILE..` and `malformed T,.. FILE` are untimed checks.
- `coop-arm.sh`: the `ARM@EXE` shim the cooperative plans name; builds the child at the
  checkout's HEAD once (inside the discarded warmup) and `exec`s it.
- `corpora/text.bz2`: `ab gen DIR 4`'s text guard (pinned v0.5.22 text), registered by sha256;
  `corpora/runs.bz2`: the same generator's runs corpus, used only by the local verification.
- `score.py`: the registration's only scorer (paired ratios by global round, bootstrap, A/A
  validity, RSS, guard).
- `smoke/`: VM functional receipts (full-output identity, malformed parity, ab's native hash,
  reduced-grid `measure_batch` + `verify_grid`). Never evidence.

Local reproduction (needs `corpora/wikidata.bz2`, built by `bench/corpus.sh`):

```sh
cargo build --release --manifest-path research/composition-probes/zero-memset-u9u10-i9/Cargo.toml
research/composition-probes/zero-memset-u9u10-i9/target/release/u9u10-child verify 1,2,4 corpora/wikidata.bz2
python3 research/composition-probes/zero-memset-u9u10-i9/score.py --samples research/composition-probes/zero-memset-u9u10-i9/smoke/wikidata-samples.json
```
