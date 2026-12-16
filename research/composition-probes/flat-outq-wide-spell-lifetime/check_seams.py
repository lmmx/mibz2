"""Recheck the exact projection tests against the staged CRC, RLE and orbit routines."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

from direct import DEST, HERE


def section(text, start, end="\n}"):
    a = text.index(start)
    return text[a:text.index(end, a) + len(end)]


def check(project):
    src = DEST / "project/src"
    staged = (src / "open/commit/project.rs").read_text()
    assert staged.partition("#[cfg(test)]")[0] == project.read_text().partition("#[cfg(test)]")[0]
    lib = (src / "lib.rs").read_text()
    opened = (src / "open.rs").read_text()
    tour = (src / "open/out_tail_tour.rs").read_text()
    prelude = section(lib, "#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub struct Kernels")
    prelude += "\n" + section(lib, "impl Kernels {")
    prelude += "\n#[derive(Debug, Clone, PartialEq, Eq)]\n" + section(lib, "pub enum ErrorKind {")
    with tempfile.TemporaryDirectory(dir=DEST) as tmp:
        root = Path(tmp)
        (root / "open/commit").mkdir(parents=True)
        for name in ("rle.rs", "crc.rs", "open/commit.rs"):
            shutil.copy2(src / name, root / name)
        shutil.copy2(project, root / "open/commit/project.rs")
        (root / "lib.rs").write_text(prelude + "\nmod open;\nmod crc;\nmod rle;\n")
        (root / "open.rs").write_text(
            section(opened, "fn repeat(n: usize, out: &mut Vec<u8>) {") +
            "\nmod commit;\nmod out_tail_tour {\n" +
            section(tour, "pub(super) fn finish(d: usize, n: usize, out: &mut Vec<u8>) -> bool {") +
            "\n}\n")
        subprocess.run(["rustc", "--edition=2021", "--test", "-Adead_code",
                        "-Copt-level=1", "-Ccodegen-units=2", "lib.rs", "-o", "check"],
                       cwd=root, check=True)
        subprocess.run([root / "check", "open::commit::project::", "--test-threads", "1"],
                       cwd=root, check=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--project", type=Path, default=HERE / "project.rs")
    if not __debug__:
        p.error("Enable assertions")
    check(p.parse_args().project)
