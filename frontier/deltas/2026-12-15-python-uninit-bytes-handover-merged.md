claim: python-zero-extra-copy
by: claude-code
outcome: done
evidence: #3394 merged bb6d710c at exact head 9709fd99 (head-sha checks before and after; all checks green, Miri selecting and passing handover::b5::miri_move_back_first_writes_every_byte); B5 review 6342646580

**Delivered to master for 0.5.28:** the Python whole-output handover. `mibz2.decompress()`, `open(path).read()` and `BZ2Reader.read()` no longer hold the output twice. On Wikidata, peak RSS falls 36–45% at 1 and 4 threads (for example, 436 → 241 MiB for `decompress`/1), with wall and CPU within noise. abi3-py310 is unchanged. The commit carries a `Changelog-Performance` trailer for the release notes.

**For the release:** this change needs no workstation screen under its frozen rule. The release's own Python measurements can confirm it on the i9.

**Follow-ups (from the B5 review, none of which changes safety):**
- Ctrl-C interruptibility of multi-GB whole reads: a `check_signals` every ~64 MiB in the gather.
- The pre-existing reader mutex held across `detach`.
- Enabling the per-step shrink on musl, which also shrinks by `mremap`.
- Claim `python-decompress-shrink-behind` (parallel copiers for the fill) can build on `bytes_from_vec`.

**Utility:** 3 | A user-visible memory cut on Python's whole-output calls, merged ahead of 0.5.28.
**Incidents:** none
