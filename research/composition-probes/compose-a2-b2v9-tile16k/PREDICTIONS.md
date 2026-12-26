# Preregistered Wave 2 Predictions (Frozen Before Building Composed Binaries)

**Frozen:** 2026-12-26 (Wave 1), before compiling or running Callgrind/exactness tests on any composed Rust binary in Wave 2.
**Base commit:** `29ce1ebc82` (`origin/master`, v0.5.38 + `#4027`).
**Composed candidates to build & test:**
1. `stock` (unmodified `29ce1ebc82`)
2. `A2` (`patches/a2.patch`, from PR `#4109`)
3. `b2v9` (`patches/b2v9.patch`, from PR `#4111`)
4. `H81` (`patches/h81.patch`, from PR `#4111`)
5. `tile16k` (`patches/tile16k.patch`, from `a292752b`)
6. `A2 + b2v9` (safe Rust composition)
7. `A2 + b2v9 + tile16k` (safe Rust triple composition)
8. `A2 + H81 + tile16k` (safe Rust control vs `b2v9` triple)
9. `b2v9 + LB64` (PR `#4111` control; flags B5 unsafe + `h06` risk)
10. `A2 + b2v9 + tile16k + LB64` (quad composition; tests whether `A2` / `tile16k` mitigate or collide with `LB64`'s `+415k DL` and `-518k D1`!)

## Frozen Callgrind Additivity & Interaction Predictions

Measured on `decode_parallel` (and/or block-level `plan + finish`) under `--I1=32768,8,64 --D1=32768,8,64 --LL=16777216,16,64 --branch-sim=yes`:

1. **`A2 + b2v9` patch cleanliness:**
   - Prediction: `a2.patch` and `b2v9.patch` both touch `src/open.rs` and `src/open/out_tail_tour/program.rs`, and require at most minor non-semantic signature/context resolution (no algorithmic conflict). Zero new `unsafe` outside `#[forbid(unsafe_code)]`.
2. **`A2` effect on `decode_parallel` heap zeroing / `Ir` / `DL`:**
   - Prediction: On multi-worker `decode_parallel` (`W=4` / `W=10`) over Open-`Program` Wikidata blocks, `A2` reduces `Ir` and `D1mw`/`DLmw` associated with `buf.pre` tape re-zeroing (`calloc`/memset), while leaving single-worker Callgrind `Ir` nearly unchanged (`|ΔIr| <= 1%`) when `Program` buffers are not swapped between blocks of mismatched size.
   - Falsifier: If `A2` increases `DLmr + DLmw` by `> +2%` or fails to reduce multi-worker zeroing on `W=4`/`W=10`, retract `A2`'s `-1.09 ms` estimate.
3. **`b2v9` vs `H81` trade-off (replication on `29ce1ebc82`):**
   - Prediction: On real Wikidata blocks (`origin/bench-data: windows/wikidata-20261019`), `b2v9` cuts `Bcm` by `400k–550k` more than `H81` while executing `10M–18M` more `Ir` and incurring `+350k–+550k` more `D1` misses and `+60k–+120k` more `DL` misses.
   - Falsifier: If `b2v9` beats `H81` on `Ir` or `DL` as well as `Bcm`, revise the regime-crossover rule in `pareto.py` (which currently picks `b2v9` at low BW and `H81` at high BW).
4. **`tile16k` interaction with `A2`, `b2v9`, and `LB64`:**
   - Prediction (`tile16k` alone): `-2.0% to -3.5%` `D1mr` on Open-`Program` blocks for `+0.02% to +0.10%` `Ir` and `|ΔDL| <= 0.5%`.
   - Prediction (`tile16k` + `A2` + `b2v9`): **near-additive (`c_D1mr in [0.85, 1.05]`)** because `tile16k` acts on `Program::emit` (CRC + spelling L1d working set) while `b2v9` acts on `plan` (strip linking) and `A2` separates `self.tape` from `buf.pre`.
   - Prediction (`tile16k` + `LB64`): **sub-additive (`c_D1mr in [0.55, 0.90]`)** because `LB64` *already* reduces `finish` `D1` misses by `~980k` by removing width lookups during spelling!
   - **Important i9 caution (preregistered skepticism):** In Wave 1's `pareto.py`, `c_l1_l2 = [4, 12]` cyc/`D1mr` gave `tile16k = -1.25 ms`, which **assumes** L1d misses inside `Program::emit` are not hidden by hardware prefetching/OoO. If `tile16k` only saves `1–3` cycles per `D1mr` on Comet Lake, its real i9 gain shrinks to `-0.15 to -0.50 ms` (still non-negative, zero risk, 1 line). We will report both `[1, 4]` (prefetch-hidden) and `[4, 12]` (exposed) sensitivity columns in Wave 2.
5. **Exactness & malformed-input parity:**
   - Prediction: **0 / 500** malformed-input mismatches across `stock`, `A2`, `b2v9`, `H81`, `tile16k`, `A2+b2v9`, and `A2+b2v9+tile16k` (and `b2v9+LB64` / `A2+b2v9+tile16k+LB64`).
   - Prediction: Byte-exact output on **Wikidata train**, **held-out `wikidata-distinct` prefix**, **real ELF binary (`h06`-style)**, and **text**.
6. **Whole-call gap sanity bound:**
   - Neither `A2 + b2v9 + tile16k` (`~120.9–121.7 ms`, **5–12% of the 41.89 ms gap**) nor even `MAX non-held + A1 + B5` (`~113.1 ms`, **30% of the gap**) reaches `83.88 ms`. No Wave 2 measurement can change that structural conclusion without a new front-end/inverse-BWT representation or owner-held page-size/API change.
