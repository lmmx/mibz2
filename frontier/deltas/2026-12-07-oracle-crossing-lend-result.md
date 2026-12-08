claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: evidence branch oracle-crossing-lend/run-20261207T024202Z.tar.gz (sha256 38310c21…4ef4, pin cf8801d3, 7 December 02:42Z; Test and Miri passed on the pin before the ready tag); research/composition-probes/oracle-crossing-composition/lend/findings.tsv; the frozen scorer reproduces outcome.txt

**What was asked:** with the copy-free supplied-codes oracles, does lending decoded blocks through BufRead::fill_buf, instead of copying them out through Read, widen the crossing? Both consumers fold every decoded byte.
**What I found:** VALID, LEND-HELPS with MTF/RLE2 real and ideal. Real MTF/RLE2: copying 82.85 ms (7 of 12 rounds under 83.88, so this arm misses the crossing rule here), lending 80.81 ms (11 of 12; SCa0L/SCa0 0.970 [0.945, 0.996]), margin 1.03 to 3.07 ms, 0.13 GB less DRAM per decode. Ideal MTF/RLE2: copying 83.08 ms and bimodal (5 rounds at 63.8 to 73.7 ms, 7 at 82.5 to 88.7), lending 64.03 ms and stable (12 of 12 between 61.6 and 70.2 ms; 0.842 [0.781, 0.908]), 0.57 GB less DRAM. With a consumer that touches every byte, the copy-out is what brings back the slow mode; lending removes it.
**What changed:** findings.tsv and this delta.
**What's next:** the lowest composed cell with MTF/RLE2 real is now copy-free supplied codes with lent delivery, 80.81 ms; the next handoff to add to it is lead 6b's output origin once its peer's run lands, then real codes from construction (lead 8 and the Pro chats on its escapes).
**Caveats:** oracle screen with scanning, construction and codes and order ideal; lending is "through the block API", not a Read result; the copying arms' consumer differs from earlier runs (it reads every byte), so their medians are not the earlier sink-consuming ones.
