# Paired ideal-parts screen on the shipped decoder plan

This directory holds the standalone four-factor (`S/M/R/D`) diagnostic harness for the
[model renewal](../../frontier/claims/ideal-parts-model-renewal.toml) under the pre-data
[C1a registration](../../docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s4-registration.md).

## Components

- **`src/main.rs` (`ideal-screen`)**: single-arm child compiled with `scan-oracle`, `ideal-mtf`,
  `ideal-rle1`, and `ideal-delivery`. Runs one arm (`none`, `S`, `M`, `R`, `D`, `SM`, `SR`, `SD`,
  `MR`, `MD`, `RD`) through `BzReader::parallel`, records all three stores identically before the
  timed pass, verifies plan invariance, removed-work counters, lock-free `OnceLock` replay, store
  bytes, optional `--scanner-cpu` pinning, and output SHA-256.
- **`real-control/` (`ideal-screen-real-control`)**: independent default-feature child compiled
  with zero oracle features and zero oracle stores. Interleaved in every paired round to bound
  oracle-store and feature-flag perturbation (`none / real-default`).
- **`runner.py`**: builds a frozen `plan.json` (enforcing `rounds >= 8`, placement masks, and
  refusing `0 < settle < 1.0` to prevent i9 HWP clock hysteresis), executes complete randomized
  paired rounds with per-child `os.wait4` CPU/RSS accounting and optional whole-process `perf stat`
  clock/cache counters, and emits `raw_runs.jsonl` plus `normalized_rows.jsonl` in
  `frontier/tools/model_pressure.contrasts` format.
- **`score.py`**: enforces all frozen VOID and control checks, computes paired contrasts via
  `frontier/tools/model_pressure.contrasts`, and checks `receipt_eligible` (`--require-i9`).
- **`smoke.py` & `test_screen.py`**: 11-arm single-process smoke test, hermetic VOID/control unit
  tests, and an 8-round live end-to-end paired integration test.

## Build and test

```sh
cargo build --manifest-path research/ideal-screen/Cargo.toml --locked --release
cargo build --manifest-path research/ideal-screen/real-control/Cargo.toml --locked --release
bin=research/ideal-screen/target/release/ideal-screen
real_bin=research/ideal-screen/real-control/target/release/ideal-screen-real-control

python3 research/ideal-screen/smoke.py "$bin"
python3 -m unittest research/ideal-screen/test_screen.py
python3 research/ideal-screen/test_screen.py --live "$bin" "$real_bin"
```

## Paired screen usage

```sh
python3 research/ideal-screen/runner.py plan \
    --corpus corpus.bz2 --expected-sha256 EXPECTED_OUTPUT_SHA256 \
    --threads 10 --rounds 12 --placement unpinned --settle 0.0 \
    --out target/ideal-screen/plan.json

python3 research/ideal-screen/runner.py run \
    --plan target/ideal-screen/plan.json \
    --bin "$bin" --real-bin "$real_bin" \
    --out target/ideal-screen/run --perf --timeout 180

python3 research/ideal-screen/score.py --dir target/ideal-screen/run --require-i9
```

Construction (`C`) awaits consumer-faithful replay (`construction-oracle-lanes-replay`), and
emission (`E`) is outside this screen. Wall times on a VM or synthetic fixture verify harness
correctness only and are never a renewed performance map.
