"""Observe unmodified capture decisions in an isolated archive. Run at repository root."""

import bz2
import hashlib
import pathlib
import subprocess
import tempfile

BASE = "b48edda38aa1e0ad51d221862831153ac2708dcf"
HERE = pathlib.Path(__file__).resolve().parent
DATA = pathlib.Path("corpora/wikidata.bz2").resolve()
SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"

DRIVER = """
use mibz2::stream::{Event, Scanner, SliceSource};
fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut sc = Scanner::new(SliceSource(&data));
    while let Event::Block{index, symbols, ..} = sc.next(vec![]).unwrap() {
        println!("block {index} {}", symbols.crc);
    }
    std::fs::write("out", mibz2::observe(&data)).unwrap();
}
"""


def insert(text, anchor, suffix):
    assert text.count(anchor) == 1
    return text.replace(anchor, anchor + suffix)


def build(scratch):
    archive = subprocess.check_output(
        ["git", "archive", BASE, "Cargo.toml", "Cargo.lock", "src", "examples", "benches", "tests", "README.md"]
    )
    subprocess.run(["tar", "xf", "-"], input=archive, cwd=scratch, check=True)
    src = scratch / "src"
    (src / "main.rs").write_text(DRIVER)
    with (src / "lib.rs").open("a") as f:
        f.write("""
pub fn observe(data: &[u8]) -> Vec<u8> {
    placed::contiguous::budget::attempt_budget(data, 4, placed::contiguous::MAX_OUTPUT)
        .expect("direct").0
}
""")
    prog = src / "open/out_tail_tour/program.rs"
    code = insert(prog.read_text(), "pub(crate) struct Program {", "\n undo: Vec<usize>,")
    # edited_length appends one new code per affected row in revert order.
    code = insert(
        code,
        "self.len = end;",
        """
        self.undo = o.rle_meta.revert.iter().map(|&(_, e)| (e >> bits) as usize).collect();
        assert_eq!(self.widths.len(), codes + self.undo.len());
        """,
    )
    code = code.replace(
        "(d == self.len).then_some(!sum)",
        "self.observe(scratch, dst, k, !sum); (d == self.len).then_some(!sum)",
        1,
    )
    prog.write_text(code + "\n" + (HERE / "observe.rs").read_text())
    return subprocess.check_output(
        ["cargo", "run", "--release", "--locked", "--bin", "mibz2", "--", DATA],
        cwd=scratch,
        text=True,
    )


def main():
    raw = DATA.read_bytes()
    assert hashlib.sha256(raw).hexdigest() == SHA
    pathlib.Path("target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        scratch = pathlib.Path(tmp)
        lines = build(scratch).splitlines()
        assert (scratch / "out").read_bytes() == bz2.decompress(raw)
    index = {}
    rows = []
    for line in lines:
        kind, left, right = line.split(maxsplit=2)
        if kind == "block":
            index.setdefault(int(right), []).append(int(left))
        else:
            assert kind == "pair" and len(index[int(left)]) == 1
            rows.append(dict(block=index[int(left)][0], crc=int(left), **{
                key: int(value) for key, value in (kv.split("=") for kv in right.split())
            }))
    assert len({row["block"] for row in rows}) == len(rows) == 233
    fields = ["block", "crc"] + sorted(set().union(*rows) - {"block", "crc"})
    print("\t".join(fields))
    for row in sorted(rows, key=lambda r: r["block"]):
        print("\t".join(str(row.get(key, 0)) for key in fields))


if __name__ == "__main__":
    main()
