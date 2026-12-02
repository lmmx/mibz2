# `top3gram-flat-c32`: First Exact Online Constructor Baseline for `top_3gram_flat_c32_1lane`

Standalone constructor-golf probe (`#![forbid(unsafe_code)]`, `publish = false`, zero edits to `src/`, root `Cargo.toml`, or `frontier/atlas/catalog.json`).

## Contents

- `protocol.md` — frozen pre-data C1a protocol (commit `56dc27ae`).
- `src/constructors.rs` — shared $O(r)$ 2-pass $L$-run top-3-gram discovery (zero `FL`, zero `F_byte`), exact `FlatSpanMap` / `consume_flat_c32_1lane`, and three online constructors:
  - `v0_fl_chase`: direct packed-`FL` (`4*n` B) + flat open-addressing `WordTable`;
  - `v1_back_trie`: zero-`FL`, zero-`HashMap` packed-`u64` $L$-run backward-$\text{LF}$ affine-segment trie;
  - `v2_back_trie_mlp4`: `v1_back_trie` + 4-way software-pipelined singleton MLP chase;
  - `v3_level_bwt`: level-synchronous BWT-ordered backward trie (`protocol-v3.md`; scoped STOP, slower than `v2` on its development screen; `data/v3/`, receipt `frontier/atlas/constructors/2026-12-02-top3gram-v3-level-bwt.md`). Commands: `bench3`/`guards3` (ctrl4, v2, v3) and the untimed `profile` diagnostic.
- `src/open_core.rs` — verbatim production `OpenCells` baseline mirror (`ctrl_open_fwd_1lane`, `ctrl_open_fwd_4lane`).
- `src/main.rs` — exactness, held-out timing, and guard harness.
- `data/` — archived environment, binary SHA-256 digests, exactness logs, VALID held-out and guard logs + per-repeat TSVs, retained Run 1 partial-VOID baseline logs, and `MANIFEST.sha256`.

## Reproduce

```bash
# Build baseline & native binaries (using ignored repo target dir)
cargo build --release --target-dir ../../../target/top3gram-baseline
RUSTFLAGS="-C target-cpu=native" cargo build --release --target-dir ../../../target/top3gram-native

# Exactness (exhaustive n=1..=6, binary n=1..=6, 14 synthetic, 3 guards, 431 Wikidata blocks)
../../../target/top3gram-baseline/release/top3gram-flat-c32 exact ../../../target/corpora/wikidata.bz2

# Held-out benchmark & guards (pinned single thread)
taskset -c 0 ../../../target/top3gram-native/release/top3gram-flat-c32 bench ../../../target/corpora/wikidata.bz2 --split heldout --repeats 7
taskset -c 0 ../../../target/top3gram-native/release/top3gram-flat-c32 guards --repeats 5
```

Full immutable receipt: [`frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md`](../../../frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md).
