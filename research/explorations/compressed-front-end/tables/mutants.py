"""usage: mutants.py : does `check` notice a broken builder? Each change below is made alone in a copy of this crate under
`target/cfe-tables/mutant`, which `check` (built with the feature `guard`) must then refuse. Prints what it said."""
import os
import pathlib
import re
import shutil
import subprocess

here = pathlib.Path(__file__).resolve().parent
target = (here / "../../../../target").resolve()
copy = target / "cfe-tables/mutant"
CHANGES = [
    ("a count of two vectors taken from one", "let n = u32::from(*counts.add(31 - l)) + u32::from(*counts.add(63 - l));", "let n = 2 * u32::from(*counts.add(31 - l));"),
    ("over-subscribed sets let through", "|| code > 1 << LONGEST", ""),
    ("the places from above start one low", "at.as_ptr().add(1), hi", "at.as_ptr(), hi"),
    ("256 placed as if never beside the end symbol", "let back = u32::from(l as u32 == end.len);", "let back = 0 * u32::from(l as u32 == end.len);"),
    ("no strike at the third symbols", "strike(to, bits, &odd);\n                }\n                halve::<false>", "}\n                halve::<false>"),
    ("no strike at the second symbols", "strike(to, bits, &odd);\n                }\n                halve::<true>", "}\n                halve::<true>"),
    ("too long entries kept in the narrow levels", "_mm256_blendv_epi8(y, x, over)", "y"),
    ("a level's threshold one too high", "a[i] = 3 + i.ilog2();", "a[i] = 4 + i.ilog2();"),
    ("spans of 16 to 64 written as 16", "put(p, span, k, N);", "put(p, span, k, 16);"),
    ("the last pointer block missing", "if k >= r {", "if k + 8 >= r {"),
    ("two shorter codes under a pointer at most", "while i < stop {", "while i < stop && false {"),
    ("no fill of the cells without a code", "if o < used {", "if o + 1 < used {"),
    ("cells past the room", "if next > L::CELLS {", "if next > L::CELLS + 64 {"),
    ("cells written further than `SPARE`", "for v in 0..3 {", "for v in 0..5 {"),
    ("lengths past the alphabet not cleared", "x = _mm256_and_si256(x, _mm256_loadu_si256(MASK", "let _ = _mm256_and_si256(x, _mm256_loadu_si256(MASK"),
]
shutil.rmtree(copy, ignore_errors=True)
shutil.copytree(here, copy, ignore=shutil.ignore_patterns("with-lanes", "inplace"))
c = copy / "Cargo.toml"
c.write_text(re.sub(r'path = "([^"]+)"', lambda m: f'path = "{(here / m[1]).resolve()}"', c.read_text()))
env = {**os.environ, "CARGO_TARGET_DIR": str(target / "cfe-tables/build-mutant")}
text = (here / "src/fast.rs").read_text()
missed = 0
for name, a, b in [("nothing", "", "")] + CHANGES:
    assert a == "" or text.count(a) == 1, (name, text.count(a))
    (copy / "src/fast.rs").write_text(text.replace(a, b) if a else text)
    r = subprocess.run(["cargo", "build", "--release", "-j", "2", "--offline", "--features", "guard", "--bin", "check"], cwd=copy, env=env, capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    r = subprocess.run([target / "cfe-tables/build-mutant/release/check", "20000", here / "../../../../corpora/wikidata.bz2"], capture_output=True, text=True)
    said = next((l for l in (r.stderr + r.stdout).split("\n") if l and "panicked" not in l), "")
    print(f"{name}: {'passes' if r.returncode == 0 else 'refused, ' + said[:110]}", flush=True)
    missed += (r.returncode == 0) != (name == "nothing")
print(f"{missed} surprises")
