---
kind: tool-unavailable
by: codex
operation: dense-anchor-crossover local setup
---
**Observed:** initial atomic claim refused because repository-local Git identity was not configured; no lease was written. Shell PATH lacked Rust; only Rust 1.90.0 exists in /workspace/.mibz2-tools/rustup/toolchains, while the repository pins 1.99.1. Default Python lacked pytest and the project venv had no ruff executable.
**Impact and recovery:** set the mandated local author/committer identity, then acquired the claim successfully. Used the existing project venv for nine passing pytest tests and explicitly selected installed Rust 1.90.0 for local build/clippy/smoke only. No pinned-toolchain or physical validation is claimed. No credentials, permissions, toolchain pins or experimental gates changed.
**Remaining:** exact Rust 1.99.1 CI and physical recipe review/run are still required; local smoke is not acceptance evidence.
