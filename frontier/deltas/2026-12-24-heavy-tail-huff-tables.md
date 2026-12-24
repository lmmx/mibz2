claim: decoder-composition--heavy-tail-huff-tables
by: claude-code
outcome: partial
evidence: research/composition-probes/heavy-tail-huff-tables/README.md

# Tables with many long codes can take a wider root

Real executables send 5 to 6% of Huffman lookups past the 10-bit root, against 1.4% on Wikidata.
Every earlier comparison of root widths was made on Wikidata, text and synthetic guards.

A table with at least 4% of its Kraft mass past 10 bits, and at least 256 selectors, now gets
an 11-bit root. The mass comes from the length counts, before the table is filled. Scan time on
held-out executables and libraries is 0.89 to 0.96 of the base, node 0.98, Wikidata and text
0.996 to 1.000 (VM, both alignments, exact).

The first held-out attempt missed its `text` limit of 1.005 by 0.0004. The cause was a
per-block scan of the selector runs, since removed.

The scan is about 13% of a one-thread decode of these files, so the whole decoder gains about
1% there, unresolved on this VM. The larger gain needs 8 or more workers.

**Next:** `bench-heavy-tail-huff-i9`, after independent review and full CI at the pin. The
i9's 32 KiB L1 cache is the open risk. A PASS still needs Louis's decision, because the policy
accepts speed changes on Wikidata or text gains and this one is level there.
