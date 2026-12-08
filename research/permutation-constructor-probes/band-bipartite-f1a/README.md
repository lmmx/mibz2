# Band-Space Disjoint-Class Contraction (`BandBipartite`) for `f1a`

Standalone `#![forbid(unsafe_code)]` constructor-golf probe for claim [`permutation-constructor-golf`](../../../frontier/claims/permutation-constructor-golf.toml).

- **Frozen pre-data protocol:** [`protocol.md`](protocol.md) (committed at `b0ac841f1dca479e75b37ebfb2d65d482fdc0a1b` before any timing data)
- **Immutable constructor receipt:** [`frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md`](../../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md)
- **`v3` (census-recorded interval replay):** protocol [`protocol-v3.md`](protocol-v3.md), receipt [`2026-11-30-band-bipartite-f1a-v3-interval-replay.md`](../../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v3-interval-replay.md), logs `data/heldout_v3_container.txt`, `data/exact_v3_container.txt`
- **Raw held-out & guard logs:** [`data/heldout_baseline.txt`](data/heldout_baseline.txt), [`data/heldout_native.txt`](data/heldout_native.txt)

## Reproducing

```bash
# Unit tests: 873 exhaustive small permutations (n=1..=6, 5,039 orbit checks + 5 invalid-input checks),
# 13 synthetic BWT/non-BWT multicycle cases, and 3 deterministic guard corpora
cargo test --release --manifest-path research/permutation-constructor-probes/band-bipartite-f1a/Cargo.toml

# Build baseline x86-64 binary and run full exactness + held-out benchmark (requires wikidata.bz2 from origin/bench-data)
cargo build --release --manifest-path research/permutation-constructor-probes/band-bipartite-f1a/Cargo.toml
taskset -c 0 research/permutation-constructor-probes/band-bipartite-f1a/target/release/band-bipartite-f1a exact /path/to/wikidata.bz2
taskset -c 0 research/permutation-constructor-probes/band-bipartite-f1a/target/release/band-bipartite-f1a bench /path/to/wikidata.bz2 --repeats 7 --min-cut 0.15

# Native (-C target-cpu=native)
RUSTFLAGS="-C target-cpu=native" cargo build --release --manifest-path research/permutation-constructor-probes/band-bipartite-f1a/Cargo.toml --target-dir research/permutation-constructor-probes/band-bipartite-f1a/target/native
taskset -c 0 research/permutation-constructor-probes/band-bipartite-f1a/target/native/release/band-bipartite-f1a bench /path/to/wikidata.bz2 --repeats 7 --min-cut 0.15
```

## Summary of Findings

1. **Exactness & zero-chase contract:** `BandBipartite` replaces `Open`'s `A6c` edge wiring with zero reads from `edges[0..m]` and zero row-graph pointer chasing, using a disjoint word-code bipartition (`A ∩ B = ∅`) that mathematically guarantees the eliminated vertex set `S` is an independent set on every finite bijection (single-cycle or multi-cycle). Verified 100% exact across `5,039/5,039` exhaustive `n=1..=6` orbit checks (+ 5/5 invalid rejected), `104/104` synthetic/multicycle, `192/192` guard, `1,864/1,864` admitted Wikidata (`0` one-use inline words), and `1,584/1,584` forced non-admitted Wikidata checks in both builds.
2. **Constructor-golf progression (`v1 -> v2`) on held-out `wikidata[117..233]` (`116` blocks, `104.40M` rows, 7 repeats, native COLD):**
   - `v1_B2_compact`: `C = 688.82 ms`, `E = 101.50 ms`, `C+E = 790.32 ms` (`vis = 10.083M`, `rep = 416.8 KiB/b`, `0` 1-use).
   - `v2_B2_compact` (1-pass `outq` A6a + L1d active-byte remapping + band-order sequential wiring): `C = 557.61 ms` (`-19.1%` vs v1), `E = 97.18 ms` (`-22.8 ms` / `0.810×` vs `ctrl_fwd`), `C+E = 654.82 ms`.
   - `v2_B4_lit_only`: `C = 490.63 ms` (`-28.8%` vs v1; `16–18×` faster than `#992`'s offline RePair `8,335–8,772 ms`), `E = 101.34 ms`, `C+E = 591.98 ms` (`pk_scratch = 1,619.8 KiB`).
   - Controls: `ctrl_fwd` `C = 144.11 ms`, `E = 119.99 ms`, `C+E = 263.91 ms`; `ctrl_fwd_4lane` `C = 145.60 ms`, `E = 111.94 ms`, `C+E = 257.67 ms`.
3. **Scoped obstruction (answering the band-space open question):** Thin runs shatter `Open`'s `~7,100` bands/block into **`61,932` `(thin_run ∩ band ∩ dst_band)` intersection intervals/block** (`1.88` rows/interval on held-out; `1.78` on train), so `L`-order band intersection is `O(R_thin + B) ≈ 0.54 m`, NOT `O(B)`. Combined with the `<= 50%` single-round independent-set ceiling (`-25.5%` achieved, `edges = 339.5 KiB/b` still > 256 KiB L2), `ΔC = +346.5..+449.2 ms` fails both H1 (`< 30.6 ms` / `< 95.9 ms`) and H2 (paid `C+E`).
4. **Guard failure preserved (`guard_random`):** `min_cut_frac = 0.15` alone did not trigger fallback on `8×100k` uniform random bytes (`7,866` Poisson-collision digrams with global count `>= 2` across multiple cycles -> `18,949` 1-use marked-cycle visits and `4.3×` `C+E` regression). Future guards must gate on mean reuse per minted code (`elim_total / #fused_codes >= 8..16`), not raw `elim_total / m`.

## Coarse destination-directory diagnostic (v7)

[protocol-v7.md](protocol-v7.md) freezes one 128-row directory against v6's 32-row
directory. `directory-exact` compares complete product metrics and output for
both forced and guarded routes. `directory-bench` compares only v6/v7 and forward
controls, preserving separate reusable buffers for every arm so their retained
directory sizes do not contaminate each other's scratch accounting. Original
`bench`/`train` commands retain their shared-buffer behavior.

```bash
# With the standalone binary built in baseline and native modes:
$BIN exact corpora/wikidata.bz2
$BIN directory-exact corpora/wikidata.bz2
# Run once per build only after exactness; all raw phase repeats are emitted.
taskset -c 0 "$BIN" directory-bench corpora/wikidata.bz2 --repeats 7
python3 research/permutation-constructor-probes/band-bipartite-f1a/data/summarize_v7.py LOG...
```

The new command labels the 64 MiB eviction regime `EVICT64`: it is not proof of
cold LLC on a machine with a larger cache. Scratch is the existing v6 accounting
of live vector lengths and hash allocations, not total process RSS or all retained
allocator capacity. The immutable receipt records this limit and process peak RSS.
If `lbzip2` is absent, `data/build_corpus_v7.py` reconstructs this specific canonical
corpus from fetched `origin/bench-data`, verifies window hashes and libbzip2 CRCs,
and refuses anything other than the manifest's exact final corpus hash.
