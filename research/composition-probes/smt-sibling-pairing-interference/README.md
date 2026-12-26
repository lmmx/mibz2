# SMT Sibling Pairing, Heterogeneous Contention & Minimal i9 Experiment (`smt-sibling-pairing-interference`)

Distinct **14–20 logical-thread** fresh `decode_parallel` frontier on `i9-10900K` (10C/20T, 256 KiB shared L1/L2 per core pair, 20 MiB shared L3). **Does not** conflate with the primary 10-worker `83.88 ms` objective, **does not** resurrect extra `OpenCells` (`#3296`), and is **non-overlapping** with `decoder-composition--idle-smt-finish` and `decoder-composition--smt-finish-backpressure`.

- **Base:** `bfa29cfd1ed54bc47b1376b6f72c2fbd9b8522b0` (post-0.5.38 `master`)
- **Prior seed:** `0d055ac5798d815749a3bc34a2e9dde37f2a84e8` (`research/direct-plan-finish-split`: `PLAN_I9.md`, `candidate_smt.rs`, `wd-x4-blocks.csv`)
- **Fresh i9-10900K anchor:** `origin/evidence 042915f95` (`ten-worker-memory-traffic/run-20261226T191212Z`, `v0.5.38`, `default x4 10T`, `n=96`): **`127.09 ms`** (`user=961.2`, `sys=255.6` = **`21.0%` kernel**), `busy=9.57`, clock **`4.899 GHz`**, **`IPC=1.69`**, `stall_mem=24.3%`, `stall_l1d=15.7%`, `rs_sb=9.6%`, `llc_miss=52.3M`, DRAM **`3.254 GB`**, `minor-faults=219,041`, `maxrss=902.4 MiB`. (`A2` / `#4109` separate page tape returned **STOP** at `1.0044×`, `+151.0 MB` DRAM.)
- **Status:** Research candidate + deconfounded simulation + minimal draft i9 qualification plan. **Not queued, not dispatched, no heavy CI, no PR/merge, no CPU-model-specific production dispatch.**

## Ranked Findings (Highest Impact First)

1. **Role pinning (`P` on physical cores `0..9`) dwarfs sibling pairing — unpinned CFS loses `~10–12 ms`:**
   In 20-seed Monte Carlo on `x4_B` (`740P/453F`, `alpha_pp=1.65`, `alpha_pf=beta_fp=1.25`), unpinned `T0` suffers `Plan+Plan` co-location on **`35–39%`** of `Plan` time (`F=4`: median `123.34 ms`, worst draw `133.28 ms` **slower than `base` `130.47 ms`**; `F=6`: `114.59 ms` vs `T1_role_pinned` `104.72 ms`, **`+9.87 ms`**; `F=10`: `111.79 ms` vs `99.44 ms`, **`+12.35 ms`**).
2. **Unbounded `assigned_q` (`next - front < W`) is a severe residency trap at `F=4` (fixed in `candidate_paired.rs`):**
   Bounding only unassigned blocks (`candidate_smt.rs` and shipped `contiguous.rs`) lets `assigned_q` pile up to **`559` blocks / `100.86 MiB` live / `475.1 MiB` `pre_cap`** at `F=4` (and `107` blocks / `17.45 MiB` / `91.8 MiB` at `F=6`). Switching to `bound_assigned = true` (`next - done_count < W`) hard-caps `F=4..6` at **`39` blocks / `8.96 MiB` live / `33.5 MiB` `pre_cap`**.
3. **Tiny non-program blocks waste ~46% of a block-count window (`W=40` leaves `~6.8 ms` on the table):**
   Clean min-of-4 telemetry (`wd-x4-blocks.csv`) shows **792 / 1,724 (`45.9%`)** blocks are tiny non-program (`max=1,183 B`, total `35.6 KiB = 0.004%` of bytes), yet each swaps a **`900 KiB` `pre_cap`** buffer and consumes a window slot.
   - **Deconfound:** `T3_sibling_inline_tiny` at `W=40` (`96.89 ms`, `live=12.90 MiB`) was almost **identical** to `T2_sibling_paired` at `W=74` (`96.50 ms`, `live=13.48 MiB`, diff `+0.39 ms`). Thus **90% of `T3@40`'s apparent `-6.4 ms` gain over `T2@40` (`103.32 ms`) was effectively widening the Open-block window from `~21` to `~40` Open blocks**, not avoiding tiny-block handoff (`~0.4–1.0 ms` true saving).
