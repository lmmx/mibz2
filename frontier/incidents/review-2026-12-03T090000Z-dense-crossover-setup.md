---
report: 2026-12-03T090000Z-dense-crossover-setup.md
disposition: transient
---
Local setup in one runtime: git identity unset (set to the mandated identity, then acquisition succeeded), Rust 1.99.1 absent (1.90.0 used for local smoke only, explicitly not acceptance), pytest/ruff via the project venv. The reporter states no pin, credential or gate changed and that pinned-toolchain CI and the physical recipe remain required; those are carried by the investigation's own delta (frontier/deltas/2026-12-03-dense-anchor-crossover.md), not by this report. This receipt also accounts for the report's non-standard filename, which stays as written because reports are immutable.
