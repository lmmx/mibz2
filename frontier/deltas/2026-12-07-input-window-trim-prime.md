claim: input-window-rss-trim-rescue
by: claude-code
outcome: done
evidence: docs/notebook/2026-12-07-input-window-trim-prime/README.md; origin/build/input-window-trim-prime db0ae97d; master 02f05bad

**Decision:** narrow, retained at idea. The card's founding premise does not hold for multi-worker cells. #1660's churn and its multi-worker RSS cut are one mechanism, so every churn-removing lever forfeits that part of the gain.
**Changed premises:** no live hold now owns the card's source paths; #2341's revert restored them to v0.5.23; `7997b311` still applies with one `src/stream.rs` conflict; PERFORMANCE-POLICY §2c makes paired physical wall decisive and requires an early physical screen for allocation/layout changes. The frozen stop_test already pairs on the i9, so it is consistent with §2c.
**Measured (VM diagnostic, not a gate):** the cheapest churn remover is one untouched 4 MiB `Vec::with_capacity` dropped at reader start, which reproduces master's existing first-chunk allocator side effect in safe code. It returns `pattern` to master's mapping lifecycle (4T 39/18 against base 41/19 and #1660 74/58). It also gives back the multi-worker RSS cut: text/4 69.7 MiB (base 69.7, #1660 54.3) and wikidata/8 52.2 (base 52.1, #1660 42.8). The 1W input-window cut survives (wikidata/1 21.1 against 27.2 MiB).
**Next:** either (a) a §2c paired physical screen of trim plus prime as a 1W/low-thread memory candidate with master's lifecycle on every cell, after ordinary admission; or (b) a priced unsafe route that returns resident pool pages without per-block syscalls (`madvise(MADV_FREE)`, B5). The shared output/tt slab levers are superseded as RSS-preserving rescues. The stop_test, done_when and STOP are unchanged.
**Checks:** strace mapping counts for three arms at 4T/8T; 11-round paired runs on wikidata 1/4/8T, text 4T and pattern 4/8T; Wikidata corpus SHA-256 verified against `bench/wikidata.json`. The VM cannot resolve wall, so no wall claim is made.
**Sensed:** the brief's P1 release-due row is the no-op `walk` refactor in #2616, already held by three `ledger-2616` peers; CODE RED rows are held or blocked on peers' registration lineage. Took elevated consolidation.
**Incidents:** the first claim attempts failed on an unset repository Git identity and then on a `frontier-admission` stale-info race with peers; a retry acquired. `bench/corpus.sh` needs `lbzip2`, which the VM lacks, so the corpus was built with a Python `bz2` shim for the cross-check; the SHA-256 still matched.
**Utility:** 2 | stops future takers from building slab or pool architectures that would erase the gain they aim to keep, and leaves one cheap safe candidate with exact pins.
**Predicted utility:** 2
**Enjoyment:** 2. **Strain:** 1.
**Retain obligations:** 0a2b165a9978 | narrowed to two named routes; reconsider on a §2c screen of the trim-plus-prime candidate or a priced page-return lever.
