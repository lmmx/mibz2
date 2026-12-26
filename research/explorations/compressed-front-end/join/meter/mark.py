"""A copy of a decoder's source with the meter's marks in it. The arm itself is only read.

usage: mark.py SOURCE DIRECTORY [STAGES.tsv]

`stages.tsv` lists the functions that are a worker's stages in every arm. STAGES.tsv, for an arm with new ones,
has the same first three columns. A comment line `// stage: NAME` right above a function in the source does the same.
Every edit is asserted, and what was marked is printed.
"""
import pathlib
import re
import shutil
import sys

here = pathlib.Path(__file__).resolve().parent
src, out = map(pathlib.Path, sys.argv[1:3])
NAMES = ["none", "huffman", "front", "constructor", "wiring", "edit", "walk", "finish", "pool", "inverse"]
assert src.resolve() != out.resolve()
if out.exists():
    shutil.rmtree(out)
shutil.copytree(src, out, ignore=shutil.ignore_patterns("target", ".git"))


def body(s, at):
    """Just past the brace that opens the body of the function whose name ends at `at`"""
    depth = 0
    while True:
        c = s[at]
        depth += (c in "([") - (c in ")]")
        assert not (c == ";" and depth == 0), "a function with no body"
        at += 1
        if c == "{" and depth == 0:
            return at


def guard(path, places, stage, name):
    s = path.read_text()
    for at in sorted(places, reverse=True):
        s = s[:at] + f"\n        let _meter = crate::meter::stage({NAMES.index(stage)});" + s[at:]
    path.write_text(s)
    print(f"{stage}\t{path.relative_to(out)}\t{name}\t{len(places)}")


rows = [(r, True) for r in (here / "stages.tsv").read_text().splitlines()]
if len(sys.argv) > 3:
    rows += [(r, False) for r in pathlib.Path(sys.argv[3]).read_text().splitlines()]
for row, common in rows:
    if not row.strip() or row.startswith("#"):
        continue
    c = row.split("\t")
    stage, file, name = c[:3]
    path = out / file
    many, lack = (int(c[3]), c[4] == "yes") if common else (None, False)
    s = path.read_text() if path.exists() else ""
    at = [body(s, m.end()) for m in re.finditer(rf"\bfn {name}\b(?=\s*[<(])", s)]
    if not at and lack:
        print(f"{stage}\t{file}\t{name}\tnot in this arm")
        continue
    assert at and (many is None or len(at) == many), f"{file}: {len(at)} functions {name}, not {many}"
    guard(path, at, stage, name)
for path in sorted((out / "src").rglob("*.rs")):
    while m := re.search(r"^[ \t]*// stage: (\w+)[^\n]*\n(?:[ \t]*(?:#\[|//)[^\n]*\n)*[^\n{;]*\bfn (\w+)", path.read_text(), re.M):
        s = path.read_text()
        path.write_text(s[: m.start()] + s[m.start():].replace("// stage: ", "// stage of the meter: ", 1))
        s = path.read_text()
        guard(path, [body(s, re.compile(rf"\bfn {m[2]}\b").search(s, m.start()).end())], m[1], m[2])

# where one worker holds nothing, the count may begin and end
p = out / "src/placed/contiguous.rs"
s = p.read_text()
old = "let mut st = self.state.lock().unwrap();\n"
at = s.index("fn take(&self")
end = s.index("\n    }\n", at)
assert s[at:end].count(old) == 1, "Pool::take locks once"
at = s.index(old, at) + len(old)
s = s[:at] + "        crate::meter::at(st.next, st.front, &mut st.failed);\n" + s[at:]
p.write_text(s + (here / "rust/drive.rs").read_text())
shutil.copy(here / "rust/meter.rs", out / "src/meter.rs")
lib = out / "src/lib.rs"
s = lib.read_text()
assert "mod meter" not in s
lib.write_text(s + "\n#[doc(hidden)]\npub mod meter;\n")
shutil.copy(here / "rust/meter_run.rs", out / "examples/meter_run.rs")
c = out / "Cargo.toml"
s = c.read_text()
if "[workspace]" not in s:
    c.write_text(s + "\n[workspace]\n")
