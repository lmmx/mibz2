# First-expansion numbering of depth-three paired words

Frozen comparison at 8843eab9. Use the six admitted columns at 41c03a5b,
the COST.md reader, compiler flags and Callgrind cache geometry. Preserve the
route, record/part order, Step text, grammar sharing and left-first expansion.
Change only internal node IDs, child pairs and root references. Allow one
six-block run each for original, first-expansion and identity-remapping
control, plus correctness checks and recovery of failed executions. Compare
walk DLmr against Open's published 610,418. The gate passes at 457,813 or
fewer. Check encoded bytes against backwards LF and post-RLE1 bzip2 block
CRC against the six recorded header CRCs. Formation is free for this gate.
