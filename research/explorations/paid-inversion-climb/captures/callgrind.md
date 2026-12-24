# Noise-free calibration: the shipped direct route under callgrind, three capture blocks

`valgrind --tool=callgrind --branch-sim=yes` on the base arm's `pic_call` (origin/master `10ffe9de12b6`,
release profile, default layout; harness/stage.py with no patch), one worker, single-block files whose
last column, primary row, CRC and symbol count equal the captures' exactly (`bzip2 -9` of the block's own
decoded bytes; `pic-capture` confirmed `L` byte-identical for x1 blocks 1, 51, 379). Instruction (Ir) and
simulated conditional-branch mispredict (Bcm) counts are deterministic, so lane candidates can be compared
with them while other agents share the CPU. Inclusive costs; m = thin rows (tour visits).

| function (inclusive) | b1 Ir / Bcm | b51 Ir / Bcm | b379 Ir / Bcm | Ir per visit (b1, b51, b379) |
|---|---|---|---|---|
| total | 12,325,138 / 60,833 | 19,046,426 / 72,228 | 20,796,193 / 87,310 | 137.1, 102.0, 108.8 |
| huffman (read_item_compact) | 1,219,181 / 5,294 | 2,220,644 / 7,973 | 2,324,421 / 8,957 | 13.6, 11.9, 12.2 |
| MTF+RLE2 front (front_avx2_u8) | 1,448,637 / 4,166 | 3,081,026 / 6,794 | 2,895,823 / 7,610 | 16.1, 16.5, 15.2 |
| construct_capped (Pass 1 .. seal, wiring) | 5,765,574 / 26,929 | 7,562,378 / 30,403 | 8,964,738 / 42,323 | 64.2, 40.5, 46.9 |
| . construct_first_slot8 | 1,581,326 / 6,137 | 2,724,220 / 6,259 | 2,731,713 / 8,046 | 17.6, 14.6, 14.3 |
| . process_chunk_slot8 | 1,298,423 / 5,546 | 2,463,935 / 5,771 | 2,414,389 / 7,346 | 14.4, 13.2, 12.6 |
| . induced_out_scratch_flat (elimination + seal) | 2,434,459 / 15,230 | 2,507,574 / 16,322 | 3,721,875 / 23,743 | 27.1, 13.4, 19.5 |
| . . FlatSliceElim | 1,022,785 / 9,718 | 1,005,566 / 10,771 | 1,537,614 / 16,065 | 11.4, 5.4, 8.0 |
| memset (all callers; rep iterations count as Ir and Bc) | 1,613,994 / 140 | 2,168,060 / 137 | 2,194,494 / 130 | 18.0, 11.6, 11.5 |
| Program::record (tour bookkeeping) | 1,067,592 / 1,973 | 1,989,920 / 2,933 | 2,335,029 / 3,241 | 11.9, 10.7, 12.2 |
| chase (run_out_u16_const_bits::<17,12>) | 831,810 / 1,899 | 1,560,252 / 2,846 | 1,896,792 / 3,154 | 9.3, 8.4, 9.9 |
| Program::emit (spelling + CRC) | 1,822,363 / 12,677 | 3,050,784 / 13,896 | 3,167,981 / 15,146 | 20.3, 16.3, 16.6 |
| . spell_inline_long_avx2 | 1,340,852 / 12,256 | 2,528,869 / 13,421 | 2,622,363 / 14,506 | 14.9, 13.5, 13.7 |
| . crc clmul_update | 443,509 / 132 | 443,151 / 142 | 442,858 / 134 | 4.9, 2.4, 2.3 |

Readings (PRICED only where a price is attached; otherwise counts):
- Spelling's simulated mispredicts are about one per seven visits (12.3k-15.1k a block). Callgrind's branch
  model is a simple predictor, so these are a proxy, not the i9's counts (UNKNOWN until read on the i9); at
  3.65 ns each they would be 45-55 us a block, 10.5-12.8 ms x1, the size of the visit-control cost the PMU
  readback found (long-visit-pmu-readback.md: control flow 1.8-2.0% of the call).
- Elimination's mispredicts (FlatSliceElim 9.7k-16.1k a block) are the other large mispredict pool.
- Instructions are not where the stage table's time is: spelling's 3.0M Ir a block is a small share of its
  127.8 ms x1; first touch and the stores' memory traffic, which callgrind does not see, dominate it.

Replay: `pic-slice` does not take multistream input; rebuild a block with
`python3 -c` (unrle1 of `load(("x1", b)).text`) then `bzip2 -9`, and run
`valgrind --tool=callgrind --branch-sim=yes --callgrind-out-file=cg.out <arm>/pic_call x1-bB.raw.bz2 1 900000`;
`callgrind_annotate --inclusive=yes --show=Ir,Bc,Bcm,Bi,Bim cg.out`. Raw rows: [calib/callgrind-rows.json](calib/callgrind-rows.json).
