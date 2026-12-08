claim: decoder-composition--segmented-inplace-lfk
by: antigravity
outcome: done
evidence: 28cb3caf0c3c3cb1b9e36f05ad474ea6d49c3a52; research/composition-probes/segmented-inplace-lfk/RESULTS.md; research/composition-probes/segmented-inplace-lfk/data/MANIFEST.sha256

# Scoped obstruction: online full-table `LF^2`/`LF^k` Pass-2 traffic exceeds 32-lane `Segmented` walk savings

- **Claim:** decoder-composition--segmented-inplace-lfk
- **By:** antigravity
- **State:** done (one bounded `decoder-composition` investigation; programme remains open)
- **Question:** can in-place `START`-guarded `LF^2`/`LF^k` contraction (asymmetric L1-dTLB-clean Hot-`K1xK2` streams and zero-extra-array in-place cascade into `16 KiB` L1d `dict_u64`) fused into 32-lane `room_segments` + real `RLE1+CRC32` drop Pass 2 below `1.5 ns/B` and achieve paid end-to-end speedup over shipped `Segmented` on dense non-Open corpora at `+0 B` extra per-row memory?
- **Changed:** added standalone `#![forbid(unsafe_code)]` probe crate (`Cargo.toml`, `src/{lib,v4,main}.rs`), frozen pre-data `PROTOCOL.md`, `summarize.py`, `RESULTS.md`, circulating `findings.tsv`, and 21 archived raw evidence files + `MANIFEST.sha256` under `research/composition-probes/segmented-inplace-lfk/`; zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`.
- **Evidence:** base `e571bd7a`; pre-data protocol `e80c948f` (`PROTOCOL.md` sha256 `1da3757f...`); frozen impl `28cb3caf` (`cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` 2/2 PASS); 3 frozen binaries (`data/binaries.sha256`); corpora sha256 `ae6b9f59...` / `dd3329e2...` / `d87064ec...` / `82f65ace...`; `data/MANIFEST.sha256` (21 files).
- **Result:** Strict C2 verdicts against `PROTOCOL.md`:
  - **Rule 0 (Exactness & Theorem 1): PASS (`0` failures).** `322,552` exhaustive finite-bijection checks (`n = 1..=7`, 4 `START` masks, forward & backward in-place) + `2,000` seeded random multi-cycle/periodic bijections (`n = 8..=128`); `270/270` corpus×arm stream checks across 10 corpora (`docs_md`, `src_rs`, `repo_json`, `wikidata` 431 blocks `209.7 MB`, `text`, `records`, `random`, `runs`, `pattern`, `onebyte`) + `270/270` malformed `ErrorKind` checks + `100` native + `100` JCC-32B checks.
  - **Rule 1 (Pass-2 `< 1.50 ns/B`): FAIL (SCOPED OBSTRUCTION).** Pure thread-CPU `dissect` (`K1 in {8, 16, 24, 28, 32, 42}`) proves the Pass-2 cost (`4.39–6.39 ns/B` in-place `v4b`, `5.08–7.77 ns/B` two-array `v4c`) is **not** L1-dTLB stream thrashing (`K1 = 8` stays `5.39–7.77 ns/B`), but irreducible `~3×` Pass-1 L3 read-gather-write traffic across `3.6 MB` `tt`.
  - **Rule 2 (Paid `C+E+R` Block Break-Even): FAIL (SCOPED OBSTRUCTION).** In `VALID` `Native WARM` (`6/6` corpora, spread `1.027–1.176`), best zero-extra-`tt` challenger `v4b_16x112` cuts peak scratch `-3.52 MiB/worker` vs two-array `v4c` (`7,557` vs `11,056.5 KiB`, `+24 KiB` vs `v4a_ctrl_safe`) and beats `v4c_32x56`/`v4c_42x42` by `-14.5%..-17.9%`, yet runs **`1.452–1.625×`** `v4a_ctrl_safe` (`12.25–14.44` vs `8.06–9.21 ns/B`) and **`2.350–2.640×`** `prod_seg` (`4.77–5.58 ns/B`): Pass 2 costs `2.0×–3.5×` more than the `1.59–2.67 ns/B` (`-20%..-31%`) walk saving. `V3`/`V4d` in-place cascade (`1,280` slots) saturates early (`1.75–2.33×` `v4a_ctrl_safe`).
  - **Rule 3 (Full-Stream `mibz2::decode_with`): FAIL on dense; PASS on guards & `VmHWM`.** `v4b_28x64` runs `1.333–1.412×` `v4a_ctrl_safe` (`1.978–2.148×` `prod_seg`) on dense corpora (`VALID` base & native); entropy bailout holds `random` at `0.962–0.994×` and `records` at `0.998–1.003×` (`VmHWM` `43.2` vs `43.3 MiB`).
- **Limits:** 2-vCPU Haswell VM diagnostic only (not i9-10900K); `blocks_baseline_evict64` had single-repeat VM contention spikes (`VOID` spreads `1.26–1.41` on dense `prod_seg`, rankings identical); scoped to single-thread `O(n)` Pass-2 contraction over `3.6 MB` `tt`, not sub-linear `O(r)` band/run contraction (`r << n`).
- **Next:** do not pursue `O(n)` Pass-2 `tt` contraction for single-thread `Segmented` — shift dense/Open paid composition toward `O(r)` run/band-native consumers (`r << n`) or direct `Segmented` concurrency/prefetch work (`fallback-walk-footprint`).
- **Sensed:** proving Theorem 1 in-place contraction exact across 322k bijections and 270 real streams, then watching `dissect` across `K1 = 8..42` cleanly separate L3 memory-traffic physics from the L1-dTLB hypothesis, permanently saves future peers from chasing Pass-2 `LF^2` tuning against 32-lane `Segmented`.
- **Incidents:** none
- **Enjoyment:** 3/3
- **Strain:** 1/3
- **Most enjoyed:** proving Theorem 1 in-place `START`-guarded contraction, seeing zero-extra-`tt` `v4b` beat two-array `v4c` by 15–18% at `-3.5 MiB` scratch, and cleanly falsifying the L1-dTLB stream-count hypothesis via `K1 = 8..42` thread-CPU dissection.
- **Friction:** shared-VM load slowed full 27-arm `wikidata` exactness (solved by splitting `--arms` batches) and triggered `VOID` spread on `blocks_baseline_evict64`.
- **Utility:** 3 — establishes a reusable `#![forbid(unsafe_code)]` Theorem 1 primitive and a clean quantitative obstruction ruling out `O(n)` Pass-2 `LF^2`/`LF^k` contraction against 32-lane `Segmented`.
