# `bench-worker-stack-split-flatq-i9`: Composing `split-flatq` onto `par_fused` + Worker-Kernel Stack

*Frozen pre-measurement protocol, predictions, L2 residency plan, and decision rule for comparing `par-fused,worker-kernel-stack` (`stack`, PR `#3772` verified `KEEP` on i9) against `par-fused,worker-kernel-stack,split-flatq` (`stack_sf`, adding PR `#3778`'s B5-accepted `SplitMtf + BranchlessFlatQ-u16 + FlatWire`). Default build is unchanged.*

## 1. Frozen Question

On physical Intel Core i9-10900K, does composing `split-flatq` (`src/runs/split16.rs`, `src/open/flatq.rs`, B5 ACCEPTED at `6f4401ef8`) onto `par_fused` + the `#3772` worker-kernel stack (`elim-v6b` + `spell-inline-long` + `wire-branchless` + `chase-wide-const-bits`, confirmed `KEEP` in `bench-worker-kernel-stack-i9` at `origin/evidence 05a14bed0`) deliver a genuine, branch-alignment-robust speedup on Wikidata ×4 (`10t_par_fused` and `10t_par_fused_inmem`) and Wikidata ×1 (`1t_par_fused`) without regressing the `PERFORMANCE-POLICY.md` breadth corpora (`text`, `runs`, `pattern`, `records`, `random`) or peak RSS, and does `FlatQ16` realize the predicted 256 KiB L2 queue residency shift (`1/233 -> 185/233` Open Wikidata blocks, reducing hardware `l2_rqsts.miss`)?

## 2. Anchored Pre-Measurement Predictions (`prediction.json`)

- **Measured i9 baseline (`pf_stack` in `bench-worker-kernel-stack-i9`, `origin/evidence 05a14bed0`, bundle SHA-256 `ad3175ca...bc4df09`):**
  - `10t_par_fused` (Wikidata ×4, `838,800,784 B`): **`101.13 ms`** (`8.29 GB/s`, `4,890.1M` cycles) in `default`, **`102.13 ms`** (`8.21 GB/s`, `4,948.5M` cycles) in `jcc32`.
  - `10t_par_fused_inmem`: **`105.66 ms`** (`7.94 GB/s`) in `default`, **`106.71 ms`** (`7.86 GB/s`) in `jcc32`.
- **Expected composition delta (`stack_sf` vs `stack`):**
  - `split-flatq` replaces `MTF + Pass 1 + OutQ16 + wire-branchless` with `SplitMtf + BranchlessFlatQ-u16 + FlatWire`, while leaving `elim-v6b`, `spell-inline-long`, and `chase-wide-const-bits` active downstream on every Open block.
  - Because `stack` already includes `wire-branchless` (`pf_r7a`), we conservatively set the net wiring delta against `stack` to `0 ms` ×4 CPU (avoiding double-counting PR `#3778`'s `-6.99 ms` wiring gain against unstacked `OutQ16`).
  - The MTF (`+18.88 ms` ×4 CPU) + Pass 1 (`-72.28 ms` ×4 CPU) net delta of **`-53.40 ms` ×4 CPU (`-5.34 ms` 10T wall)** transfers intact:
    - **Conservative (zero L2 bonus):** `default` **`95.79 ms`** (`8.76 GB/s`, `0.947×`), `jcc32` **`96.79 ms`** (`8.67 GB/s`, `0.948×`).
    - **With i9 256 KiB L2 residency bonus (`1/233 -> 185/233` blocks fitting L2):** `default` **`93.5–95.5 ms`** (`8.78–8.97 GB/s`, `0.925–0.944×`), `jcc32` **`94.5–96.5 ms`** (`8.69–8.88 GB/s`, `0.925–0.945×`).
  - **`10t_par_fused_inmem`:** **`~0.946×`** in both builds (`~100.0 ms` default / `~101.0 ms` jcc32).
  - **Breadth corpora:** `text` and `random` neutral (`~1.00×`, non-Open blocks); `runs`, `pattern`, `records` neutral to faster (`<= 1.02×`).
  - **L2 queue residency:** `FlatQ16` fits `<= 256 KiB` L2 on **`185/233`** Open Wikidata blocks under the `(m + 256*16)*2` upper bound (`230.7 KiB` mean); live active-byte census (`results/l2-residency-wikidata.tsv`, skipping guard pads for bytes with `thin_cnt[a] == 0`) measures **`186/233` (`79.8%`, `225.42 KiB` mean, `201.75 KiB` median)** vs **`1/233` (`0.4%`, `346.01 KiB` mean)** for `OutQ16`. Hardware `perf stat` `l2_rqsts.miss` on the i9 is predicted `< 0.98×` on both `10t_par_fused` and `1t_par_fused`.

## 3. Corpora, Arms, Timing & L2 Residency Protocol (`run.sh`, `expect=25m`)

- **Arms (same pinned commit, feature flag only):**
  - `stack`: `--features par-fused,worker-kernel-stack`
  - `stack_sf`: `--features par-fused,worker-kernel-stack,split-flatq`
- **Builds:** `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`).
- **Corpora (SHA-256 verified before timing):**
  - Primary: `wikidata_x4` (4× concat of `corpora/wikidata.bz2`, `838,800,784 B`), `wikidata` (`209,700,196 B`), `text` (`7,937,675 B`).
  - Secondary: `runs` (`2,500,444 B`), `pattern` (`4,900,000 B`), `records` (`research/pooled-division/corpora/records.bz2`), `random` (`research/pooled-division/corpora/random.bz2`), plus `onebyte` in exactness verification.
- **Pre-timing verification:** Full SHA-256 + exact byte count parity across every corpus (`par_fused` 10T, `par_fused` 1T, `par_fused_inmem` 10T vs `mibz2::decode`), plus exact `Error { kind, block, bit }` parity on all 6 malformed fixtures in both builds.
- **Queue L2 residency measurement:**
  1. Per-block exact footprint census (`l2-residency` subcommand via `mibz2::split_flatq_queue_census`) across all blocks of `wikidata.bz2` and the breadth corpora -> `l2_residency_wikidata.tsv` + `l2_residency_summary.json`.
  2. Physical i9 non-multiplexed 4-event `perf stat` passes on `wikidata_x4` (`10t_par_fused`) and `wikidata` (`1t_par_fused` pinned core 0) in both `default` and `jcc32`:
     - Group A: `cycles,instructions,branches,branch-misses`
     - Group B (L2 residency): `l2_rqsts.references,l2_rqsts.miss,L1-dcache-load-misses,LLC-load-misses`
- **Paired A/B timing:** Interleaved alternating rounds (`stack`/`stack_sf` flipped each round), fresh process per sample with `/usr/bin/time -v` (`VmHWM` peak RSS + user/sys CPU):
  - `wikidata_x4_10t_par_fused` (12 rounds, 10T unpinned)
  - `wikidata_x4_10t_inmem` (12 rounds, 10T unpinned)
  - `wikidata_x1_1t_par_fused` (8 rounds, 1T pinned core 0)
  - Breadth 10T (`text_10t`, `runs_10t`, `pattern_10t`, `records_10t`, `random_10t`, 8 rounds × 3 reps)
  - Breadth 1T pinned (`text_1t`, `runs_1t`, `pattern_1t`, `records_1t`, `random_1t`, 6 rounds × 3 reps)

## 4. Frozen Decision Rule (`score.py`)

- **`KEEP`:** 100% SHA-256 exactness + malformed parity; on `wikidata_x4_10t_par_fused`, paired geometric-mean `stack_sf / stack <= 0.970` with 95% Student-t CI upper bound `<= 0.985` in **both** `default` and `jcc32` builds; `text` (`text_10t`, `text_1t`) geometric mean `<= 1.020`; every secondary breadth cell (`runs`, `pattern`, `records`, `random` at 10T and 1T) `<= 1.050`; peak RSS `<= 1.050×` everywhere.
- **`STOP`:** Either `default` or `jcc32` `wikidata_x4_10t_par_fused` geometric mean `>= 0.990`, or any `text` cell `> 1.050`, or any secondary cell `> 1.100`, or any exactness/malformed failure.
- **`HOLD`:** Otherwise (report exact residuals, L2 residency counters, and JCC-32B delta).
