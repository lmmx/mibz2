# Independent archived-data audit

From the repository root:

```sh
git fetch origin research/constructor-coarse-directory
python3 research/permutation-valuation-probes/2026-12-01-v7-directory/audit.py
```

The script reads immutable Git blobs, never local changed logs, and does not run timings. `audit.txt` retains its output. The source is the v7 receipt at `10a0022c9179be1fb8b0400874b05d2e4ce780ea`; its preregistration and implementation commits are on the fetched preservation branch. The independent correctness check was `cargo test --manifest-path research/permutation-constructor-probes/band-bipartite-f1a/Cargo.toml directory_tests -- --nocapture` on Rust 1.99.1: one exhaustive partition/bucket test passed, three unrelated tests filtered out.

The valuation receipt explains the scope, controls and missing current price. This audit verifies archived arithmetic and source identity; it does not independently reproduce real-corpus parity, raw measurement conditions or historical timings.
