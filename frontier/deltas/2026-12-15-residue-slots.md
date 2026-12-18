claim: decoder-composition--residue-slots
by: codex
outcome: done
verdict: stop
evidence: [code, methods, all rows and checks](https://github.com/lmmx/mibz2/tree/2ef51ff25f35b3b0fb92d398545f45a404213b10/research/composition-probes/residue-slots), [packed pin](https://github.com/lmmx/mibz2/tree/6ee57589ee785f219a504af2a7a1fbbca70be8ce/research/composition-probes/residue-slots)

Charge every maximal event w mod 32 in the producer, including large
strips. Retained runs have the exact required width. Cancel each large
strip's charge at its consumer by changing one base. This removes
conditional counting from MTF and cursor dependence between thin runs.

At 233 Open blocks of Wikidata, 16 paired rounds on the Xeon 8573C VM,
the wide form took 1.082 [1.002,1.169] of #3488 flat fusion when both
stages were charged. Narrow to a 32-bit event and recover the rare large
strip's ordinal from the last real end. Scatter .857 [.813,.903] versus
Slot8, MTF 1.232 [1.101,1.379]. Joined time against maximal gaps from
#3461 was 1.109 [1.030,1.194]. Stop both. The per-run producer update
still costs more than it saves. No full or physical reader claim.

Initial admission refused block 23. Deduct phantom charges for the actual
cap. Both final builds agreed on every strip, wire and raw byte. Original
13,100-case differential passed all parity comparisons on both. Packed
failed the separate coverage assertion on its 16-bit limit. Kept that
failure and added 210 targeted cutoff checks. No adoption or B5 claim.
