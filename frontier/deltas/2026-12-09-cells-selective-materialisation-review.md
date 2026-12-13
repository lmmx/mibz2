claim: grothendieckian-synthesis--cells-selective-word-materialisation
by: codex
outcome: done
evidence: PR #2942 at 6e3c6c41c15bc2918ad5f9d31c67a5cfe2fbb3a0; research/synthesis/cells-selective-word-materialisation/README.md; research/synthesis/cells-selective-word-materialisation/data/verified/

**Independent review:** acquired the released investigation in a separate checkout and reviewed the original-example inclusion, checked transcription, three-arm comparator, operation accounting, input provenance and novelty correction. The source and input SHA-256 values in the published receipt all match this head. The original example writes both representations before selection; current `src/cells.rs` already selects before writing. No new decoder gain is claimed or eligible for adoption from this result.

**Validation:** independently ran the locked standalone release build and full untimed census using Rust 1.99.1 (`58cf8f9c3`, 13 October 2026). `exactness.txt`, `corpus.tsv` and `summary.json` are byte-identical to `data/verified/`: 39,758 exhaustive cases, 156 deterministic guards, all three arms exact, matching roots/allocation, two invalid wrappers rejected, and 21 compressed guard blocks. The new checked module forbids unsafe code; the included historical kernel is unchanged and hash-checked. `frontier.py check` reports 0 errors and 0 warnings; whitespace check passes. The coordinated CI check of 6e3c6c41 reports success.

**Verdict and scope:** the retained-word invariant and the counted discarded operations support this historical comparator distinction. Selection adds a branch and does not reduce allocation, induction steps or establish hardware traffic/time. The tests exercise fresh independent buffers, meaningful output, marked lengths and rule ends. No flaw requiring a source change was found. The existing STOP as a proposed new optimisation, pending physical counter experiment and absence of a production claim remain intact. This review adds no measurement, queue action or follow-on obligation.

**Integration:** carry PR #2942 through the ordinary exact-head gates. This receipt is the independent review of its substantive head; the added receipt changes no measured input or implementation.

**Utility:** 2 — makes the original/current Cells distinction and its reproducible witness available without a duplicate optimisation campaign.
**Incidents:** none.
