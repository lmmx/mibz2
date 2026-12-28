#!/usr/bin/env python3
"""Faults planted one at a time in a copy of a tree of this directory's `make.py`; the unit tests must fail, or wait for ever, for each.

usage: faults.py TREE WORK [NUMBER..]    (number 0: none is planted, and all tests must pass)

A fault is a name, a file under src, and one or more (old, new). The first ones in the windows' front are those of `../windows/mutants.py`."""
import os
import pathlib
import re
import shutil
import subprocess
import sys

WINDOWS, ROWS, COUNT, LISTED, OPEN, RUNS, PLAN = ("runs/windows.rs", "runs/by_rows.rs", "open/count.rs", "rle/listed.rs", "open.rs", "runs.rs", "placed/contiguous.rs")
TESTS = ["windows::tests::", "by_rows::tests::", "count::tests::", "listed::tests::", "asked_tests::", "worker_tests::", "closed_pages::", "made_blocks::"]
FAULTS = [
    ("none", None),
    ("1 a first run longer than the block is written", WINDOWS, ("    if open as usize > b.max_len {\n        return None;\n    }\n", "")),
    ("2 the rows of long runs are not held to the bound", WINDOWS, ("(self.big <= self.max_len).then_some(())", "Some(())")),
    ("3 a run of any number of digits", WINDOWS, ("            if k > DIGITS {\n                return None;\n            }\n", "")),
    ("4 masks of the chunk before, behind the last chunk's end", WINDOWS, ("        some &= u64::MAX >> (64 - turns);\n", "")),
    ("5 a new front's records always one byte a neighbour", WINDOWS, ("r.injective = super::seq_is_injective(&b.seq_to_unseq, b.eob);", "r.injective = true;")),
    ("6 no room for the last store of records", WINDOWS, ("+ 2 + 2 * W + 32);", "+ 2 + 2 * W);")),
    ("7 forty-eight records behind a long run move on", WINDOWS, ("            for h in 0..4 {\n                _mm256_storeu_si256(\n                    next", "            for h in 0..3 {\n                _mm256_storeu_si256(\n                    next")),
    ("8 symbol 256 at a chunk's first place", WINDOWS, ("                if p >= n {\n", "                if p > n {\n")),
    ("9 marks of symbol 256 left over are nothing", WINDOWS, ("if !src.pos256.is_empty()\n        ||", "if false\n        ||")),
    ("10 a block's rows are held to its bound at its end alone", WINDOWS, ("        if work.rows(sum0) as usize > b.max_len {\n            return None;\n        }\n", "")),
    ("11 a block's rows are not held to its bound at its end", WINDOWS, ("    if n > b.max_len {\n        return None;\n    }\n", "")),
    ("12 the rows left over stay in the tile", ROWS, ("            _mm256_store_si256(from, none);\n", "")),
    ("13 a scan goes on past the block's end", LISTED, ("while i < stop && i + WINDOW + 4 <= n {", "while i < stop {")),
    ("14 a listed window one byte short", LISTED, ("((n - 4 - i) / WINDOW)", "((n - 3 - i) / WINDOW)")),
    ("15 a scanned window one byte short", LISTED, ("while i < stop && i + WINDOW + 4 <= n {", "while i < stop && i + WINDOW + 3 <= n {"), ("while i + WINDOW + 4 <= n {\n        let", "while i + WINDOW + 3 <= n {\n        let"), ("((n - 4 - i) / WINDOW)", "((n - 3 - i) / WINDOW)")),
    ("16 the first record is not counted", COUNT, ("    if n > 0 {\n        one(records[0]", "    if n > 0 && false {\n        one(records[0]")),
    ("17 thin rows at the cap are over it", COUNT, ("    if m > cap_m || strips > cap_strips {\n        return Some(false);", "    if m >= cap_m || strips > cap_strips {\n        return Some(false);")),
    ("18 the worker leaves a block that was not handled", PLAN, ("                    if !s.inverse.invert_asked(&asked, &mut buf.pre, k) || buf.pre.len() != n {", "                    if true || !s.inverse.invert_asked(&asked, &mut buf.pre, k) || buf.pre.len() != n {")),
    ("19 a last window of the batch with its long run at its last literal", WINDOWS, ("if i as usize >= BATCH {\n            (*to).long[(*to).longs] = (i - BATCH as u32, w);", "if i as usize >= BATCH + 1 {\n            (*to).long[(*to).longs] = (i - BATCH as u32, w);")),
    ("20 the first run's rows are not among the long ones", WINDOWS, ("        big: open as usize,", "        big: 0,")),
    ("21 a table asked for blocks whose records are not the front's", RUNS, ("                if by_rows::takes(runs.len(), n) {", "                if true {")),
    ("22 a block that the new front leaves is too long", RUNS, ("        front_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, r, k)\n    }\n}", "        if b.syms.bytes.len() >= windows::LEAST && b.max_len <= 900_000 { return Err(ErrorKind::BlockTooLong); }\n        front_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, r, k)\n    }\n}")),
    ("23 an odd half of 32 rows", ROWS, ("let whole = at.offset_from(tile) as usize & !(STEP - 1);", "let whole = at.offset_from(tile) as usize & !(STEP / 2 - 1);")),
    ("24 the first tile's carry", ROWS, ("let mut carry = _mm256_setzero_si256();", "let mut carry = _mm256_set1_epi32(1 << 8);")),
    ("25 records of the last window without its long run", WINDOWS, ("return self.in_pieces((*turn).out, end - W);", "return (*turn).out.add(W);")),
]


