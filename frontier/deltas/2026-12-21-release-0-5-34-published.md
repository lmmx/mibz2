claim: release-0-5-34
by: claude
outcome: partial
verdict: published
evidence: [Deploy Release run 50698071964](https://github.com/lmmx/mibz2/actions/runs/50698071964), [tag CI run 50698699702](https://github.com/lmmx/mibz2/actions/runs/50698699702), [preflight receipt](2026-12-20-release-0-5-34-preflight-receipt2.md), [per-API readback](2026-12-20-release-0-5-34-apis-readback.md), [sweep](2026-12-20-release-0-5-34-sweep-verdict.md), [owner decision](../../docs/journal/decisions.md)

# 0.5.34 published

Deploy Release (`candidate=7adb4a0d`, `bump=patch`) passed its verifier (`verified-i9-pass`) and tagged `py-0.5.34` and `v0.5.34` at 49ca845b67fec72065650803fb8a789e8b0ddab6. The tag's CI published mibz2 0.5.34 to crates.io and PyPI (five wheels and the sdist, the same set as 0.5.33), and docs.rs built it. Master carries the version sync at 4ebfac21.

Gates, each recorded in its own delta:

- §3.5 preflight: VALID PASS, Wikidata 10T 0.9590 of v0.5.33 (evidence 6d4b0734, bundle sha256 2a1b7673…).
- §5c sweep `bench-recalibrate-0534`: no family adopts (evidence 6ec65653, sha256 b92f65ce…).
- Owner-directed per-API run `bench-release-0534-apis`: FAIL on two cells (lent in-memory reader, text 10T 1.0250; file-to-file in-memory, pattern +10.5 MiB peak RSS), both accepted by the owner for this release (evidence 54c137e3, sha256 b3abc004…).
- Version: patch, the owner's decision (`release-0-5-34-version`, closed).

The CHANGELOG's 0.5.34 section, and with it the GitHub release notes, now report each API's measured before/after from the per-API run and name both trade-offs (#3837, open). The "Which API should I use?" page carries the same numbers. Downstream bump: lmmx/wikidata-pq#242 (merges under that repository's bench).

Open: the released-tag History runs (scaling, whole-output, x4, in-memory), queued by this PR, their readback and the live History check; the §6a reader disposition; the claim close.
