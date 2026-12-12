# Cell values and validation from the same observation

After [the fixed clock](../cadence/README.md), ask what else an
instruction determines. At 32-byte cells and 64-byte stores, the
last committed value of a cell is a byte select of two *known*
unaligned source windows. No output reference. Feed those aligned
values to the genuine polynomial computation while making the
one final write. Also price absorbing transitions into storage.
Allow a 16-bit instruction to denote either a byte offset in a
shared part or a 32-byte index in a private part. No full
intermediate output, no carried address, no entry/exit length.

Test both with and without the actual CRC fused, in the same
cadence benchmark as the overlapping stores, and against the same
supplied D cursor. Keep that driver's exact byte checks, ordered
output loans, combined CRCs, u64 fold, reused buffers and shuffled
order. Eleven rounds after checks. Record compiler cost separately
including deciding on the shared part. Test polynomial parity with
an independent bytewise path and adversarial short tails on the
synthetic forms. Seek a supplied-input wall ratio below 0.9 vs the
cursor in both serial and three-worker cases. The remaining
obligation is actual acquisition even if this screen passes.
