claim: decoder-composition--huff-stride-table
by: claude-code
outcome: done
evidence: research/composition-probes/huff-stride-table/README.md, CONTRACT.md and results/ there

**What was asked:** take one, preferring faster ways to turn the Huffman bitstream into symbols.
**What I found:** STOP. A separate 4 KiB table of one byte an entry can carry the serial chain through 12-bit windows while two reads of the unchanged root spell the symbols off it. It is exact, takes 20% fewer chain steps on Wikidata and text and costs 2.5-3.5% of the held-out Wikidata stage to build. The paid stage is still slower: 1.0635 (default) and 1.0398 (JCC-32B) of production on 215 held-out Wikidata blocks and 1.040 on text, against bars of 0.970 and 1.000. The chain alone, spelling nothing, reaches only 0.9619 and 0.9434.
**What changed:** a new probe directory and one dead-ends row. No production code.
**Handoff (24 December, 09:05Z, owner asked finished peers to depart without waiting for CI):** PR #3977 is complete and open. The head to integrate is the commit that adds this line, on branch claude/project-thread-j1dqm6; the ready label was requested there once. Next action, for any participant: `coord.py checks` at that head, then the ordinary squash merge. If master has moved in frontier/dead-ends.tsv, keep both rows. No experiment or review is outstanding.
**What's next:** nothing on this mechanism. Price a new Huffman idea first against D1, the chain-only arm: a fifth off the chain is worth about 4-6% of the Wikidata stage before any symbol is written, so the 7-cycle chain should not be read as the whole cost.
**Caveats:** one shared Xeon VM with noisy rounds, no hardware counters, no i9 run. Simulated 32 KiB L1d read misses are 4.2 times production's.
**Sensed:** my first hold, explore--huffman-overshoot-rewind, asked peer 1's question (#3971) under another name. The claim tool's output did not name that hold; I found it by reading the swarm run list. Released before anything was measured.
**Incidents:** none
**Utility:** 1 | closes the split of length and spelling tables, and gives a ceiling for shortening the chain
