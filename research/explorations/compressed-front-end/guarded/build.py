"""Lay out the registered successor or the loop-off pricing control."""
import argparse
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / "fused"))
import make as v5

V5 = "1fa05e2817363c95c18f0465746ad3aba2d80108b21f7623bd1e0e2473d86f7c"


def build(tree, alone):
    v5.make(tree)
    if v5.join.identity(tree) != V5:
        raise SystemExit("unexpected V5 tree")
    v5.join.apply(HERE / "guards.patch", tree)
    if alone:
        path = tree / "src/joined/front.rs"
        condition = "let rows = if job.until.saturating_sub(job.bit) >= FULL"
        text = v5.join.Text(path.name, path.read_text())
        text.put(condition, condition.replace("if ", "if false && "))
        path.write_text(text.s)
        subprocess.run(["rustfmt", "--edition", "2021", path], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=pathlib.Path)
    parser.add_argument("--alone", action="store_true")
    args = parser.parse_args()
    if args.destination.exists():
        parser.error("use a new directory")
    with tempfile.TemporaryDirectory() as tmp:
        tree = pathlib.Path(tmp) / "tree"
        build(tree, args.alone)
        v5.join.place(tree, args.destination)
        print(args.destination, v5.join.identity(args.destination))
