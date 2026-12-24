# W00 seed panel — lens: seed-words (combinatorics on words, grammar compression, succinct rank/select, automata and context trees)

Status: SKELETON (wave 0, in progress). Build-free. Author role: seeding panel member.

Candidate roots under consideration (to be ranked): Tour->Output, Links->Tour, Bands+ThinQ->Tour,
Induced+ThinQ->Links, Syms->Runs, RawRuns->Syms, Runs->Strips+ThinQ, Arena->Induced.

Evidence classes kept separate: PROVED / PRICED / UNKNOWN.

## Resume note
If this file is still a skeleton, restart from: INV/synth/README.md, INV/synth/tools.py, INV/map/*.md;
lens mechanisms to price: repeat/grammar reuse in the tour (Lyndon/run structure), succinct rank/select
replacing chase, context-tree driven spelling.

## Progress log
- 15:4x: read contract, tools, prices, live holds, STOPs (front L18-L279 saturated; spelling L195-L257;
  chase L241-L283; construction L4-L24, #4010). Front (Huffman/MTF) excluded: chain floor binding, live hold on
  MTF->Pass1. Next: capture statistics for word classes, literal chains, LONG reuse, band widths.
- 16:0x: capture stats done (literal visits 74-93%, mean literal chain 5.4-17.5, LONG distinct words
  ~1-2k/block reused ~7x, LONG dictionary 24-157 KiB/block). Pruning facts gathered: Syms->Runs dead by
  L196 oracle; Links->Tour budget is a stale-price mirage; dictionary-level CRC dead (dead-ends row 124);
  direct-route wiring is scalar aa kernel (model 0.65 factor not applicable). Next: exact-chain
  (non-branching context) census for the Strips->Bands seeds.
