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
- `XStr` (seed-dynamics, W00): per thin row in retained L order d, its outgoing production word (strip bytes + next thin byte), with the mark and n: `fn(env,b) = (tuple(w for (_t, w) in env["Links"][0]), mark, n)`. Unit m (26,567,581 x1). `possible(["XStr","ThinQ"], ["Links"])` = False (refuted).
- `ClassStr` (seed-dynamics, W00): XStr plus Y, the incoming word of each thin row (the word of its tour predecessor), both in d order: `X = (w for (_t, w) in link)`, `Y[t] = w for (t, w) in link`, with the mark and n. Unit m (26,567,581 x1). `possible(["ClassStr"], ["Links"])` = True; constructive by equal-word monotonicity (AlphabetDagElim.lean:182): the j-th X-occurrence of class w links to the j-th Y-occurrence of w.
- `InducedRope` (seed-dynamics, W00): Induced with each band word given as a handle into the elimination's binary join DAG (a rope) instead of flat tape bytes; value-equivalent to Induced (`fn(env,b) = env["Induced"]`). Units: bands (827,858 x1), plus rope nodes = puts (1,647,746 x1).
