claim: explore--mathematical-sourcing-2026-12-20
by: antigravity
outcome: done
evidence: docs/journal/2026-12-20-mathematical-sourcing.md; research/lean-bwt/LeanBwt/{NestedRef,MathBridges}.lean (lake build 1869 jobs, 0 warnings, 0 sorry); research/explorations/mathematical-sourcing-2026-12-20/{census-233.txt,micro-bench-233.txt,price-bridges-r2-r3.txt}

**Verdict: NO-GO / STOP across all mathematical bridges tested (none clears the ≥3% paid paper gate vs `10t_par_fused` `110.04 ms` or `worker-kernel-stack` `102.47 ms` `plan.py` / `101.13 ms` i9); all proved identities preserved in Lean 4 (zero `sorry`).** No `src/` changes and no i9 recipe queued.

**What changed:**
- `research/lean-bwt/LeanBwt/NestedRef.lean` & `research/lean-bwt/LeanBwt/MathBridges.lean` (exported from `LeanBwt.lean`): zero-`sorry`, zero-warning Lean 4 theorems covering nested referenced first-return (`nested_returnWord_exact`, `nestedRef_chases_eq_m1`, `refWordIET_step_expand`), Optimal-Transport literal factoring (`lf_preserves_F`, `literal_returnWord_eq_F`, `returnWord_head_eq_F`), PGM descent lower bound (`descents_add_one_le_transPieces`), `SL(2,ℤ)` horizontal-shear invariance (`cyclicBreaks_shift`), return-word class conservation (`countEdgeClasses_sum`, `countEdgeClasses_long_eq`, `packedEdgeBytes_mono_bits`), and Bridge I `F`-bucket coordinate factorization (`monotone_FCol`, `bucketStart_add_bucketOffset`, `bucketOffset_lt_pow15`, `bridgeI_lfm_exact`).
- `research/explorations/mathematical-sourcing-2026-12-20/`: safe-Rust `#![forbid(unsafe_code)]` 233-block Open Wikidata census (`harness/src/main.rs`) and interleaved micro-kernel benchmark (`harness/src/bin/micro_bench.rs`), Lean/Python verifiers (`nested_ref_verify.py`, `verify_bridges.py`), and `plan.py` pricing scripts (`first_bridge_price.py`, `price_bridges.py`) with saved outputs (`census-233.txt`, `micro-bench-233.txt`, `price-bridges-r2-r3.txt`).
- `docs/journal/2026-12-20-mathematical-sourcing.md`: full Setup + Checkpoints 1–5 (First Bridge, Round 1 broad pass of 18 kitchen-sink + 5 species/synthesis + 3 new frameworks, Round 2 Lean proofs + census + micro-kernel pricing + forecast scoring, Round 3 mutations M1–M4 + synthesis).

**Key results (all on 233 Open Wikidata blocks, `m = 26,567,581`; non-Open `198/431` blocks = `8,895 B` = `0.00424%` unchanged):**
- **First Bridge (`NestedRef`):** Proved exact reference-chasing conservation `∑ |r₂(x)| = |B₁|` (`233/233` single-cycle). Chain 1 (`fixed:GF:1:4 -> "`) STOP: `116.31–160.00 ms` (`C₁+C₂ = 555.8 ms` ×4 optimistic > Open `359.4 ms`). Chain 2 (`Open(L=16) -> "`) STOP: `116.58 ms` min / `149.32 ms` real (`distinct_ref_toks = 17.21M`, `1.54×` dedup; `C₂` budget `106.9 ms` vs `169.7–455.9 ms`).
- **Round 1:** 22 frameworks dropped/already-shipped/relabel (`LONG` dedup already shipped in `self.spelling`; `RankGaps` already shipped in `#3786` `A1`). Surviving: Bridge A (`F_kept` literal factoring), Bridge G (`des(Psi_m) = 0.80%`, `mean run = 125.5`), Bridge H (`N←/N→ = 0.5780`, STOP `127.32 ms` `+15.70%`), Bridge I (`max_fbucket_m = 31,256 < 2^15`).
- **Round 2 & 3 (`plan.py` calibrated i9 model + `COMPOSITION_OVERLAP_ALPHA = 0.1641` + micro-kernel):**
  - `Bridge A-2.00B`: free ceiling `104.33 ms (-5.19%)`, **STOP** paid — `base+u16` alone `+30.07 ms` scaled ×4 (`107.45 ms`, `-2.35% < 3%`), disjoint full `132.61 ms (+20.51%)`.
  - `Bridge I` (`3B` bwd `LF_m`): free ceiling `107.07 ms (-2.70% < 3%)`, unpack+nonlit `109.51 ms (-0.48%)`, full `+wire+rev` `113.38 ms (+3.03%)` — **STOP**. (Caught `objdump` bounds-check trap: `buf[o..o+4].try_into()` cut `3B` fwd VM `1.447× -> 0.920×`.)
  - `M1` (fused `16B ChunkHeader`): `K=6` `109.01 ms` free / `127.34 ms` paid (`L1=131.3%`); `K=5` `112.19 ms` free / `125.84 ms` paid (`L1=153.3%`) — **STOP**.
  - `M2` (17b/18b routed, `187/233` vs `46/233`): `104.67 ms` free / `110.20 ms` paid (`+0.14%`) — **STOP**.
  - `M3` (split `1B+2B LF_m`): VM illusion `0.879×` caught by i9 cache sim (`L1=167.3%`, `L2=32.81% > 32.04%` → `116.93 ms` free, `+6.26%`) — **STOP**.
  - `M4` (`K=7,8`, `Ψ^k`): dominated by `K=6`/`K=5` on `exc_smart` (`4.95%`, `6.64%`) and `mixed_F` (`6.6%`, `11.8%`) — **STOP**.

**What's next:** Future mathematical sourcing toward `83.88 ms` (`10 GB/s`) from `A1 retained ranks` (`94.49 ms`, `8.88 GB/s`, needing `~-100 ms` CPU ×4) should target **constructor work deletion** or **pre-Open stages** (`huffman_scan`, `mtf_rle2`, `pass1`, `induction`), not edge repacking (whose entire `4B -> 2B` free ceiling is only `-54.94 ms` CPU ×4).
**Incidents:** none
**Utility:** 2 | Closes nested referenced induction, `F_kept`-factored edge packing, `LF_m` `15-bit` offsets, and fused chunk headers with exact Lean 4 zero-`sorry` proofs and calibrated i9+micro-kernel pricing, preventing wasted `src/`/i9 churn.
