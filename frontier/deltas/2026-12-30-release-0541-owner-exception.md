claim: release-0-5-41
by: claude-code
outcome: partial
verdict: owner-exception
evidence: docs/journal/decisions.md, 2026-12-30 13:15 UTC; preflight e688eb73cfa0c8c56aadfd26e25cf0c5beaced10 (VALID FAIL) and recheck 7ad7b8aed444a06e4abf13a27671a7362d0801cb (STANDS)

# 0.5.41 is published by Louis's exception for one 0.36% streaming loss

Louis authorised publishing 4e16f514 against v0.5.40 although the streaming reader on Wikidata at two threads is confirmed slower, 1.0036 [1.0011, 1.0061]. He weighed it against 7.1% less time for fresh whole output on Wikidata x4, 0.9287 [0.9258, 0.9316].

- Neither verdict changes, and neither benchmark is run again.
- The exception covers this candidate, this base and this cell. It does not carry to a later release.
- The release notes must state the loss, with both readings.
- The cause of the loss is still unknown. #4171 changed three things the streaming reader also uses: how `seat_strips` grows its arena, `inline(never)` on `construct_ranks`, and the scan in `scan_long_word_flags`. None has been measured alone.

incidents: none