4. **Pure sibling L2 pairing (`Plan_k -> Finish_k`, `T2` vs `T1` at matched `F` and `W=40`) is real but modest (`0.3–3.4 ms`):**
   Cuts Open cross-core transfer from **`91.2% → 53.8%`** (`F=6`) and **`90.2% → 68.8%`** (`F=10`). At `F=6`, `T2 - T1` is **`+0.03 ms`** (`c_xfer=0 us`), **`-0.29 ms`** (`20 us`), **`-1.40 ms`** (`45 us`), **`-2.20 ms`** (`90 us`), **`-3.35 ms`** (`150 us`). Pairing helps **less** at `F=10` because ordered-front stealing kicks in whenever idle helpers wait on another core's block.
5. **Hypothetical extra compute vs actual wall speedup (and turbo droop risk):**
   At `F=6` (`alpha_pf=beta_fp=1.25`, `E_pair=1.600`), `T2` cuts wall **`-27.15 ms` (`130.47 → 103.32 ms`)** while **increasing total compute `+236.7 core-ms` (`+19.8%`)**. Even optimistically (`1.05, 1.10`), extra compute is **`+105.7 core-ms` (`+8.9%`)**; at (`1.65, 1.65`), it jumps to **`+495.4 core-ms` (`+41.5%`)**. Evaluating only core-ms wrongly rejects a wall win; evaluating only wall hides power/thermal/turbo-droop risk (a 5% clock droop from `4.90 GHz` erodes `E_pair` by 5%).
6. **Exact falsification frontier (clean `T2_sibling_paired`, `W=40`, `c_xfer=45 us`):**
   Define pair efficiency $E_{\text{pair}} = 1/\alpha_{pf} + 1/\beta_{fp}$ ($1.0$ = zero SMT gain).
   - **Break-even vs `base_10_homo`:** `E_pair >= 1.01–1.07` (symmetric `alpha* <= 1.88–1.98`).
   - **`-5%` PROMOTE bar (`<= 120.7 ms` vs `127.09 ms`):** `wikidata-x4` needs **`E_pair >= 1.12–1.16`** (`alpha* <= 1.71–1.79`); **`distinct` (`80:20` Plan:Finish) is the strictest guard requiring `E_pair >= 1.21–1.22`** (`alpha* <= 1.64–1.66`).
   - **Falsifier:** if measured bare-metal `E_pair <= 1.05` (or lower 95% CI `> 0.99` vs `A0`), zero-`Decoder` SMT Finish offloading is falsified on Comet Lake with shipped `OpenCells`.
7. **Kernel page-fault contention (`sys=255.6 ms` = `~56%` of `Finish`):**
   Sweeping global fault contention `fault_k = 0.00..0.12` leaves `T2/base` nearly flat (`0.792..0.828×` at `F=6`), because `base` already runs 10 concurrent faulting workers. Sibling-specific `mmap_lock` / TLB interference shows up directly inside measured `beta_fp`.

## Bugs Caught & Fixed (Audit + Verification)

- In `0d055ac5:candidate_smt.rs` (prior prototype):
  1. Missing `finish_cv.notify_all()` when `st.front == st.pending.len()` (idle `Finish` threads hang forever).
  2. Missing `plan_cv.notify_all()` when `st.next == st.pending.len()` (parked `Plan` threads hang forever).
  3. Ignored `spawn_scoped` failure (hangs caller if `Plan` threads fail to spawn).
  4. `need != 0` discards all completed work via `attempt_budget` instead of carrying state across epochs.
