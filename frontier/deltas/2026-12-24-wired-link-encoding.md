claim: decoder-composition--wired-link-encoding
by: claude-code
outcome: done
evidence: research/composition-probes/wired-link-encoding/{README.md,screen.rs,census.patch,results/}

# Fewer bytes per link: the code is free in bits, not in the chase

The owner asked for producer-side encodings of the same retained rows that hold fewer bytes in
the dependent chase. A census of the 233 Open Wikidata blocks shows that the link's code is a
step function of the source row: 58.6 rows per run of equal code, at most 41 runs in any 64
rows, and a literal's code is the F-bucket of its row. So a 3-byte link
(`next | run mod 64`) or an 18-bit packed `next` plus small tables rebuilds the code exactly,
with no escape. A self-contained link still needs 26–30 bits on every block.

The constructor screen ran on the real tables and both exact forms matched the shipped code
stream on all 233 blocks. The rebuild needs the source row in each lane (12 more live registers in the shipped 12-lane chase, which is already at its spill-free limit) and costs
+0.37–0.61 ns per hop (3 B) and +0.82 ns per hop (18-bit) on an L2-resident core, and the
3-byte stride alone adds +0.13–0.19 ns. The free footprint gain the projector gives a 3/4-size
table is −5.2% of walk time (generously −13% at ten workers). The best net is about 0.5% of a
fresh call before the wiring's read-modify-write at band ends, below the 3% floor fixed before
the timed runs. STOP with no constructor and no i9 run. Reopen on a measured i9 free oracle
showing at least 15% for a 3-byte stride, or on a consumer that already holds the source row.
