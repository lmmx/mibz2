# 0.5.43: the in-memory reader at ten threads, registered before data

Claim `release-0-5-43`. Candidate `c83763d5afe365fd4de2025862cad387a7c0258f`, base v0.5.42 (`139e39d32f452fc86df4fcc0b93f2b9b2301da32`).

#4258 changes `BzReader::parallel_in_memory` at two to four threads. At ten it takes the path it took before, but the pool's code is compiled differently, and its qualification has no cell there. Its second review (6585156655) therefore asked that the release's own i9 comparison cover ten threads. The §3.5 preflight times ten threads, but only of the streaming reader.

## Run

`bench-release-0543-inmem`: `parallel_in_memory`, through `Read` and lent through `fill_buf`, each build of the candidate paired round by round with v0.5.42's. 24 rounds, ten threads, every online CPU allowed. Wikidata x1 and x4, text, records, random, pattern, onebyte and runs. Both libraries are built under this commit's `examples/ab.rs`, and the output of every run is compared.

One attempt.

## Rule

`bench/release_apis.py judge --only mibz2-inmem,mibz2-inmem-lent --threads 10 --rounds 24`, which applies the §3.5 rule to each of the two ways of reading:

- any Wikidata loss beyond noise, on x1 or x4, is a FAIL;
- a text loss is weighed by PERFORMANCE-POLICY section 2 rule 2, other files by its secondary allowance, and peak memory by rule 4;
- a missing, incomplete or unreadable cell, or two different outputs of one file, is VOID.

A FAIL or VOID stops publication, and is recorded, not re-run. No gain is asked for: none is expected at ten threads.

Rule 2 accepts a text loss only beside a Wikidata gain, and none is expected here, so in practice any text loss beyond noise is also a FAIL. Six cells therefore carry the risk of failing by chance: Wikidata x1, x4 and text, each read both ways. The reviewer put this rule on #4243's ten-thread samples, 24 rounds at a time (review 6586205192). One v0.5.42 binary against itself failed 12% of the time, and v0.5.42 in two code layouts 7% one way and 19% the other. So a level candidate fails about one time in eight, or more if its code is placed differently. That is the price of the policy's rule, and is stated here so that a narrow FAIL is read with it. It is not a reason to release on one.

What a PASS shows is limited too. In those samples the 95% intervals were about 1.2% either side on Wikidata x4 and 1.6% to 2.1% on x1, so a real loss of 1% could pass. Other files may lose up to 5%. The release record gives the intervals and lists any such loss. It does not say "unchanged".

## Prediction, recorded before the data

Every Wikidata cell is within 1% of v0.5.42, and no cell is slower beyond noise.
