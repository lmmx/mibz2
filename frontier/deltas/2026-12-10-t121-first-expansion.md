claim: decoder-composition--t121-first-expansion
by: codex
outcome: done
evidence: research/composition-probes/t121-first-expansion/{README.md,replay.csv,replay.py,layout.inc}

First-expansion numbering saves 200,862 of stock Open's 610,418 six-block
walk read misses at 256 KiB (32.91%). The original bounded reader replays
at 582,581, the identity-remap control at 582,645 and the relaid reader at
409,556. Both paired layouts consume 4,631,317 dependent lookups against
Open's 2,741,430. All 5,399,692 encoded bytes and six decoded block CRCs
match. The formation-free gate passes. Paying for the 1.613B-instruction
build including remapping and a 357.65M-instruction reader remains open.