def main():
    tree, work = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
    only, copy, bad = set(map(int, sys.argv[3:])) or set(range(len(FAULTS))), work / "tree", 0
    env = {**os.environ, "CARGO_TARGET_DIR": str(work / "build")}
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(tree, copy, ignore=shutil.ignore_patterns("target"))
    run = ["cargo", "test", "--offline", "-j", "2", "--config", "profile.dev.opt-level=1", "--config", "profile.dev.debug=0", "--lib"]
    for number, (name, file, *changes) in enumerate(FAULTS):
        if number not in only:
            continue
        if file:
            p = copy / "src" / file
            sound = s = p.read_text()
            places = [s.count(old) for old, _ in changes]
            if any(n != 1 for n in places):
                print(f"{number:2} {name}: NOT PLANTED, places {places}", flush=True)
                bad += 1
                continue
            for old, new in changes:
                s = s.replace(old, new)
            p.write_text(s)
        # (built first, so that the limit is on the tests alone)
        b = subprocess.run(["nice", *run, "--no-run"], cwd=copy, env=env, capture_output=True, text=True)
        r = b if b.returncode else subprocess.run(["nice", "timeout", "-k", "5", os.environ.get("LIMIT","240"), *run, "--", *([] if os.environ.get("ALL") else TESTS), "--test-threads", "3"], cwd=copy, env=env,
                                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        ran = re.findall(r"^test \S+::(\w+) \.\.\.", r.stdout, re.M)
        failed = sorted(set(re.findall(r"^test \S+::(\w+) \.\.\. FAILED", r.stdout, re.M)))
        killed = "signal:" in r.stdout
        caught = r.returncode == 124 or failed or killed
        ok = r.returncode == 0 if not file else bool(caught) and not b.returncode
        bad += not ok
        said = "does not compile " + b.stderr[-400:] if b.returncode else "waits for ever" if r.returncode == 124 else f"killed; failed: {', '.join(failed)}" if killed else f"{len(ran)} ran, failed: {', '.join(failed) or 'none'}"
        print(f"{number:2} {name}: {'as wanted' if ok else 'NOT CAUGHT' if file else 'NOT AS WANTED'}: {said}", flush=True)
        if file:
            p.write_text(sound)
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
