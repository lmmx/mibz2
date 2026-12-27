#!/usr/bin/env python3
"""Puts faults into a copy of a joined source tree, one at a time, and asks that a test fails, or that the pool waits for ever where that is
what the fault does.

usage: faults.py TREE WORK [NUMBER..]    TREE: what `make.py` wrote; WORK: a directory for the copy and the builds
Built with checks on arithmetic, without which some faults do no harm. A fault whose place the kernels do not have (yet) is passed over."""
import os
import pathlib
import re
import shutil
import subprocess
import sys

POOL, CLAIM, FRONT = "placed/contiguous.rs", "placed/contiguous/claim.rs", "joined/front.rs"
WAITS = "waits"
# (name, file, text, its fault, the test that must fail)
FAULTS = [
    ("none", None, "", "", None),
    ("57 bits of 56", "joined/head.rs", "r.skip((two + 1).min(56))", "r.skip(two + 1)", "lengths_that_fill_the_register"),
    ("a refill from 18 bits on", "joined/lanes.s", "cmp     ebp, 64 + 17 ", "cmp     ebp, 64 + 18 ", "the_last_bit_of_the_register"),
    ("no admission", FRONT, "if !ranks::admits(b, k) {", "if ranks::admits(b, k) != ranks::admits(b, k) {", "what_is_not_admitted_is_left_alone"),
    ("a cell too few", "joined/layout.rs", "const CELLS: usize = 2294;", "const CELLS: usize = 2293;", "the_table_with_the_most_cells"),
    ("a refused block's symbols kept", FRONT, "                        pool.push(syms);\n",
     "                        drop(syms);\n                        pool.push(SymBuf {\n                            bytes: vec![1; 9],\n                            pos256: vec![],\n                        });\n"
     "                        pool.push(SymBuf::default());\n", "bad_headers_beside_sound_blocks"),
    ("no check of the input's end", FRONT, "if bit <= inside", "if bit <= u64::MAX.max(inside)", "a_block_ended_by_the_zeros_past_the_input_is_refused"),
    ("two lanes' blocks mixed up", FRONT, "let j = of[n];", "let j = live.len() - of[n];", "lanes_read_as_the_shipped_stage_one_and_two_at_a_time"),
    ("a limit too high", FRONT, "max_len: h.max_len,", "max_len: h.max_len + 1,", "lanes_read_as_the_shipped_stage_one_and_two_at_a_time"),
    ("the first block's level for both", POOL, "level: levels[i],\n        };", "level: levels[claim.first],\n        };", "mixed_levels_and_tiny_blocks_at_every_worker_count"),
    ("the rest of a claim dropped", POOL, "if i == claim.last || st.failed {", "if i == claim.last || i == claim.first || st.failed {", WAITS),
    ("a pair past the window", CLAIM, "self.ahead(front, i, held) < window && (", "self.ahead(front, i, held) < 4 * window && (",
     "pairs_go_over_a_tiny_block_and_stay_in_the_window"),
    ("blocks for others inside a claim", CLAIM, " && (self.full(i) || self.small(i))", "", "a_claim_ends_at_a_block_for_others"),
    ("the same, in a whole file", CLAIM, "(self.full(i) || self.small(i))", "(self.full(i) || self.small(i) || !self.lane[i])", "a_file_with_blocks_for_others_between_the_pairs"),
    ("tiny blocks never counted", CLAIM, "if held <= FREE {", "if held <= FREE.max(held) {", "the_window_counts_full_blocks_and_tiny_ones_among_themselves"),
    ("what tiny blocks hold not told", POOL, "st.held += buf.bytes();", "st.held += buf.bytes() & 0;", "tiny_blocks_that_wait_count_by_what_they_hold"),
    ("the same, not looked at", POOL, "let held = st.held / self.workers;", "let held = st.held & 0 / self.workers;", "tiny_blocks_that_wait_count_by_what_they_hold"),
    ("the same, told for ever", POOL, "st.held -= buf.bytes();", "st.held -= buf.bytes() & 0;", "tiny_blocks_that_wait_count_by_what_they_hold"),
    ("a tiny block in the largest room", POOL, "decoder.fit(&mut buf);", "let _ = Decoder::fit;", "tiny_blocks_that_wait_count_by_what_they_hold"),
    ("pairs to the end", CLAIM, "left <= 2 * workers", "left <= workers", "pairs_stop_when_a_pair_a_worker_is_left"),
    ("tiny blocks' buffers with the others", CLAIM, "self.before[i] == self.before[i + 1]", "self.before[i] > self.before[i + 1]",
     "the_window_counts_full_blocks_and_tiny_ones_among_themselves"),
    ("the header's bytes a bit off", "joined.rs", "bit.saturating_add(48 + 32 + 25)", "bit.saturating_add(48 + 32 + 24)", "a_block_of_all_bytes_is_known_by_its_header"),
]
# Not here: the second block of a pair given to the shipped reader though a lane has read it. The output is right and work is lost;
# only the counts say so (`run.py census`: as many `shipped stage: asked` as there are tiny blocks).


def main():
    tree, work = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
    only = set(map(int, sys.argv[3:])) or set(range(len(FAULTS)))
    env = {**os.environ, "CARGO_TARGET_DIR": str(work / "build")}
    copy, bad = work / "tree", 0
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(tree, copy, ignore=shutil.ignore_patterns("target"))
    for number, (name, file, old, new, test) in enumerate(FAULTS):
        if number not in only:
            continue
        if file:
            p = copy / "src" / file
            sound = p.read_text()
            if sound.count(old) != 1:
                print(f"{number:2} {name:38}passed over: {sound.count(old)} places", flush=True)
                continue
            p.write_text(sound.replace(old, new))
        run = ["cargo", "test", "--offline", "-j", "2", "--config", "profile.dev.opt-level=1", "--config", "profile.dev.debug=0", "--lib"]
        # (built first, so that the limit is on the tests alone: they take 5 s, and one that waits for ever is known sooner)
        subprocess.run(["nice", *run, "--no-run"], cwd=copy, env=env, capture_output=True)
        r = subprocess.run(["nice", "timeout", "-k", "5", "240", *run, "--", "joined::", "claim_tests::", "--test-threads", "2"], cwd=copy, env=env, stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT, text=True)
        ran = re.findall(r"^test \S+::(\w+) \.\.\.", r.stdout, re.M)
        failed = re.findall(r"^test \S+::(\w+) \.\.\. FAILED", r.stdout, re.M)
        if "signal:" in r.stdout and ran:
            # (the one that was running)
            failed.append(ran[-1])
        ok = r.returncode == 0 if test is None else r.returncode == 124 if test == WAITS else test in failed
        bad += not ok
        said = "waits for ever" if r.returncode == 124 else f"{len(ran)} ran, failed: {', '.join(failed) or 'none'}"
        print(f"{number:2} {name:38}{'as wanted' if ok else 'NOT AS WANTED'}: {said}", "" if ran else r.stdout[-600:], flush=True)
        if file:
            p.write_text(sound)
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
