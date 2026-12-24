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
- `FoldedStrips` (seed-words, W00): the survivors of the exact-chain fold of Strips. A strip x with to_y == from_x and w_y == w_x for some strip y is absorbed into y. Each survivor carries (pos, image start after its maximal exact chain, w, word = its byte then the absorbed bytes in chain order). Closed exact cycles are kept raw, plus the thin canon, mark and n. DSL: `img = C[c] + thin_before + thick_before[c]`; succ = the strip starting at img with equal w. Unit: survivor strips, 482,534 x1 (755,021 - 272,487, record 2026-12-17). `possible(["FoldedStrips"], ["Bands"])` = True and `(["FoldedStrips"], ["Induced"])` = True on the exhaustive suite; the lossy control (word -> len) -> Bands = False.
- `CLinks` (seed-systems, W00): Links contracted by the strict alphabet-DAG rule with chain bound K. P = rows v with a literal outgoing word, v != mark[1], and rank(last byte of the predecessor's word) < rank(F(v)) (`order-frozen.tsv` rank; any total order is exact). Each retained u keeps its original index and holds (succ after skipping pulled rows, w(u) ++ the absorbed literals, original hop count). The hop count is needed only for periodic small blocks. Real blocks stop at n. Production form: 4 B (code<<bits | succ) at the original row index (sparse, no compaction), merged words minted as dictionary codes. Exhaustive check: 13,428 block x order cases, 0 mismatches, for K = 1, 3 and unbounded. `possible(["CLinks"],["Output"])` = True, `(["Induced","ThinQ"],["CLinks"])` = True. Cycle safety: `dagOrderElim_no_full_cycle` (research/permutation-product-probes/alphabet-dag-literal-contraction/AlphabetDagElim.lean:79). Unit m' (retained rows). x1 is about 0.572 m = 15.20 M for K=3 and 0.686 m = 18.21 M for K=1 (16 dev captures pooled: 42.80% / 31.45% removed).
- `LitMap` (seed-systems, W00): d-indexed bitmap of thin rows whose outgoing word is a literal. Seal writes it in d order: `fn(env,b) = tuple(len(w) == 1 for (_s, w) in env["Links"][0])`. Unit: bit per thin row, m = 26,567,581 x1 (14-29 KiB a block, L1-resident).
- `PhraseTable` (seed-systems, W00): the greedy LZ77 parse of a block's output, with (output offset, source offset, length, resume row) per phrase, where the resume row is the thin row the tour reaches at the phrase end. Unit: phrase, about 4.93 M x1 (42.5 B/phrase, synth-operation-holes/results/links-copy-parse.txt). No `possible` run.
- `SymLag` (front-joint, INV1): the window of Syms written by Huffman batch k-1 (4 root lookups, about 8.3 symbols), read by the front's literal step while batch k issues; the front's read cursor trails the decoder's write cursor by at least one batch. Value-equivalent to Syms (`fn(env,b) = env["Syms"]`, split at batch ends); a schedule artefact, not a new store: SymBuf is still written for the decline fallback. Unit: batches, 2.80M x1 (93.2% of 12.0M lookups / 4). Used by INV1/front-joint.md FJ1.
- `SparseStarts` (huffman, INV1): the block-start bit offsets of a compressed input as found by scanning only windows `[jD, jD + W + 6)` (W = 64 KiB, D = 256 KiB), completed by chaining: block k+1's start is block k's Huffman end bit (after an end-of-stream record, its CRC, padding and the next `BZh` header). Value-equivalent to the full magic pre-scan's start list once every chain has run (`fn(env, file) = sorted(block starts)`); a windowed start no chain lands on is a false positive and is dropped. Unit: blocks, 431 x1 (233 with >= 48 selectors), 12 streams. Used by INV1/huffman.md C-huff-2.
