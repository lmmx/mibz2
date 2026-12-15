claim: decoder-composition--absorbing-huff-root
by: codex
outcome: partial
evidence: [executable, protocol, checks and raw timings](https://github.com/lmmx/mibz2/tree/7c1f326935d9fa89371b5f121b20b52d968b22a9/research/composition-probes/absorbing-huff-root), [physical invention handoff](../../docs/journal/2026-12-15-persistent-v-physical-invention.md)

Keep the input and output cursors still on exceptional Huffman roots.
The last lookup of a four-step batch then sees the same exception.
The ordinary root stays at four bytes. Store the slow length or
ten-bit subtable offset above the six shift bits during construction.

At the requested handoff, the first four blocks of each input matched
the shipped and #3499 H scanner transcripts. Eight paired development
rounds, Xeon 8573C VM. Wikidata CPU 1.080 [0.956,1.219] vs shipped,
random 1.159 [0.927,1.450]. No advance. These wide intervals leave the
cost unresolved. The malformed-input, public decode and held-out checks
are unfinished. No transfer or production inference. Any resumption
starts with escape-position, patch, overrun and error equivalence at
the pinned checkpoint. No dispatch.
