claim: decoder-composition--strip-constructor-lb64-i9
by: claude-code
outcome: done
evidence: PR #4101 at 2622ecdb078cb9ca929df0aae9b64ebec7b879c0; PR #4111; frontier/deltas/2026-12-27-ordered-j3-and-word-crc-reconciled.md

# Correction: #4101 stays open, because LB64's loss does not settle CRC elision

`2026-12-27-ordered-j3-and-word-crc-reconciled.md` ends by closing both #4097 and #4101. That is right for #4097, which H81 contains. It is wrong for #4101. The evidence in that record stands; only its disposition of #4101 changes.

- **The build is superseded.** FIUW8's later version, LB64, has run on the i9 and lost.
- **The mechanism is not.** LB64 also numbers words by width class, and the run did not say which part cost the time. CRC elision itself is neither confirmed nor refuted.
- **#4101 is open again as unrun evidence.** No i9 run is planned. Its registration has no arm that separates CRC elision from the width classes, so it would not answer the question as it stands.
- **The `dead-ends.tsv` row** for `settled-word-quanta` stops the builds it names, FIUW8, J129 and W65, and not the mechanism. Its last sentence says what would reopen CRC elision.

**Also corrected:** the strip-constructor README called its base "the decoder of 0.5.38". The base was 0.5.38 and #4027, in every arm. No figure changes.

incidents: none
