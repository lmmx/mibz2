# `top3gram-multisentinel-induction` (`v5`)

Standalone `#![forbid(unsafe_code)]` constructor-golf investigation for exact `top_3gram_flat_c32_1lane` under `permutation-constructor-golf`, drawing on [`../top3gram-flat-c32`](../top3gram-flat-c32) for bit-identical in-binary controls (`ctrl_open_fwd_4lane`, `v2_back_trie_mlp4`, `v4d_endpoint_direct7`).

- **Frozen pre-data registration:** [`registration.md`](registration.md) (commit `ba08a861`, SHA-256 `c791569cc894efeb736a9c2ddde64cc278cd37ad72a1f7b7a689571237ec21d6`)
- **Formal proofs:** [`PROOFS.md`](PROOFS.md) (Theorem 1 Multi-Sentinel K-Lane Invariance, Theorem 2 Width Monotonicity / `u16` Closure, Theorem 3 F-Bucket Order Invariance & Surgical Conjugation)
- **Frozen Stage 3 implementation commit:** `6902dfe1ab60697e51faa226425c7a1da7bb222d`
- **Immutable constructor receipt:** [`frontier/atlas/constructors/2026-12-02-top3gram-v5-multisentinel-induction.md`](../../../frontier/atlas/constructors/2026-12-02-top3gram-v5-multisentinel-induction.md)
- **Structured findings:** [`findings.tsv`](findings.tsv)

## Variants Tested (Append-Only)

| Variant | Mechanism | Stage 2 Train `C/v4d` (EVICT64) | Stage 3 Held-Out `C/v4d` | Outcome |
|---|---|---:|---:|---|
| `v5a_soa_k1` | Unpacked SoA (`links0`, `links1`, `widths`, `words`), `K=1` | `1.0139x` | — | Diagnostic baseline |
| `v5b_ms_k2` / `v5c_ms_k4` / `v5d_ms_k8` | Exact Multi-Sentinel Round-Robin `K in {2, 4, 8}` (Theorem 1) | `1.0641x` / `1.1898x` / `1.2746x` | — | **Falsified on CPU** (cuts steps `-2.66%` / rules `-5.63%`, but multiplies L1d pressure and breaks register-carrying) |
| `v5e_reg_soa` | Register-carried `K=1` SoA + 4-pass `tbl` | `1.0916x` | — | Superseded (`elim -28%`, regressed `tbl`) |
| `v5f_u128_inline` | 15-byte inline `u128` handles | `1.0854x` | — | **Falsified on CPU** (cuts rules `-31.3%`, doubles `words`/`long_rules` traffic) |
| `v5g_opt_soa` | Fixed-65536 zero-bounds-check SoA + single-pass `tbl` + `extend_from_within` `mat` | `0.9433x` | `0.8793–0.9803x` | Stage 3 ablation (narrow `<65,516` only) |
| **`v5h_fused_surgical`** | **Narrow (`u16`) + wide (`u32`) fused Pass-1a + O(2-bucket) surgical conjugation (Theorem 3) + zero-tail-write register-carried `elim` + zero-alloc `guard_random` fast decline** | **`0.7325x`** | **`0.6705–0.7386x`** (`4/4 VALID`, zero overlap) | **Rule A PASS (4/4 VALID)**; Rule B FAIL (`1.56–1.65x ctrl4`); Rule C PASS (`guard_runs` `1.03–1.05x`, `guard_random` `1.01–1.02x`) |

## Reproducing

```bash
# Stage 1 Python verification (17,694 checks, 0 failures)
python3 research/permutation-constructor-probes/top3gram-multisentinel-induction/verify_multisentinel.py

# Stage 3 Rust exactness & benchmarks (requires canonical corpora/wikidata.bz2, sha256 82f65ace...)
MANIFEST=research/permutation-constructor-probes/top3gram-multisentinel-induction/Cargo.toml
cargo build --release --manifest-path "$MANIFEST"
BIN=research/permutation-constructor-probes/top3gram-multisentinel-induction/target/release/top3gram-multisentinel-induction
"$BIN" exact corpora/wikidata.bz2
taskset -c 0 "$BIN" bench corpora/wikidata.bz2 --split heldout --repeats 7 --arms ctrl4,v2,v4d,v5g,v5h
taskset -c 0 "$BIN" guards --repeats 5 --arms ctrl4,v2,v4d,v5g,v5h

# Verify raw evidence checksums and recompute summary table
python3 research/permutation-constructor-probes/top3gram-multisentinel-induction/summarize.py
(cd research/permutation-constructor-probes/top3gram-multisentinel-induction/data && sha256sum -c MANIFEST.sha256)
```
