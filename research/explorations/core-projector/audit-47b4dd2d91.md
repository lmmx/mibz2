| stage | function | loops | func_rsp_refs | loop_rsp_ld | loop_rsp_st | loop_calls | partial_fwd | reload_cross | reload_same | possible_partial |
|---|---|---|---|---|---|---|---|---|---|---|
| huffman | `mibz2::block::decode_runs_bmi2::<mibz2::block::SymBuf>` | 6 | 1054 | 101 | 48 | 8 | 8 | 104 | 31 | 0 |
| mtf | `mibz2::mtf::mtf_avx2_compact` | 2 | 94 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| mtf-front | `mibz2::runs::front_avx2_u8` | 9 | 156 | 2 | 1 | 0 | 0 | 0 | 0 | 0 |
| pass1 | `<mibz2::open::Kernel>::construct_first_slot8` | 2 | 100 | 25 | 2 | 8 | 0 | 0 | 0 | 0 |
| elimination | `<mibz2::open::Kernel>::induced_out_scratch_flat_with::<mibz2::open::endpoint::Narrow>` | 12 | 637 | 115 | 48 | 4 | 6 | 58 | 50 | 74 |
| wiring | `mibz2::open::wire_xor_edges::<1008, 1024>` | 3 | 124 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| wiring | `mibz2::open::wire_fwd_edges::<1008, 1024>` | 4 | 109 | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| chase | `<mibz2::open::out_tail_tour::Arena>::chase_pages` | 3 | 80 | 8 | 4 | 0 | 0 | 0 | 0 | 5 |
| spelling | `<mibz2::open::out_tail_tour::Arena>::spell_direct_settle::<true>` | 3 | 122 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| spelling | `mibz2::open::out_tail_tour::spell_evac_u16_settle::<true>` | 4 | 108 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| settle | `<mibz2::open::out_tail_tour::PageSettlement<true>>::settle` | 4 | 67 | 6 | 1 | 2 | 0 | 0 | 1 | 0 |
| crc | `mibz2::crc::clmul_update_clean_rle1_avx2` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
