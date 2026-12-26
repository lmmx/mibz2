# Proposed Short Matched i9 Diagnostic: `bench-inmem-lent-gap-i9`

Status: **proposal only — NOT queued, NOT ready-tagged, zero changes to `#4110`, `#4111`, `#4113`, or `bench/workstation-queue.txt`.**

Claim: `decoder-composition--inmem-lent-adapter-coordination` (mechanism: `par-fused-lent-delivery-mutex-fusion`).

## Question

On the i9-10900K at 10 threads over Wikidata ×4 (`838,800,784` B, `1,724` blocks, SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`), split the historical gap between:

- `v0.5.38` History (`bench-release-in-memory`, `d89d109f`, `ab::Hash::update`, fresh, `--spread` CPUs 0–9): **108.07 ms** (**7.761 GB/s**, **~1,028.6 ms** timed CPU),
- `#3857` `S*` confirm (`decode_into_with_stats`, warm, byte-count sink, `--unpinned`): **99.10 ms** (**8.465 GB/s**, **950.1 ms** timed CPU), and
- `#3789` retained-rank KEEP (`b607368c`, `par-fused,worker-kernel-stack,split-flatq,retained-ranks`, warm, endpoint sink, `--unpinned`): **94.494 ms** (**8.877 GB/s**, **925 ms** timed CPU),

and measure whether the zero-allocation, `#![forbid(unsafe_code)]` adapter coordination patch (`try_take_with_recycle` + lock-free caller `spare` reuse + atomic `small_blocks` + monotonic `Walk::cursor` + drop-outside-lock) measurably improves the public `BzReader::parallel_in_memory` `fill_buf` path.

## Arms (matched Rust 1.99.1 `58cf8f9c3`, `--locked --release`, `default` and `jcc32`)

| Arm | Pin / Source | Features | Purpose |
|---|---|---|---|
| `base` | `bfa29cfd` (`master`) | default | Current shipped control |
| `cand` | `research/inmem-lent-adapter-coordination` | default | Adapter delivery/coordination patch |
| `v0538` | `d89d109f` (`v0.5.38`) | default | History tag without `settled-ranks` |
| `r3789` | `b607368c` (`#3789`) | `--no-default-features --features par-fused,worker-kernel-stack,split-flatq,retained-ranks` | Experimental pin with `split-flatq` |

All four arms compile the identical harness (`research/composition-probes/inmem-lent-adapter-coordination/probe.rs`) via `build_probe.sh` so consumer work, timers, and binary framing are identical.

## Grid and Budget

- Corpus: pinned `corpora/wikidata.bz2` repeated 4× in memory (`838,800,784` B, `1,724` blocks).
- Primary modes (10 threads, `--unpinned --prespin-ms 100 --settle 0`):
  - `internal_ep` (warm, 1 discarded + 1 timed) — matches `#3789` / `#3857`
  - `public_ep` (fresh & warm) — isolates `BzReader::parallel_in_memory` adapter cost with identical endpoint work
  - `public_hash` (fresh & warm) — isolates `ab::Hash::update` cost inside `fill_buf`/`consume`
- Context mode (10 threads, `--spread` CPUs 0–9, `base` and `v0538` only):
  - `public_hash` (fresh) — directly reproduces `0.5.38` History's placement and framing
- Repetitions: **2 batches × 8 paired rounds** (global rotate-and-reverse order), **budget cap: 450 s/batch, 600 s total** (~120–180 s expected runtime at ~100 ms/decode).

## Frozen Pre-Run Prediction & Decision Rule

- **Framing gap:** `(public_hash_warm - public_ep_warm)` accounts for **`≥ 50%`** of `(public_hash_fresh - internal_ep_warm)` (~8–10 ms wall, ~75–100 ms CPU on i9-10900K), because `ab::Hash::update` saturates the calling thread and removes it from cooperative decoding (`main` drops from ~30% of blocks toward ~0–5%, approaching `10/9` × 9-worker wall).
- **Affinity gap:** `spread` (CPUs 0–9) vs `unpinned` (CPUs 0–19) is `≤ 1.0 ms` (matching `0.5.38` History: 10T pinned `108.07 ms` / `1049.6 ms` CPU vs 12T unpinned `108.73 ms` / `1049.4 ms` CPU).
- **Decoder delta (`v0538` vs `r3789`):** on matched `internal_ep` warm, `r3789` (`b607368c`) leads `v0538` (`d89d109f`) by ~`20–35 ms` CPU (~`2.5–4.6 ms` wall).
- **Adapter patch (`cand` vs `base`):** removes `1,724` unconditional mutex locks/decode (`932` `recycle` + `792` `small_blocks`) plus `spare_reuses` locks on cooperative main decodes and `1,724` binary searches; expected wall effect small (`0.985–1.005×`) with RSS ratio `≤ 1.01`.
  - **KEEP `cand` for PR** only if exactness/malformed parity pass 100%, RSS ratio `≤ 1.01`, and both `default` and `jcc32` show `ci95_hi ≤ 1.005` on `public_ep` and `public_hash` with a confirmed gain on at least one build.
  - **DROP `cand`** (keep only the reconciliation) if neither build clears `1.000` or if either build regresses.
- Secondary check: run `check_all.py` (5 held-out corpora: `text`, `runs`, `pattern`, `records`, `random`) and `par_fused` malformed parity on every arm before scoring.
