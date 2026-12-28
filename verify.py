"""Use --rust for real Rust selection and --source PATH for a pinned checkout."""
import argparse
import hashlib
from itertools import product
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from ground import ROOT, Table, backwards, film, require


def cases():
    for size in range(1, 7):
        for column in product((0, 1), repeat=size):
            for p in range(size):
                for limit in [0, 1, 2, 16]:
                    yield Table(bytes(column), p, limit)
    for name in ("mini", "loop"):
        t = film(name)
        yield t
        yield Table(t.last, t.primary, 16)


def check(source=None, rust=False):
    for line in (ROOT / "evidence/SHA256SUMS").read_text().splitlines():
        digest, path = line.split()
        require(hashlib.sha256((ROOT / path).read_bytes()).hexdigest() == digest, path)
    if source:
        src = (source / "src/open.rs").read_bytes().splitlines(keepends=True)
        require(b"".join(src[131:180]) == (ROOT / "evidence/selection.rs").read_bytes(),
                "selection source drift")
        require(b"pub(crate) const LIMIT: u32 = 16;\n" in src, "threshold drift")
        for name in ("mini.json", "loop.json"):
            require((source / "research/explainer-film/fixtures" / name).read_bytes()
                    == (ROOT / "evidence" / name).read_bytes(), "fixture drift")
    inputs = list(cases())
    if rust:
        with TemporaryDirectory() as tmp:
            exe = Path(tmp) / "selection"
            subprocess.run(["rustc", "--edition=2021", ROOT / "evidence/run.rs", "-o", exe],
                           check=True)
            lines = "".join(" ".join(map(str, (t.primary, t.limit, *t.last))) + "\n"
                            for t in inputs)
            out = subprocess.run([exe], input=lines, text=True, capture_output=True, check=True)
            for t, line in zip(inputs, out.stdout.splitlines(), strict=True):
                require(sorted(t.keep) == list(map(int, line.split())), f"Rust selection {t}")
    count = 0
    for t in inputs:
        require(backwards(t) == {x: t.entry(x) for x in t.keep}, f"LF/psi disagreement {t}")
        count += len(t.keep)
    print(f"{len(inputs)} cases, {count} retained arrows, Rust selection {rust}, source {bool(source)}")
    for t in inputs[-4:]:
        print(f"n={len(t.last)} limit={t.limit} entries={len(t.keep)} primary={t.entry(t.primary)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--rust", action="store_true")
    parser.add_argument("--source", type=Path)
    check(**vars(parser.parse_args()))
