#!/usr/bin/env python3
"""`../../join/tests/faults.py` for a tree of this directory's `make.py`, with the faults that can be put into it.

usage: faults.py TREE WORK [NUMBER..]"""
import importlib.util
import pathlib
import sys

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("join_faults", pathlib.Path(__file__).resolve().parents[2] / "join/tests/faults.py")
join = importlib.util.module_from_spec(spec)
spec.loader.exec_module(join)
POOL, FRONT, HEAD = join.POOL, join.FRONT, join.HEAD
LIST, LANE = "a_list_as_long_as_the_block_may_ask", "the_lane_reads_as_the_shipped_stage"
READERS, FULL = "each_block_has_its_reader_and_all_have_one_buffer", "the_lane_is_for_files_with_full_blocks"
ENTRIES = "let need = sels.min(most) + 1;"

join.TESTS, join.TWO = ["joined::", "pool_tests::"], set()
join.FAULTS = [
    ("none", None, "", "", None),
    ("57 bits of 56", HEAD, "r.skip((two + 1).min(56))", "r.skip(two + 1)", "lengths_that_fill_the_register"),
    ("a refill from 18 bits on", "joined/lanes.s", "cmp     ebp, 64 + 17 ", "cmp     ebp, 64 + 18 ", "the_last_bit_of_the_register"),
    ("no admission", FRONT, "if !ranks::admits(b, k) {", "if ranks::admits(b, k) != ranks::admits(b, k) {", "what_is_not_admitted_is_left_alone"),
    ("a cell too few", "joined/layout.rs", "const CELLS: usize = 2294;", "const CELLS: usize = 2293;", "the_table_with_the_most_cells"),
    ("a refused block's buffer lost", FRONT, "tally!(Bad);\n                Err(syms)", "tally!(Bad);\n                drop(syms);\n                Err(SymBuf::default())",
     "bad_headers_between_sound_blocks"),
    ("the same, refused by its header", FRONT, "return Err(syms);", "drop(syms);\n            return Err(SymBuf::default());", "bad_headers_between_sound_blocks"),
    ("no check of the input's end", FRONT, "if bit <= job.data.len() as u64 * 8", "if bit <= u64::MAX.max(job.bit)", "a_block_ended_by_the_zeros_past_the_input_is_refused"),
    ("a limit too high", FRONT, "max_len: h.max_len,", "max_len: h.max_len + 1,", LANE),
    ("the guard's exit taken for the other", "joined/lanes.rs", "l.meet(why == GUARD);", "l.meet(why != GUARD);", LANE),
    ("the first block's level for all", POOL, "until, levels[i], &mut buf", "until, levels[0], &mut buf", "mixed_levels_and_tiny_blocks_at_every_worker_count"),
    ("the lane asked for all 256 bytes", POOL, "} else if joined::all_bytes(data, bit) {", "} else if joined::all_bytes(data, bit) && level > 9 {", READERS),
    ("the header's bytes a bit off", "joined.rs", "bit.saturating_add(48 + 32 + 25)", "bit.saturating_add(48 + 32 + 24)", "a_block_of_all_bytes_is_known_by_its_header"),
    ("an entry too few", HEAD, ENTRIES, "let need = sels.min(most);", LIST),
    ("the same where all are asked for", HEAD, ENTRIES, "let need = (sels + 1).min(most);", LIST),
    ("no end mark by the slow reader", HEAD, "    list[n + 1] = run(TABLES, 1);\n", "", LIST),
    ("a list that grows once", HEAD, "if list.len() < need {", "if list.is_empty() {", "bad_headers_between_sound_blocks"),
    ("a list for any block", HEAD, ENTRIES, "let need = MAX_SELECTORS + 1;", LIST),
    ("a group too few", FRONT, "rows.min(bits).div_ceil(GROUP)", "(rows.min(bits) / GROUP)", LIST),
    ("groups by the header alone", FRONT, "groups(&job),", "groups(&job).max(1 << 20),", LIST),
    ("the block's own bit for the next one's", POOL, "bits.get(i + 1).copied()", "bits.get(i).copied()", FULL),
    ("the input's end for the next one's", POOL, "bits.get(i + 1).copied()", "bits.get(i + 1).copied().filter(|&b| b == 0)", FULL),
    ("the shipped reader's for the dense front", POOL, "Some((b, br.bit_pos(), false))", "Some((b, br.bit_pos(), until > bit))", READERS),
    ("tiny blocks for the lane", "joined.rs", "FULL: u64 = 1 << 16;", "FULL: u64 = 1;", READERS),
    ("room for any block's symbols", POOL, "self.scan.fitted = true;", "self.scan.fitted = false;", READERS),
    ("a buffer that grows to twice its size", "block.rs", "syms.bytes.reserve_exact(", "syms.bytes.reserve(", READERS),
    ("strips that grow to twice their size", "joined/dense.rs", ".reserve_exact(3 * (max_len", ".reserve(3 * (max_len", "dense_front_leaves_what_the_rank_front_leaves"),
]

if __name__ == "__main__":
    join.main()
