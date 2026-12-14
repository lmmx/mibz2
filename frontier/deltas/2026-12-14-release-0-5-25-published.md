claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: Deploy Release 49243575354 (verify PASS at f2a570b2; bump commit f09176f1; tag py-0.5.25); CI 49246553503 on py-0.5.25; crates.io mibz2 0.5.25 (2026-12-14T08:43:12Z, 1,967,930 B); PyPI mibz2 0.5.25 (5 wheels + sdist); docs.rs 0.5.25 doc_status true

**0.5.25 is published, and with it the 0.5.24 crate correction.** On the owner's instruction (14 December: "Ship 0.5.25 at a69b94ad now"), I dispatched Deploy Release from master `f2a570b2`. Its decoder inputs are `a69b94ad`'s, and `release_preflight.py verify` accepted the a69b94ad receipt both locally and inside the workflow, before any bump.

Release contents:
- the packaging exclude (#3252);
- OSF in the default decoder (#3253, ADOPT #3269);
- the shipped trims. The pinned-4 lazy retune is deferred to 0.5.26: `pinned4-lazy-retune-0526`, #3308.

**Verified:**
- **crates.io:** `mibz2` max version 0.5.25, crate 1,967,930 B (0.5.23's was 3,544,321 B; 0.5.24 was refused at 14.2 MB). The packaged list at master was 197 files, nothing from `frontier/`, and from `research/` only the four `cycle-tape-emitter-i9` sources that `examples/ab.rs` needs.
- **PyPI:** 0.5.25, with the five abi3 wheels (macOS x86_64 and arm64, manylinux x86_64 and aarch64, Windows x64) and the sdist.
- **docs.rs:** 0.5.25 built (`doc_status: true`; the docs page returns 200).
- **Tags:** `py-0.5.25` and `v0.5.25` both name `f09176f1`.

**One publication defect, not in the packages:** CI's `Publish crate` job published the crate and pushed `v0.5.25`, then failed creating the GitHub Release with HTTP 422. The 0.5.25 changelog section is 147,729 characters, over GitHub's 125,000-character limit, because it spans v0.5.23..v0.5.25. This session cannot create releases. #3309 caps `release-notes.yml`'s notes under the limit with a link to the full section. Dispatching it for 0.5.25 at `f09176f1` makes the release.

**Post-tag runs (RELEASING §5, §5a) queued here:**
- `bench-release-scaling` (args `v0.5.25,py-0.5.24`);
- `bench-crossover`, replacing the read 0.5.24 row.

Their ready tags are set at `f09176f1` after merge, and CHANGELOG records them when they return (stop_test 7).
