# CRC-carrying RLE1 boundary transfers

Claim: decoder-composition--rle1-crc-transfer-summary

## Prospective contract (2 December 2026, before implementation or data)

Extend the exact five-case RLE1 transfer from
`research/composition-probes/rle1-boundary-summary` at
`19feff7eb3922a18e655d4e14b1837cd06a3a41e` with the CRC of its emitted bytes.
The input is an already ordered pre-RLE1 byte chunk and an arbitrary pending-run
state. Output is its outgoing state, emitted length and non-reflected CRC-32
linear action. Composition must not read the original or decoded bytes.

Preserve successful output, `RunUnfinished`, and the partial output CRC on that
error; defer the final pending run exactly as the existing scalar reference does.
CRC uses polynomial 0x04c11db7, initial register 0xffffffff and final complement
(`src/crc.rs`); distinguish the zero-seeded linear remainder from the final CRC.
A pending count's incoming byte is arbitrary: merely adding a CRC to each old
normalized row is insufficient. Test a prefix-substitution correction, or report
a counterexample. Empty chunks are identity. No production source changes.

Budget: 75 minutes and 120 CPU seconds of local reference checks. Standard-library
Python only; no workstation run, dependency or native performance claim. Freeze
exhaustive binary strings through length seven and all partitions, every 1,025
incoming states on selected chunks, all byte-valued counts, arbitrary CRC seeds,
three-way associativity, seeded run-heavy inputs and malformed final runs.
Cross-check CRC with an independent bitwise recurrence and the standard check
vector 123456789 = 0xfc891918. Record source hashes, commands and counts.

Decision: retain the operation if all exactness checks pass. Give its proof,
storage and paid construction/composition costs, including matrix precomputation,
not a decoder speedup. Test a closed-form homogeneous-run constructor as the
bounded algebraic variant; account separately for discovering runs and writing
output. The next useful native integration must price a real word/chunk producer,
prefix planning, expansion and CRC against production. This does not solve BWT
ordering, malformed bitstreams, parallel scheduling or production adoption.
