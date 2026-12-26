claim: decoder-composition--huff-boundary-quotient-automaton
by: claude-code
outcome: done
evidence: research/composition-probes/huff-boundary-quotient-automaton/README.md, CONTRACT.md and results/ there; harness 6a4b3e9b8b75be1228f50f924e5bb16b1c4ec144

**What was asked:** take one, attacking the serial bit-offset dependency of the Huffman decoder with a different representation, not another instruction-level rewrite.
**What I found:** STOP. Where codewords start needs far less state than which codewords they are: a canonical code's length residuals number 22 a table on Wikidata, so an exact automaton stepped by stream bytes (2 KiB a table, 2-cycle chain, no speculation) supplies true boundaries, and symbols are read in independent cells between them. It is exact on 562 blocks and 9,000 damaged ones, and slower: the best arm takes 1.110 of production's kernel on Wikidata and 1.369 on text with its tables built for free (bar 0.94). The chain does break: on one endless synthetic run with no failed cell the cells take 0.75 to 0.87. Real selector runs average 132 symbols, and at those lengths the gain is between nothing and 6% even with every cell failure removed; real symbols also fail 7.6% of cells.
**What changed:** a new probe directory and one dead-ends row. No production code. The Rust harness is pinned by commit, not merged.
**What's next:** nothing on this mechanism as built. Cheaper failures cannot rescue it; a successor would also need run starts and ends that cost almost nothing. Its leanest cell runs 11.6 instructions a Wikidata symbol against about 9.6 for the shipped batch, so a four-wide core has less room than this VM. The boundary finder is reusable for codes held over thousands of symbols.
**Caveats:** one Xeon VM with wide round-to-round spread, no hardware counters, no i9 run; table construction, the JCC-32B build and whole decodes were not timed because the ceiling step failed first.
**Sensed:** a first synthetic test was read as failure-free and suggested the cells never gain; its census showed 2 to 8% failures, and the corrected test reversed that reading. Both are kept.
**Incidents:** none
**Utility:** 1 | shows the bit-offset chain can be broken exactly, and that selector-run length, not the chain, is what stops it paying
