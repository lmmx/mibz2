# A priced catalogue of building blocks from outside implementations

*21 December 2026, about 00:22. An advisory response recorded verbatim. Context: the bulk-operation synthesis pilot (docs/journal/2026-12-20-bulk-operation-synthesis.md) had been sent for Pass 1 → induction. A review observed that such a search "is only as inventive as the building blocks you give it": if a fused primitive is hand-defined, the search can only confirm whether it helps. Louis asked where more building blocks could come from. Of the sources suggested (the repo's 47 priced primitives, the repo's history of measured kernels, Lean theorems read as operations, outside implementations, and generated fusions), Louis singled out outside implementations: "I don't just want to do the cheap upgrade. There's potentially lots of stuff we could get here. We could do this properly." This was the response.*

Agreed. Done properly, this is a project in its own right: **build a priced catalogue of building blocks from the best outside implementations**, then let the synthesis search run over it. There's a lot of relevant prior art:

- **`libsais`** (its `unbwt` is the best CPU inverse BWT around) and **`libbsc`**, both by the same author, who has spent years on exactly our problem;
- **libdeflate**: multi-symbol table-driven Huffman decoding;
- **zstd**: FSE/ANS table decoding;
- **simdjson**: bitmask-to-index and structural-scan techniques;
- **Lemire's libraries** (streamvbyte, FastPFor): SIMD packing and unpacking;
- **sdsl-lite**: rank, select, wavelet trees;
- **the classic data-parallel toolkit**: segmented scan, compaction, partition, merge-path;
- `libcubwt`, which is GPU-only, so we take its *algorithms*, not the code.

The design points that make it "proper":

- **Each primitive gets a precise spec, a Rust kernel and a measured i9 price**, with provenance recorded. No guessed prices.
- **Reimplement, don't vendor.** Read the source or paper, write our own Rust, check licences, and credit sources in the docs. Nothing outside enters the library's dependencies; research harnesses only.
- **Head-to-head references.** Before mining `libsais` and `libbsc` for parts, run them whole on our Wikidata blocks. If either inverts the BWT faster than some stage of ours, that's directly informative.
- **The catalogue lives in the cost map,** so every future session (synthesis, hill-climb, algebra) can use it.

**For Antigravity (Orchestrator, Neon High / Helium High):**

```
Owner direction (21 December 2026): build a priced catalogue of building blocks for decoder synthesis from the best outside implementations, then run the bulk synthesis over it. The synthesis search is only as inventive as its building blocks (docs/journal/2026-12-20-bulk-operation-synthesis.md); today it has the repo's 47 priced primitives (research/cost-map/results/i9-prices.json, atlas_primitives) and hand-defined fusions. Do this properly, not as a quick upgrade.

1. SURVEY: study the best relevant implementations and literature and list every primitive that could compute part of any decoder stage, with provenance (project, file or paper, licence) and the stage it could serve. At least: libsais (unbwt, the inverse BWT) and libbsc, both by Ilya Grebnov; libdeflate (multi-symbol table-driven Huffman decoding); zstd (FSE/ANS table decoding); simdjson (bitmask-to-index and structural scanning); Lemire's streamvbyte and FastPFor (SIMD pack and unpack); sdsl-lite (rank, select, wavelet trees); libcubwt (GPU-only, so its algorithms only); the data-parallel literature (segmented scan, stream compaction, partition and multisplit, merge-path); and AVX2 and BMI2 idioms (pshufb lookups, pdep/pext, vpmovmskb with tzcnt). Check frontier/dead-ends.tsv and the 28 existing libsais mentions first, so nothing is re-tried blind.
2. HEAD-TO-HEAD REFERENCES: build libsais's and libbsc's inverse BWT in a research-only harness (never a library dependency) and run them on the 233 Open Wikidata blocks and the breadth corpora on the i9, against our own BWT stages at the same block boundary. Report where any of them is faster and why.
3. SPECIFY AND IMPLEMENT: for each promising primitive, write a precise input-output spec in the synthesis language (and in Lean where it computes something algorithmic), reimplement it in Rust from the source or paper (do not vendor code; respect licences; credit sources in the docs), and verify it exactly against a reference on small exhaustive inputs and real blocks. Unsafe code needs B5 review.
4. PRICE: measure every primitive on the i9 with Wikidata-shaped inputs at realistic sizes, in one or more frozen recipes whose batches fit the runner's batch_seconds allowance, with machine-code parity confirmed. Queue, signal and verify the ready tags, and check receipts rather than assuming runs started. Add the prices to research/cost-map as a catalogue with provenance, and link each primitive from the relevant stage page.
5. FUSION RULE: do not hand-define fused primitives. Two primitives that traverse the same sequence in the same order may be fused; every fusion the search proposes gets a generated kernel and a measured price before it can enter a winning program.
6. SYNTHESIS: rerun the bulk synthesis for Pass 1 -> induction (with wiring's thin-run order in the output spec) over the full catalogue, using the fusion-state key from the journal (Closed, RunStream, RunStreamWithThinOrder). Then extend to other stages and pairs in order of their share of CPU. For every winner, report whether it deletes work or only moves the same writes inside a fused operation. Gate: 3% on paper against the actual parent, then Lean certification and a real-data kernel.
Checkpoint to docs/journal/2026-12-21-primitive-catalogue.md after each phase; the catalogue is a deliverable even if synthesis finds nothing.

RULES
- Commits as Louis Maddox <louismmx@gmail.com>, author and committer. No AI attribution. Name mechanisms, not models. Land work as PRs; coord.py head-sha before and after any merge; owner-only decisions in needs_louis.
- No GPU, no PGO, no cloud machines, no stored sidecar or index, no gating on CPU model names. Full-decode speed only.
```

This is a multi-day effort. The survey and head-to-head will be the first useful checkpoints. If `libsais` beats any of our stages on our own blocks, that changes priorities on its own.

## Correction (00:31)

Louis queried the claim that libsais's `unbwt` is "the best CPU inverse BWT around". The repo's own record corrects it. On 27 October libsais's cyclic inverse beat mibz2's plain walk by 16–34% on Wikidata, and its pair walk, once ported, was slower in mibz2's code (docs/journal/2026-10-27-pair-walk.md). By 29 October the two were at rough parity on the VM (5.62 against 5.32 ns/B), and libsais lost on CI's AMD runner at 1.44× mibz2's kernel time (docs/journal/2026-10-29-bz2ngrs.md, 2026-10-29-expert-review.md). Since then mibz2 has moved to the Open algorithm (induction and word-level spelling), and the whole decode now costs about 1.3 ns of CPU per output byte across all stages. libsais is the best mature implementation of the classic walk, not a competitor to the current decoder. Its role in the catalogue is as a source of well-engineered building blocks (bucket handling, multi-step tables, prefetching patterns), and the head-to-head step is a brief reference point rather than something that could change priorities. Step 2 of the prompt above should read:

```
2. REFERENCE POINTS (brief): mibz2 has outpaced libsais's whole inverse BWT since moving to the Open algorithm (October comparisons: docs/journal/2026-10-27-pair-walk.md, 2026-10-29-bz2ngrs.md, 2026-10-29-expert-review.md). Rerun libsais and libbsc briefly on the 233 Open Wikidata blocks in a research-only harness, only to confirm where we stand and to time their individual components; treat them as sources of building blocks, not competitors.
```
