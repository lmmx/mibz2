# Concepts

mibz2 decodes bzip2 as libbzip2 1.0.8 defines it, byte for byte, with every check libbzip2 makes, and decodes several blocks at once.

- [Decoder stages](<https://lmmx.github.io/mibz2/pr-preview/pr-3796/stages/index.md>): the pipeline's eight stages from Huffman to settle, with KaTeX mathematics, linked Lean definitions and Rust functions, i9 cycle shares at one and ten threads, permutation atlas roles, and levers tried.
- [Why 32 couriers beat one](<https://lmmx.github.io/mibz2/pr-preview/pr-3796/concepts/couriers/index.md>): memory-level parallelism, the decoder's premise. One courier waits at every stop to learn the next address; 32 couriers' waits overlap. The lanes, the prefetch, the per-step cost that binds next, and the measurements.
- [What is checked, and when](<https://lmmx.github.io/mibz2/pr-preview/pr-3796/concepts/checks/index.md>): block CRCs, stream CRCs, what an error reports, and the four inputs mibz2 refuses where libbzip2 does not.
- [How it works](<https://lmmx.github.io/mibz2/pr-preview/pr-3796/concepts/how-it-works/index.md>): threads, Open's eight-stage pipeline, deferred direct placement, fallback walks, Lean proofs, and SIMD kernels.
- [Prior work](<https://lmmx.github.io/mibz2/pr-preview/pr-3796/concepts/prior-work/index.md>): libbzip2; Kärkkäinen, Kempa and Puglisi (DCC 2012); lbzip2 and pbzip2.
