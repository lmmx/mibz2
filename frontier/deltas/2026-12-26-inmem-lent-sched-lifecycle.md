by: peer-inmem-lent-sched-lifecycle
outcome: research-branch
branch: research/inmem-lent-sched-lifecycle-20261226

**Reconciliation of `BzReader::parallel_in_memory` (`fill_buf`, `0.5.38` History `7.762 GB/s`, `108.07 ms`) vs `#3789` (`8.877 GB/s`, `94.494 ms`) and `S1+S2` scheduling/buffer-lifecycle reduction in `src/pooled/par_fused.rs`.**

## 1. Historical Anchor Decomposition (+13.58 ms total, WD ×4 838,800,784 B, 10T unpinned i9-10900K)
- `#3789` (`b607368c`, `split-flatq + retained-ranks + worker-kernel-stack + par-fused`, warm, endpoints-only): **94.494 ms** (`8.877 GB/s`).
- `#3857` `S*` (`arm15_RBSM`, same `decode_into_with_stats` warm endpoints-only clock in `v5/clock.rs`, no `split-flatq`, + Atlas `B`/`S`/`M`): **98.64 ms** (`8.50 GB/s`) → **`+4.15 ms` (30.5%)** decoder-kernel delta (`split-flatq` stopped in `#3800`).
- `0.5.38` History (`d89d109f5`, `BzReader::parallel_in_memory` `fill_buf`, fresh cold process, `examples/ab.rs::Hash::update`, no `settled-ranks`): **108.07 ms** (`7.7615 GB/s`) → **`+9.43 ms` (69.5%)** API/harness delta.
- `ab::Hash::update` asm is scalar 4-lane `imul %rcx, %rax` + `rol $0x1f` (not vectorized): `104.85M` `imul`s on 838.8 MB (≥ 21.4 ms pure port-1 floor at 4.9 GHz Comet Lake); isolated VM rate `5.852 GB/s` (`21.73 ms` on 127.2 MB `wiki_synth_x4`). Running it inside `decode_into_with_stats` dropped `main_dec` from `37 → 32` (warm) and `36 → 31` (fresh) at 4T (thread-stealing on the 10th core).
- Cold vs warm minor page faults on `wiki_synth_x4`: `5,857–5,871` vs `2,096–2,182` (4T) and `14,952–15,048` vs `5,757–6,758` (10T counter sanity, oversubscribed on 4 vCPU).
- Matched `HEAD` (`bfa29cfd`) `internal_endpoints` vs `public_endpoints` (4T warm, 5 interleaved rounds): `151.20 ms` (CPU `195 ms`, minflt `2096`) vs `146.94 ms` (CPU `185 ms`, minflt `2182`) — no material adapter gap once consumer work and warm-up match.

## 2. Kept Mechanism (`S1+S2` in `src/pooled/par_fused.rs`, `#![forbid(unsafe_code)]`, 0 `Cargo.toml` edits)
- **S1:** single-spawn fused scan+decode team (`OnceLock<Option<Meta>>` + `ScanState` + `worker_entry`); cuts OS thread spawns+joins by 50% (`18 → 9` at 10T, `6 → 3` at 4T, `2 → 1` at 2T).
- **S2:** fused `try_take_with_recycle` (single lock per delivered block), local `small_blocks` folded on `publish` (zero locks for `< 64 KiB` blocks), and `wakes_in_flight`-guarded cascade `work_cv.notify_one()` (exact 1:1 wakeups, `wna: 111 → 1`, `wn1: 24 == wwait: 24`, `wwasted: 2` on `wiki_synth_x4 T=10`; `locks: 754 → 610`).
- **S3 (`READY_BYTE_CAP: 32 → 16 MiB`) reverted:** cut `miss 40 → 27` and `alloc_miss 38.7 → 25.8 MB` on `wiki_synth_x4 T=10`, **but** raised `wwait 24 → 54` (2.25×) and `wwasted 2 → 21` (10.5×). Deferred to the proposed i9 diagnostic as an optional 3rd arm.
- Respected prior stops: `pooled-buffer-affinity-i9` (8 Dec 2026) and `split-flatq` (`#3800`).

## 3. Validation & Next Action
- Passed: all 5 `pooled::par_fused::tests` (exact single/multistream, empty streams, false magics + runt pooling, malformed/truncated parity, `BzReader::parallel_in_memory_as` lent + early drop), `read::tests::miri_sequential_default_cells_route`, exact byte/endpoint/`DefaultHasher` parity across 7 held-out corpora (`wiki_synth_x4`, `text_like_x4`, `small_100k`, `pattern`, `runs`, `random`, `mixed`), and matched `nm -S` codegen (`take_buf` −23.6%, `decode_candidate` −22.7%).
- **Next action:** if desired after `#4110/#4111/#4113`, run the proposed short (~5 min) matched i9 diagnostic in `research/inmem-lent-sched-lifecycle/README.md` (`base` vs `s1s2` vs optional `s1s2_cap16`, fresh & warm, `endpoints` & `ab_hash`). No queue edit, no heavy CI, no production merge here.
