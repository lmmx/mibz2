"""usage: mutants.py [WORD] : do the checks notice a broken builder? Each change below (those with WORD in their names) is made alone in a
copy of this crate under `target/cfe-tables/mutant`, built with the feature `guard`; `check`, then `seams`, then `mem` under Valgrind are run
until one refuses it. Prints which did and what it said."""
import os
import pathlib
import re
import shutil
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
target = (here / "../../../../target").resolve()
copy = target / "cfe-tables/mutant"
CHANGES = [
    ("a count of two vectors taken from one", "let n = u32::from(*counts.add(31 - l)) + u32::from(*counts.add(63 - l));", "let n = 2 * u32::from(*counts.add(31 - l));"),
    ("over-subscribed sets taken as they are", "if code > 1 << LONGEST {", "if code > 2 << LONGEST {"),
    ("lost codes keep their lengths", ".fill(31);\n    odd", ".fill(places as u16 & 0);\n    odd"),
    ("a lost end symbol stays", "o.place >= places as usize", "o.place > places as usize"),
    ("the cut set's limits written out", "whole = (was.at.as_ptr(), was.past.as_ptr(), was.keys.as_ptr());", "let _ = was;"),
    ("the places from above start one low", "at.as_ptr().add(1), hi", "at.as_ptr(), hi"),
    ("256 placed as if never beside the end symbol", "let back = u32::from(l as u32 == end.len);", "let back = 0 * u32::from(l as u32 == end.len);"),
    ("no strike at the third symbols", "strike(to, bits, &odd);\n                }\n                halve::<false>", "}\n                halve::<false>"),
    ("no strike at the second symbols", "strike(to, bits, &odd);\n            }\n            halve::<true>", "}\n            halve::<true>"),
    ("too long entries kept in the narrow levels", "_mm256_blendv_epi8(y, x, over)", "y"),
    ("a level's threshold one too high", "a[i] = 3 + i.ilog2();", "a[i] = 4 + i.ilog2();"),
    ("spans of 16 to 64 written as 16", "put(p, span, k, N);", "put(p, span, k, 16);"),
    ("the last pointer block missing", "if k >= r {", "if k + 8 >= r {"),
    ("two shorter codes under a pointer at most", "while i < stop {", "while i < stop && false {"),
    ("no fill of the cells without a code", "if o < used {", "if o + 1 < used {"),
    ("cells past the room", "if next > L::CELLS {", "if next > L::CELLS + 64 {"),
    ("one entry fewer than there is room for", "r = w + ((L::CELLS - used) >> d);", "r = w + ((L::CELLS - used - 1) >> d);"),
    ("cells written further than `SPARE`", "for v in 0..3 {", "for v in 0..5 {"),
    ("no zeros where there are no thirds", "zeros(third, third.add(2 << (10 - 2 * min)));", ""),
    ("nothing written where a group of four reads past the short codes", "while i < at[11] as usize + 4 {", "while i < at[11] as usize {"),
    ("the order written a vector too far", "for i in 0..alpha.div_ceil(16) {", "for i in 0..alpha.div_ceil(16) + 1 {"),
    ("lengths past the alphabet not cleared", "x = _mm256_and_si256(x, _mm256_loadu_si256(MASK", "let _ = _mm256_and_si256(x, _mm256_loadu_si256(MASK"),
    # what only `mem` can see, and what it must see by itself
    ("mem alone: a byte read past the lengths", "let (mut a, mut b) = (zero, zero);", "let (mut a, mut b) = (zero, zero);\n    std::ptr::read_volatile(len.add(288));"),
    ("mem alone: an entry that depends on what the scratch held", "zeros(third, third.add(2 << (10 - 2 * min)));", ""),
]
shutil.rmtree(copy, ignore_errors=True)
shutil.copytree(here, copy, ignore=shutil.ignore_patterns("with-lanes", "inplace"))
c = copy / "Cargo.toml"
c.write_text(re.sub(r'path = "([^"]+)"', lambda m: f'path = "{(here / m[1]).resolve()}"', c.read_text()))
env = {**os.environ, "CARGO_TARGET_DIR": str(target / "cfe-tables/build-mutant")}
text = (here / "src/fast.rs").read_text()
missed = 0
for name, a, b in CHANGES:
    assert text.count(a) == 1, (name, text.count(a))
bins = target / "cfe-tables/build-mutant/release"
random = ["over 20000", "exact 20000", "cells 20000"]
CHECKS = [[bins / "check", "20000", here / "../../../../corpora/wikidata.bz2"]] + [[bins / "seams", *s.split()] for s in random]
CHECKS += [["valgrind", "-q", "--error-exitcode=3", "--redzone-size=4096", bins / "mem", *s.split()] for s in ("random 1000", "over 300", "full 300")]
only = sys.argv[1] if len(sys.argv) > 1 else ""
for name, a, b in [("nothing", "", "")] + [c for c in CHANGES if only in c[0]]:
    (copy / "src/fast.rs").write_text(text.replace(a, b) if a else text)
    r = subprocess.run(["cargo", "build", "--release", "-j", "2", "--offline", "--features", "guard", "--bin", "check", "--bin", "seams", "--bin", "mem"], cwd=copy, env=env, capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    said = ""
    for c in CHECKS[len(random) + 1 :] if name.startswith("mem alone") else CHECKS:
        r = subprocess.run(c, capture_output=True, text=True)
        out = (r.stderr + r.stdout).split("\n")
        # `mem` says itself what came out undefined
        bad = [l for l in out if l and "panicked" not in l] or [f"ended by {r.returncode}"] if r.returncode else [l for l in out if l.startswith("undefined")]
        if bad:
            said = f"{' '.join(str(x).split('/')[-1] for x in c if not str(x).startswith('-') and x != 'valgrind')}: {bad[0]}"
            break
    print(f"{name}: {'refused by ' + said[:130] if said else 'passes'}", flush=True)
    missed += (said == "") != (name == "nothing")
print(f"{missed} surprises")
