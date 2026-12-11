# Release status

This is the publication record, not a second changelog. See [CHANGELOG.md](../CHANGELOG.md)
for what changed and the [release runbook](RELEASING.md#4-the-release) for publication gates.

## Current state · 11 December 2026

| Registry | Latest published | Next action |
| --- | --- | --- |
| PyPI | [0.5.24](https://pypi.org/project/mibz2/0.5.24/), tag [`py-0.5.24`](https://github.com/lmmx/mibz2/tree/py-0.5.24) | No repair to the existing 0.5.24 Python release. |
| crates.io | [0.5.23](https://crates.io/crates/mibz2/0.5.23) | Skip 0.5.24 and prepare 0.5.25; not published. |

## Publication history

- **7 December 2026 · 0.5.24:** PyPI published. The crates.io upload failed with HTTP 413
  (approximately 14.2 MB packaged). [Packaging fix #2713](https://github.com/lmmx/mibz2/pull/2713)
  was closed unmerged; it is evidence for the fix, not a published remedy.
- **11 December 2026 · Rust follow-up:** Maintainer chose to skip 0.5.24 on crates.io and target
  0.5.25. Prepare the packaging fix at the exact 0.5.25 candidate, verify the archive, and pass
  the applicable release gates before publishing. The version decision does not waive a gate.
