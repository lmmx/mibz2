claim: u10-one-thread-port-production
by: claude-code
outcome: done
evidence: [i9 readback](2026-12-12-u10-routed-readback.md) (frozen C6 PASS at `2d5a3fce`); [independent review](https://github.com/lmmx/mibz2/pull/3047#pullrequestreview-6314609078); [owner direction](2026-12-15-u10-owner-direction.md) (#3389, #3392); refreshed-head CI on #3047

**What ships.** `BzReader::new`, `decode` and `decode_blocks` now route each one-thread block per `R_rec_sym` (`SeqRouted`, `src/open.rs`): a run-route block goes to `OpenCells` iff `0 < n <= 900_000`, `1/64 <= r/n < 0.21` and its symbols are under 32% of the bound; every other block goes to `Cells` as before. Zero new `unsafe`; no thread-local. `BzReader::parallel`, `StreamDecoder` and `decode_parallel` are unchanged.

**Measured (i9-10900K, frozen C6, one reader, n = 24 paired rounds, candidate/base):** Wikidata wall 0.8825 [0.8732, 0.8919], CPU 0.8837, peak RSS 0.5916 (medians 340.4 → 296.3 ms, 27,440 → 16,320 KiB); text, runs, records and random within the registered guards. Twin intervals all cover one.

**Integration.** The producer's branch was brought to current master by merge (no history rewrite; the tree equals a clean rebase). Its `src/`, `Cargo.toml` and `Cargo.lock` diff against the merge base is unchanged from the reviewed candidate `d1c9d4d8`. The frozen bundle's pin no longer matches the composed head, so the physical verdict is reused as evidence for the mechanism. Composed execution is checked by the refreshed head's paired CI bench under §2 here and by the next release's preflight. `cargo test --release --lib` on the refreshed tree: 239 passed, 0 failed.

**§2 on the refreshed head.** The owner's direction grants no exception. The records/2 point that deferred adoption on 12 December is re-read from the refreshed head's paired CI bench before merge; the result and decision are in the merge's squash message.

Utility: 3 | The owner's first-priority candidate delivered: a one-thread kernel gain with a 40% peak-RSS cut.
