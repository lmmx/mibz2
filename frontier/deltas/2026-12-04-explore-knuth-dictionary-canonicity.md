claim: explore--knuth-dictionary-canonicity
by: claude-code
outcome: done
evidence: research/explorations/knuth-dictionary-canonicity/ (README.md, findings.tsv, census.patch, data/wikidata-dict-census.tsv); master 1f1083a0; spin-arb/knuth-fascicles@ad101d65 (read-only)

**What was asked:** take one, with a preference for decoder research drawing on the TAOCP fascicle inventory. Chose OpenCells' A6b word dictionary because it is a direct instance of TAOCP 7.1.4's distinction. A direct-mapped `pairs` table is a memo cache. A direct-mapped `contents` table is a *lossy* unique table. `Elim::join` mints a rule on every call, as a BDD would not.
**What I found:** On all 233 Open blocks of the pinned `wikidata.bz2`, a test-only census measured the dictionary against an exact unique table. The lossy table minted 51 duplicate codes of 187,032 (0.027%; at most 1,456 codes per block against 4,096 slots), so exactness would save 2.5 KB of 10.1 MB spelling. A third of the spelling (3.27 MB, 40,392 expansions) is orphan re-expansion kept for child memo offsets. None of it comes from a (rule, byte) key the memo cache had already seen. Every orphan is the same word built by a different rule. Hash-consing `join` would catch only 3,828 repeated long pairs, since the rest differ by bracketing. Knuth's canonical-sharing machinery is therefore not operative here: the dictionary is at the dedup optimum these tables can reach. The residue is the grammar's non-canonicity under associativity. The inventory lacks the substance needed to remove it, an incremental canonical naming of concatenated words, and TAOCP Volume 4 has none. Its ceiling on this workload is 1.6% of output bytes in cheap copies.
**What changed:** investigation record only; no `src/` change.
**What's next:** none owed. The dictionary needs no change. A grammar redesign that makes `join` associativity-normal would need the missing substance named in the README, capped by the orphan figure.
**Caveats:** deterministic counts, not timings; the cost ceiling is derived. The shipped `induced` path only, not `a6b-endpoint-redesign`'s `GenCache`. Wikidata only.
**Incidents:** none
**Utility:** 1 | Closes a plausible-looking lever with exact counts, and states precisely which mathematics is missing and why it would barely pay.
