# Run-Space Move Doubling & Variable-Depth Balanced Band Walk

Bounded capability investigation (`decoder-composition--move-doubling-band-walk`, `#![forbid(unsafe_code)]`) testing whether run-space Move-structure doubling ($M_1 \to M_2 \to M_4 \to M_8 \to M_{16}$) and variable-depth balanced Move tables (`VarMove`) can replace `mibz2::bwt::OpenCells` or `mibz2::bwt::Segmented` on paid `C + E` and memory, and resolving `transport-geometry` Question #2 (replacing `v5_band_native_k8`'s shift directory with a move-pointer chain).

## Modules

- `src/move_table.rs` — Theorem 1 $O(r_k)$ zero-sort child-pointer Move doubling (`build_m1_from_runs`, `build_m1_from_ll`, `double_move`, `double_move_8_to_16`), Nishimoto–Tabei $d$-balancing (`balance_move`), Theorem 2 `HAS_GUARD` zero-split $k$-successor multi-lane sentinel walks (`setup_guards`, `walk_fixed_multilane`, `walk_soa_multilane`, `walk_move16_multilane`).
- `src/varmove.rs` — High-byte-packed branchless 1-store `VarBand16` (`build_varmove_capped`), Theorem 3 variable-depth balancing (`balance_varmove`, `audit_overlap_multiplicity`, `varmove_potential`), explicit $K_{\max}=2, d=2$ sharpness counterexample (`verify_theorem3_counterexample`), and generalized `rem < step_k` multi-lane sentinel walk.
- `src/fast_walk.rs` — Zero-`memset` slab reuse, carry-forward 1-load/step 4-lane & 8-lane 64-step batched walkers (`MoveK`, `Move16Aos`, `VarMove`), `balance_move16`, and zero-setup `PrebuiltPlan` consumer paths.
- `src/lib.rs` — Reference `ref_walk_back` and Stage 0 exhaustive unit tests (all 510 binary $L$, all 363 ternary $L$, 500 seeded random multicycle/periodic $L$, Theorem 3 sharpness counterexample).
- `src/main.rs` — CLI (`build-wikidata`, `verify`, `census`, `profile-c`, `bench`).

## Summary of Results

Full frozen contract (§1) and append-only experimental record (§2) are in `INVESTIGATION.md`; raw archived TSVs and SHA-256 manifest live in `data/`.

| Stage | Frozen Outcome | Key Evidence |
|---|---|---|
| Stage 0 (Theorems 1–3 & Exactness) | **PASS (`0` failures)** | 510 binary + 363 ternary + 500 seeded random + 490/490 real blocks × 12 arms (`5,880/5,880` bit-exact, `data/verify.log`); Theorem 3 sharpness counterexample verified ($\mu_{\max}=2, \Delta\Psi=0$ at $K_{\max}=2, d=2$). |
| Stage 1 (Prebuilt Consumer) | **PARTIAL PASS / SCOPED CACHE-HIERARCHY OBSTRUCTION** | Round 3 zero-setup carry-forward walkers (`pre_m16_b4_4lf`: `429.9 ms` JCC-32B / `484.7 ms` def; `pre_m8_b2_8lf`: `443.5 / 500.1 ms`; `pre_vm4_b_4lf`: `508.2 / 566.6 ms` at `145.2 MB`) beat `pre_m1_1l` (`3,696 ms`) **`6.5×–8.6×`** and beat `v5_band_native_k8`'s shift directory (`972–1,034 ms`) **`1.9×–2.4×`** (resolving `transport-geometry` Q#2), but lose `1.80×–2.16×` to `ctrl_open_paid` (`224.0 / 262.0 ms`, `0.51 MB/blk`) on `wiki_heldout` and `1.32×` to `ctrl_seg_paid` on `text` because full-domain $O(r_k)$ tables (`1.25–6.20 MB/blk`) thrash L2/L3. |
| Stage 2 (Paid Online `C + E`) | **SCOPED OBSTRUCTION** | Even `M_1` alone (`216.7 ms` on `wiki_heldout`) consumes `83%–97%` of `OpenCells`'s entire `C + E`; full paid `C` (`3,078–7,949 ms` on `wiki_heldout`, `1,784–8,494 ms` on `text`) is `12×–30×` slower than `OpenCells` and `37×–162×` slower than `Segmented`. |

## Reproducing

```bash
cd research/composition-probes/move-doubling-band-walk
cargo test --release
cargo clippy --release --all-targets -- -D warnings

# Verify SHA-256 manifest of archived raw evidence:
(cd data && sha256sum -c MANIFEST.sha256)

# Re-run real-corpus verification, census, construction profile, or benchmarks
# (requires wikidata.bz2 and ab gen 4 corpora under $CORP):
taskset -c 0 cargo run --release -- verify "$CORP"
taskset -c 0 cargo run --release -- census "$CORP"
taskset -c 0 cargo run --release -- profile-c "$CORP"
taskset -c 0 cargo run --release -- bench "$CORP" prebuilt wiki warm 11
```
