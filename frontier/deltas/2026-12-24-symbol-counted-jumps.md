claim: decoder-composition--symbol-counted-jumps
by: claude-code
outcome: done
evidence: research/composition-probes/symbol-counted-jumps/README.md, CONTRACT.md and results/ there

**What was asked:** take one, attacking the Huffman decoder's serial bit-offset dependency with a different representation.
**What I found:** STOP. AVX2 compares give the code length at every bit position with no table, and shuffles compose them into jumps of exactly four codewords, so table loads leave the chain. The decoder is exact on 431 Wikidata and 52 text blocks but takes 1.81-1.92 of production's kernel on Wikidata. The dense arithmetic alone is 0.61. Oracles bound the wider question: with every root lookup's position free, spelling still costs 0.53-0.54, so a same-thread boundary producer has 0.38 to spend for an 8% kernel gain, and it must give lookup positions (one lookup a symbol is 0.84-0.85). Code lengths at every position alone cost 0.38-0.39.
**What changed:** a new probe directory and one dead-ends row. No production code.
**What's next:** nothing on this mechanism. Price a new boundary producer against the 0.38 budget before building its payload.
**Caveats:** one Xeon VM, no hardware counters, no i9 run; malformed input was not tested because the arm stopped first; the bounds add separately timed arms.
**Incidents:** none
**Utility:** 1 | prices what any same-thread replacement for the Huffman offset chain can spend
