# Endpoint fragment and chunk census

**Cited narrative.** [Ranking chunks without ranking their words](../ranking-chunks-without-ranking-their-words.md)
develops the construction, proof, counted costs and physical handoff.

**Checked (scope and pins).** This bundle starts from master
`9148c8b1b9ce599bcec40fca8c689ec037de35da`. Its question is whether native Open
wiring can acquire text-contiguous groups without receiving word positions or
first following the word routes. Input windows are at
`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a:windows/wikidata-20261019/`;
timing evidence is read at `d8c7f04348e0d35242db79fb7d371456d060fd04`.

**Checked (contents).** `registration.md` was hashed before the new census;
`census-receipt.md` records that hash, the two source hashes, commands and the
accounting-only correction between the retained `groups-v1.tsv` and `groups.tsv`.
`group_census.cpp` checks all 233 Open blocks at capacities 32, 16 and 64.
`groups.tsv` preserves every block/capacity row; `summarize_groups.py` produces
`group-summary.tsv` without fitting. `check_endpoints.py` is an independent
finite permutation checker; its output is `finite-results.json`.

**Checked (basis).** `basis-audit.md` records reproduction of the incoming-word,
compulsory-end, wider-word and consumer checks, including both complete consumer
patch ledgers and the native slot replay. The unmerged row-wiring result is
separately pinned to `1f9dcf78d9369c949d54a4c40f018f08009578cb`.
`timing-audit.md` independently reads and scores the archived nocopy, mreal and
lend receipts; it is not a new workstation measurement.

**Checked (measurement boundary).** The census reports accesses of a specified
scalar indexed-RAM schedule and its storage capacities. Those accesses exclude
checker diagnostics, allocator implementation metadata and common spelling,
RLE1, CRC and output handling. They are not measured DRAM bytes, retired machine
accesses or elapsed times. Both new delivery and real producer have unmeasured
DRAM and wall costs. No target-machine budget has been earned for this form.

**Cited (unchanged decoder contract).** The contribution is confined to the
journal and its offline checkers. It changes no production decoder path.
Valid-block output and CRC checks do not certify a future integration's
malformed-input behavior; that integration retains the bounds, fallback and
observable error/output rules in `src/open/lanes.rs`, `src/rle.rs`, `src/lib.rs`
and `frontier/DECODER.md` at the starting master pin.
