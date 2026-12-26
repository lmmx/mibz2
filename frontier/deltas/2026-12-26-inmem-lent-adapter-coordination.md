claim: decoder-composition--inmem-lent-adapter-coordination
by: antigravity
outcome: done
verdict: handed-off
evidence: branch research/inmem-lent-adapter-coordination (base bfa29cfd1ed54bc47b1376b6f72c2fbd9b8522b0); 0.5.38 History bundle origin/evidence release-scaling/in-memory-20261225T230622Z.tar.gz at 1d32e4c0 (sha256 61dcb0e0c25abb1aec0a42fdc5113de0fd83380cdd9f6e2f7a5479d3131f2b9c); #3857 bundle factorial-sstar-confirm-i9/run-20261221T115748Z.tar.gz; #3789 pins 6efb039e/b607368c; local results under research/composition-probes/inmem-lent-adapter-coordination/results/

# Reconcile `BzReader::parallel_in_memory` (`fill_buf`) vs `#3789` and fuse `par_fused` delivery locks

**Reconciliation (13.58 ms gap: 108.07 ms `0.5.38` History vs 94.494 ms `#3789` on i9-10900K, Wikidata ×4, 10T):**
- **Consumer hashing dominates the framing gap (~9 ms wall, ~79 ms CPU):** `0.5.38` History (`d89d109f`, `runs.jsonl`) times `ab::Hash::update` over all 838.8 MB inside `drain_lent` (`108.07 ms`, `~1,028.6 ms` timed CPU after subtracting `21.0 ms` file read; `main` thread at `0.12–0.13 s` total while 9 workers are `0.09 s` each). `#3857` `S*` (`decode_into_with_stats`, warm, byte-count sink, unpinned) measured `99.10 ms` (`950.1 ms` CPU). Locally, `ab::Hash::update` added `+89.5..+92.5 ms` CPU (`t_sink_ms` `110.9–140.6 ms` vs `0.35 ms`) and dropped `main_decoded` from `500 → 386` blocks (`−114` blocks helped by `main`).
- **Thread affinity is not the gap (≤ 0.7 ms):** in `0.5.38` History's `runs.jsonl`, 10T pinned (`cpus=0..9`) is `108.07 ms / 1,049.6 ms` CPU, 12T unpinned is `108.73 ms / 1,049.4 ms` CPU, and 20T unpinned is `108.84 ms / 1,048.5 ms` CPU.
- **Residual decoder delta (`~4.60 ms` wall / `~25.1 ms` CPU on i9):** `#3857` `S*` (`99.10 ms / 950.1 ms` CPU) vs `#3789` `b607368c` (`94.494 ms / 925 ms` CPU, with `split-flatq`, whose `runs_10t` regression `#3800` STOPped). `src/pooled/par_fused.rs` is byte-identical across `b607368c`, `v0.5.38`, and `master`. On our 4-vCPU Xeon VM, `v0.5.38` vs `b607368c` is unresolved (`1.0314 [0.9581, 1.1103]` CPU), while `master` (`+settled-ranks`, `#4027`) already beats `v0.5.38` (`0.9460 [0.9174, 0.9756]` CPU on `internal_ep` warm).

**Cheapest viable adapter change (branch-only, `#![forbid(unsafe_code)]`, zero public API change, zero defaults changed):**
- In `src/pooled/par_fused.rs`: fused `recycle` + `try_take` into `try_take_with_recycle` (`−932` unconditional locks/decode on Wikidata ×4), lock-free caller `spare` reuse on cooperative `main` decodes (`take_buf_with_spare`), lock-free `small_blocks: AtomicU64` (`−792` unconditional locks/decode), drop rejected `Vec<u8>` outside `pool.state` mutex, and monotonic `Walk::cursor` replacing `binary_search`. Zero extra memory (`RSS ratio 1.0000` on all 6 paired cells).
- Paired AB/BA on shared 4-vCPU Xeon VM (10 rounds/cell, unresolved under host contention): `cpu` gmean `0.9781–1.0171` (all CIs span `1.000`), `wall` gmean `0.9762–1.0550`. Deterministic lock savings verified by `caller_stats_and_fused_recycle_verify_invariants`.
- **Verification:** 14/14 exact hash matches across Wikidata ×4/×1 and 5 held-out corpora (`text`, `runs`, `pattern`, `records`, `random`) on both `internal_hash` and `public_hash`; all `pooled::par_fused::` and `read::` tests pass; `--no-default-features`, `--no-default-features --features par-fused`, `clippy -D warnings`, `fmt --check`, and `jcc32` smoke check clean.

**Proposed next step (not queued; `#4110`/`#4111`/`#4113` untouched):** `research/composition-probes/inmem-lent-adapter-coordination/i9-diagnostic.md` (`bench-inmem-lent-gap-i9`, 2×8 paired rounds, `budget_seconds=600`).

incidents: none
