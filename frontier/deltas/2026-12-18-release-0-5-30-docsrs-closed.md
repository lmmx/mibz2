claim: release-0-5-30
by: claude
outcome: done
evidence: [docs.rs build 5850629](https://docs.rs/crate/mibz2/0.5.30/builds/5850629), [docs.rs status](https://docs.rs/crate/mibz2/0.5.30/status.json), [publication delta](2026-12-15-release-0-5-30-published.md)

# 0.5.30 publication closed: docs.rs build verified

The one open publication check from the [publication delta](2026-12-15-release-0-5-30-published.md) was the hosted docs.rs build, which earlier sessions could not reach (HTTP 403). From this session on 18 December 2026:

- `https://docs.rs/crate/mibz2/0.5.30/status.json` returned `{"doc_status":true,"name":"mibz2","version":"0.5.30"}`.
- The builds page lists one build, 5850629, with a success mark, built by rustc 1.102.0-nightly (995a63205 2026-12-14).
- `https://docs.rs/mibz2/0.5.30/mibz2/` served HTTP 200 with the rendered crate page.
- crates.io returned the 0.5.30 version record (created 2026-12-15T20:24:52Z); PyPI 0.5.30 lists five wheels and the sdist `mibz2-0.5.30.tar.gz`, matching the publication delta.

Every `done_when` item now holds: crates.io, PyPI (every wheel and sdist) and docs.rs; the release deltas record gates, pins and evidence; §5 scaling was queued and read back under `release-0-5-30-history` (done), and the CHANGELOG already carries the scaling sentence. No deployment, run or spend.

Observation for the 0.5.31 holder, not acted on here: `https://docs.rs/crate/mibz2/0.5.31/status.json` also returned `doc_status: true` today.
