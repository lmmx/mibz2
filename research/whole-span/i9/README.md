# `bench-split-flatq-i9`: Physical i9-10900K A/B for Co-Designed `SplitMtf + BranchlessFlatQ-u16`

*Part of `docs/journal/2026-12-19-whole-span-representation.md`. Research feature `split-flatq` (off by default); zero change to the default build.*

## 1. Mechanism & Frozen Pre-Measurement Prediction (`prediction.json`)

Co-designs the MTF → Pass 1 → Wiring producer boundary (`src/runs/split16.rs`, `src/open/flatq.rs`) so Open-eligible blocks split maximal runs at `LIMIT = 16` directly during MTF, emitting `thin_runs`, exact `WordIET` thick `strips`, exact per-byte `thin_cnt[256]`, and exact `O(strips)` `mark`. Pass 1 becomes zero-branch AVX2 over `thin_runs` into a contiguous `FlatQ-u16` buffer inside `out` (`230.7 KiB` mean, fitting in the i9's `256 KiB` L2 on **`185/233` blocks** vs **`1/233`** for shipped `OutQ16`'s `346.0 KiB`), and Wiring drains contiguous slices with zero chunk stepping.

- **Measured baseline (`10t_par_fused`, PR `#3762`, Wikidata ×4 = `838.80 MB`):** `109.08 ms` (`7.69 GB/s`).
- **Frozen conservative prediction (VM 233/233 JCC-32B kernel ratio scaled to `10t_par_fused`, before i9 L2 residency bonus):**
  - `MTF`: `+18.88 ms` ×4 CPU (`1.146×`), `Pass 1`: `-72.28 ms` ×4 CPU (`0.459×`), `Wire`: `-6.99 ms` ×4 CPU (`0.874×`) → **`-60.38 ms` ×4 CPU (`-6.09 ms` wall)**.
  - Predicted wall: **`102.99 ms`** (`8.14 GB/s`, **`0.944×`**); with i9's `1/233 → 185/233` 256 KiB L2 residency gain, **`100.5–102.5 ms`** (`8.18–8.35 GB/s`, **`0.921–0.940×`**).

## 2. Protocol (`run.sh`, `expect=20m`)

- **Arms (same commit, feature flag only):**
  - `base`: `--features par-fused` (`10t_par_fused` unchanged)
  - `cand`: `--features par-fused,split-flatq` (`SplitMtf + BranchlessFlatQ-u16`)
- **Builds:** `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`).
- **Verification before timing:** Exact output byte count & SHA-256 on Wikidata ×4 (`02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`), `text`, `runs`, `pattern`, and 6 malformed fixtures.
- **Timing:** `12` interleaved alternating rounds (`base`/`cand` order flipped each round) on Wikidata ×4 at `10T` unpinned and `1T`, plus `text` / `runs` / `pattern` at `10T`, recording wall time, user+sys CPU, and peak RSS (`/usr/bin/time -v`).

## 3. Frozen Decision Rule (`score.py`)

- **`CONFIRM`:** Exactness + malformed parity 100% pass; on Wikidata ×4 `10T`, geometric-mean `cand/base <= 0.965` with 95% t-CI upper bound `<= 0.985` in **both** `default` and `jcc32` builds; every guard corpus (`text`, `runs`, `pattern`) `<= 1.03×`; peak RSS `<= 1.05×`.
- **`STOP`:** Either `default` or `jcc32` Wikidata ×4 `10T` geometric mean `>= 0.985`, or any guard `> 1.05×`, or any exactness/malformed mismatch.
- **`MARGINAL`:** Otherwise (report exact residuals and inspect JCC-32B / stage counters).
