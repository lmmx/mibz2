# `top3gram-flat-c32`: First Exact Online Constructor Baseline for `top_3gram_flat_c32_1lane`

Standalone constructor-golf probe (`#![forbid(unsafe_code)]`, `publish = false`, zero edits to `src/`, root `Cargo.toml`, or `frontier/atlas/catalog.json`).

## Contents

- `protocol.md` — frozen pre-data C1a protocol (commit `56dc27ae`).
- `src/constructors.rs` — shared $O(r)$ 2-pass $L$-run top-3-gram discovery (zero `FL`, zero `F_byte`), exact `FlatSpanMap` / `consume_flat_c32_1lane`, and three online constructors:
  - `v0_fl_chase`: direct packed-`FL` (`4*n` B) + flat open-addressing `WordTable`;
  - `v1_back_trie`: zero-`FL`, zero-`HashMap` packed-`u64` $L$-run backward-$\text{LF}$ affine-segment trie;
  - `v2_back_trie_mlp4`: `v1_back_trie` + 4-way software-pipelined singleton MLP chase;
  - `v3_level_bwt`: level-synchronous BWT-ordered backward trie (`protocol-v3.md`; scoped STOP, slower than `v2` on its development screen; `data/v3/`, receipt `frontier/atlas/constructors/2026-12-02-top3gram-v3-level-bwt.md`). Commands: `bench3`/`guards3` (ctrl4, v2, v3) and the untimed `profile` diagnostic.
- `protocol-v4-induction.md`, `endpoint_ref.py`, `src/endpoint_ind.rs`, `src/endpoint_v4b.rs`, `src/endpoint_v4c.rs` — **v4 labelled interval-exchange induction** (direct conjugated endpoint elimination over the $r$ maximal $L$-runs, zero `FL`, zero `HashMap`, zero backward trie):
  - `endpoint_ref.py`: Stage 1 Python mathematical & structural conformance instrument (`0` failures across 125,162 exhaustive permutations $n=1..5$, 1,000 seeded sparse cases, and 1,538 top-3-gram marked-row cases);
  - `v4a_endpoint_direct`: initial direct conjugated endpoint elimination prototype (Stage 2 diagnostic baseline; `1.58` steps/initial-run, `8.476` rows/step);
  - `v4b_endpoint_compact`: branch-and-bound Phase-1 discovery + 7-byte inline `u64` handles (`-63.2%` rules) + `CERTIFIED_WIDTH` spiral specialisation + zero-dead-byte `tmp_word`+`memo` materialisation;
  - `v4c_endpoint_staged`: 16-byte `NarrowNode16` (5-byte inline handles) + decoupled `u16` staging + split `short_rules`/`long_rules` (`-32.0%` scratch vs `v4b`, slower in `prop` due to `+952k` extra rules);
  - `v4d_endpoint_direct7`: 7-byte inline `u64` handles + single-pass direct Side-0 linking (`next_t_cut[ci]` per-bucket cut elimination, zero staging buffers, sequential Side-1 range splices) + split `short_rules`/`long_rules` (`-32.1%` to `-33.8%` faster than `v2_back_trie_mlp4` in all 3 `VALID` Stage 3 held-out cells, `C+E/ctrl4 = 2.07–2.12×`, `guard_runs <= +5%` PASS). Commands: `bench4|bench4b|bench4c|bench4d`, `guards4|guards4b|guards4c|guards4d`, `census4|census4b|census4d`, `diag_orders`.
- `src/open_core.rs` — verbatim production `OpenCells` baseline mirror (`ctrl_open_fwd_1lane`, `ctrl_open_fwd_4lane`).
- `src/main.rs` — exactness, held-out timing, census, and guard harness.
- `data/` — archived `v0`–`v2` (`data/`), `v3` (`data/v3/`), and `v4` (`data/v4/`, with `run_v4.py`, `summarize_v4.py`, `stage1_ref.json`, `environment.txt`, `binaries.sha256`, `exact_{baseline,native}.txt`, `heldout_{baseline,native}*`, `guards_{baseline,native}*`, retained `*_run1_void.*`, and `MANIFEST.sha256`).

## Reproduce

```bash
# Stage 1 Python conformance reference (from repo root)
python3 research/permutation-constructor-probes/top3gram-flat-c32/endpoint_ref.py --out research/permutation-constructor-probes/top3gram-flat-c32/data/v4/stage1_ref.json

# Build baseline & native binaries (using ignored repo target dir)
cargo build --release --target-dir ../../../target/top3gram-v4-base
RUSTFLAGS="-C target-cpu=native" cargo build --release --target-dir ../../../target/top3gram-v4-native

# Exactness (exhaustive n=1..=6, binary n=1..=6, 14 synthetic, 3 guards, 431 Wikidata blocks)
../../../target/top3gram-v4-base/release/top3gram-flat-c32 exact ../../../target/corpora/wikidata.bz2

# Held-out benchmark & guards for v4d vs v4b vs v2 vs ctrl4 (pinned single thread)
taskset -c 0 ../../../target/top3gram-v4-native/release/top3gram-flat-c32 bench4d ../../../target/corpora/wikidata.bz2 --split heldout --repeats 7
taskset -c 0 ../../../target/top3gram-v4-native/release/top3gram-flat-c32 guards4d --repeats 5
```

Full immutable receipts:
- `v0`–`v2` baseline: [`frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md`](../../../frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md)
- `v3` level-BWT (STOP): [`frontier/atlas/constructors/2026-12-02-top3gram-v3-level-bwt.md`](../../../frontier/atlas/constructors/2026-12-02-top3gram-v3-level-bwt.md)
- `v4a`–`v4d` labelled endpoint induction: [`frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md`](../../../frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md)

