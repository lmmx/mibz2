# Paired ideal-parts screen on the shipped decoder plan

This directory holds the standalone five-factor (`S/C/M/R/D`) diagnostic harness for the
[model renewal](../../frontier/claims/ideal-parts-model-renewal.toml) under the pre-data
[five-factor C1a registration](../../docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s5-registration.md)
(superseding the earlier four-factor `renewal-s4-registration.md` now that `#1943`
`construction-oracle-lanes-replay` landed consumer-faithful four-lane replay for `C`).

## Components

- **`src/main.rs` (`ideal-screen`)**: single-arm `#![forbid(unsafe_code)]` child compiled with
  `scan-oracle`, `ideal-construction`, `ideal-mtf`, `ideal-rle1`, and `ideal-delivery`. Runs one
  of 16 arms (`none`, `S`, `C`, `M`, `R`, `D`, `SC`, `SM`, `SR`, `SD`, `CM`, `CR`, `CD`, `MR`,
  `MD`, `RD`) through `BzReader::parallel`, records all four stores (`S`, `C`, `M`, `R`)
  identically before the timed pass, verifies plan invariance, removed-work counters, non-zero
  `OpenCells` admission, exact four-lane/fallback walk parity between Record and `C` Replay,
  lock-free `OnceLock` replay (`S/C/M`), store bytes, per-phase `C` construction/walk/edge-copy
  nanoseconds, optional `--scanner-cpu` pinning, and output SHA-256.
- **`real-control/` (`ideal-screen-real-control`)**: independent default-feature child compiled
  with zero oracle features and zero oracle stores. Interleaved in every paired round to bound
  oracle-store and feature-flag perturbation (`none / real-default`).
- **`runner.py`**: builds a frozen `plan.json` (default `--factors SCMRD`, optional legacy
  `--factors SMRD`; enforcing `rounds >= 8`, placement masks, and refusing `0 < settle < 1.0` to
  prevent i9 HWP clock hysteresis), executes complete randomized paired rounds with per-child
  `os.wait4` CPU/RSS accounting and optional timed-pass `perf stat` clock/cache counters
  (`--perf --perf-scope timed`, using `--control=fifo:` so Record/Check and `sha256sum` are
  excluded), and emits `raw_runs.jsonl` plus `normalized_rows.jsonl` in
  `frontier/tools/model_pressure.contrasts` format.
- **`score.py`**: enforces all frozen VOID and control checks for both five-factor (`S/C/M/R/D`)
  and legacy four-factor (`S/M/R/D`) bundles (fail-closed on dirty/unverified trees, missing
  `real-default`, `< 12` i9 rounds, vacuous `C` admission, `C` lanes/fallback replay mismatch,
  missing/malformed lock-free fields, and perf multiplexing/whole-process dilution), computes
  paired contrasts via `frontier/tools/model_pressure.contrasts`, reports `C` edge-copy handover
  and cold-store `Δwalk/k` diagnostics alongside `oracle_checks`, `paired_controls`, and
  `cache_controls`, and optionally emits a `model_pressure.snapshot`-verified receipt candidate
  (`--emit-receipt`) when `receipt_eligible` is true.
- **`smoke.py` & `test_screen.py`**: 16-arm single-process smoke test covering `OpenCells`
  four-lane and non-Open routes, hermetic VOID/control unit tests (5-factor and legacy 4-factor),
  live FIFO `perf` control handshake verification on both binaries, and an 8-round 17-arm live
  end-to-end paired integration test.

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
    --out target/ideal-screen/run --perf --perf-scope timed --timeout 180

python3 research/ideal-screen/score.py --dir target/ideal-screen/run --require-i9
```

Emission (`E`) remains outside this screen until a `lanes::walk` supplied-codes oracle exists.
Wall times on a VM or synthetic fixture verify harness correctness only and are never a renewed
performance map.
