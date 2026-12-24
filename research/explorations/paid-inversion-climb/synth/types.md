# Registered artefact types

#4010's (reference semantics: synth-operation-holes/holes.py, functions `syms` .. `spell`; x1 units `tools.N`):

| type | meaning | x1 count unit |
|---|---|---|
| RawRuns | the block's compressed bits | syms (24.97M) |
| Syms | Huffman-decoded MTF/RLE2 symbols | syms |
| Runs | the last column's maximal runs (byte, length) | runs (16.32M) |
| ThinQ | per-byte queues of thin rows (Pass 1) | m (26.57M) |
| Strips | runs longer than LIMIT 16, cut at the primary row: (from, to, w, byte) | strips (755k) |
| Arena | elimination nodes initialised from strips | strips |
| Induced | the induced interval exchange after right-end elimination | bands (828k) |
| Bands | sealed bands and the word dictionary | bands |
| Links | links[row] for thin rows (first-return successor and code) | m |
| Tour | the 16-bit code sequence of the chase, in tour order | m |
| Output | the decoded block, RLE1 settled, CRC checked | n (209.7M) |

New types (append: name, definition from reference artefacts, unit, x1 count, who registered it, wave):
