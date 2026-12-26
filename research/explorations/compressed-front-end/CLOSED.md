# Mechanisms already tried: do not repeat

Each has a record in the tree or a pull request; `evidence/show.py NAME cfg` prints the cards.

| mechanism | outcome |
|---|---|
| decode past the end of a selector run, then rewind (#3971) | lost: the tail loop came back as a mispredict |
| code length at every bit position, then jumps (#3974) | 1.91x |
| oracle for selector-run ends (#3976) | ceiling 1.4-1.9% of the call |
| byte-stride automaton (#3977), boundary automaton (#3986) | tables too large |
| bitmaps made while Huffman flushes (#3978) | free bitmaps are worth 0.3-1% |
| Huffman emitting exact (rank, run) pairs (#3983) | free pairs are worth 0.65-1.8% |
| selectors by byte shuffle (#3984) | selectors are at most 3% of the scan |
| 11-bit root (#3988) | binaries 0.89-0.98, Wikidata unchanged |
| rank vector carried between steps, three shuffles (#3990) | front 0.92; ordinary tuning |
| length by comparison (#3991) | random and packed data only |
| AVX2 lanes over several blocks with gathers | gathers cost more than they save |
| tables that execute runs | runs rarely finish inside one lookup |
| queues of runs in place of rows (OutQ32) | wiring +35-40% |
| queues at final bucket addresses | at most 2 of 71 Mcycles |
| faster MTF list move alone | about 3% of a one-thread decode |

Not properly closed: two blocks' Huffman streams in one loop. The best kernel read 0.886-0.923 on a
Haswell VM; later rejections used kernels that spilled registers, exits at every run, or static pairs.
