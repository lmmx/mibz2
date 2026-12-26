#!/usr/bin/env python3
"""Takes each repair out again, one at a time, in a copy, and runs the tests: each must fail in the test that is there for it, and in no other.
usage: mutants.py [NAME..]"""
import os, pathlib, re, shutil, subprocess, sys
here = pathlib.Path(__file__).resolve().parent; front = here.parent; root = front.parents[2]
out = root / "target/cfe-counterexamples"; copy = out / "copy/research/explorations/compressed-front-end"
FAULTS = {
    # name: (file, what stands there, what stood there, the tests that must fail)
    "skip-57": ("lanes/src/head.rs", "r.skip((two + 1).min(56));", "r.skip(two + 1);", {"lengths_that_fill_the_register"}),
    "stale": ("lanes/src/lib.rs", "                o.bytes.clear();\n                o.pos256.clear();\n", "", {"refused_after_a_sound_one", "every"}),
    "refill-a-bit-late": ("lanes/src/lanes.s", "64 + 17 ", "64 + 18 ", {"the_last_bit_of_the_register"}),
    "admission": ("kern/src/dense.rs", "            || !s.admits()\n", "", {"what_the_shipped_front_does_not_admit", "a_real_block_with_stand_ins", "every"}),
    "cells": ("tables/src/lib.rs", re.compile(r"const CELLS: usize = (4352 - SPARE|2294);\n    const ARRAYS"), "const CELLS: usize = 2293;\n    const ARRAYS", {"the_deepest_tables"}),
}
(out / "copy/target").mkdir(parents=True, exist_ok=True)
for name in ("cfe-shipped",):
    link = out / "copy/target" / name
    link.exists() or link.symlink_to(root / "target" / name)
link = out / "copy/corpora"; link.exists() or link.symlink_to(root / "corpora")
wrong = 0
for name in sys.argv[1:] or FAULTS:
    file, now, then, want = FAULTS[name]
    shutil.rmtree(copy, ignore_errors=True)
    for d in ("lanes", "tables", "kern", "counterexamples", "cfe", "sim"):
        shutil.copytree(front / d, copy / d)
    p = copy / file; s = p.read_text()
    s, n = now.subn(then, s) if isinstance(now, re.Pattern) else (s.replace(now, then), s.count(now))
    assert n == 1, (name, n)
    p.write_text(s)
    # (cargo goes by the files' times: what the last fault left built must not pass for this one's)
    for f in copy.rglob("*"):
        if f.is_file(): os.utime(f)
    r = subprocess.run(["nice", "cargo", "test", "--offline", "-j2", "--no-fail-fast"], cwd=copy / "counterexamples", env={**os.environ, "CARGO_TARGET_DIR": str(out / "build")}, capture_output=True, text=True)
    failed = set(re.findall(r"^test (\w+) \.\.\. FAILED", r.stdout, re.M)); ran = len(re.findall(r"^test \w+ \.\.\. ", r.stdout, re.M))
    named = {w for w in want if w != "every"}
    ok = ran > 0 and named <= failed and ("every" in want or failed == named)
    wrong += not ok
    print(f"{name:20s} {'caught' if ok else 'NOT AS EXPECTED'}: {ran} tests ran, failed: {', '.join(sorted(failed)) or 'none'}{'' if ran else r.stderr[-600:]}", flush=True)
sys.exit(wrong)