- In our own `candidate_paired.rs` during `paired_driver` verification:
  1. Added missing `assign_front()` at epoch startup (caught immediately by `paired_driver`: when epoch 1 hit `need != 0` with `next == total` and carried pending blocks, epoch 2 previously waited forever because no `Plan` thread called `finish_plan_block`).
  2. Added terminal `notify_all()` in `take_plan`'s `elastic` branch when stealing drops `assigned_count` to `0`.
  3. Added `bound_assigned = true` (`next - done_count < window`) after simulation exposed the `559`-block / `100.86 MiB` `assigned_q` runaway at `F=4`.
- In our own simulator (`sim_smt_pairing.py`):
  1. Fixed `inline_tiny` double-counting (`done_mask` + `inline_completed` + strict conservation assertions `eff >= base`, `same + cross == n`).
  2. Verified zero-overhead conservation at `alpha=beta=2.0` (`E_pair=1.000`): all 5 topologies converge within `0.06%–0.8%` of `119.30 ms` 10-core floor (except `T2` stealing overhead `125.04 ms`).

## Safe Exact Prototype Verification (`candidate_paired.rs`, `#![forbid(unsafe_code)]`)

`paired_driver` (staged on clean `git archive` of `bfa29cfd` via `stage.py`; zero `unsafe` in `candidate_paired.rs`; zero early-length CRC bypass; zero CPU-model-specific dispatch):
- **9/9** config matrix exact (`interleaved` `8,468,977 B` with concatenated `-9/-3/-5/-1`, empty stream, tiny blocks, Open XML, text, random, runs, pattern; `xml_big` `7,200,099 B`) across `SiblingPaired` / `GlobalFifo`, `elastic` / `strict`, `inline_tiny` on/off, `SharedLifo` / `OwnerLifo`, `P=1..10`, `F=1..6`, `W=2..40`.
- **12/12** forced multi-epoch growth tests exact (`first_reserve = 64 KiB, 512 KiB, 1.5 MiB, 3 MiB` -> `epochs = 3`, zero discarded work).
- **14/14** malformed / cancellation / CRC / limit parity checks refused cleanly (`empty`, `header_only`, `trunc_1`, `trunc_half`, `dense_false_magic`, `trailing_garbage`, 5 bit-flips, `flip_combined_crc`, `hard_limit_100KB`, `multi_epoch_late_corrupt`).
- **64/64** randomized `(P, F, W, mode, elastic, inline_tiny, recycle, bound_assigned, first_reserve)` stress iterations exact and deadlock-free.
- Real `open_same / open_stolen` on `interleaved`: `GlobalFifo` `0/36` vs `SiblingPaired` `20–23/36` (`56–64%`).

Raw output: [`results/paired-driver-verify.txt`](results/paired-driver-verify.txt).

## Artifacts & Reproduction

- [`sim_smt_pairing.py`](sim_smt_pairing.py) -> [`results/sim-smt-pairing.json`](results/sim-smt-pairing.json)
- [`run_followup.py`](run_followup.py) -> [`results/followup-ablations.json`](results/followup-ablations.json)
- [`candidate_paired.rs`](candidate_paired.rs), [`stage.py`](stage.py), [`paired_driver.rs`](paired_driver.rs) -> [`results/paired-driver-verify.txt`](results/paired-driver-verify.txt)
- [`PLAN_I9_MINIMAL.md`](PLAN_I9_MINIMAL.md) — minimal 6-arm admissible i9-10900K falsification experiment (draft, not queued)
- [`findings.tsv`](findings.tsv)

```sh
python3 research/composition-probes/smt-sibling-pairing-interference/sim_smt_pairing.py \
  --out research/composition-probes/smt-sibling-pairing-interference/results/sim-smt-pairing.json
python3 research/composition-probes/smt-sibling-pairing-interference/run_followup.py
python3 research/composition-probes/smt-sibling-pairing-interference/stage.py /tmp/staged-paired
RUSTUP_AUTO_INSTALL=0 cargo run --manifest-path /tmp/staged-paired/Cargo.toml --locked --release --example paired_driver
```

Note: this 4-vCPU VM has no SMT (`Thread(s) per core: 1`), so no bare-metal i9 wall timing is claimed here.
