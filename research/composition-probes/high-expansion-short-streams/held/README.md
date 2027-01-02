# Held: run CRC and deferred expansion

`as-reviewed.patch` is the source and tests of `6c064c53e9` against master: the branch's change with Miri tests added.
It adds `unsafe` and is not adopted. `safe-run-crc/` is the checksum step without any: `cargo run --release` checks it against
the bit loop on 2,000,000 random cases and times both. The plan is in
[the successors](../../../../docs/journal/2027-01-01-performance-research/successors.md).
