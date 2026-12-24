"""Instrument the pinned first pass, endpoint joins, and wiring in a temporary build.

Usage: python3 collect.py BLOCKS_DIR OUTPUT_DIR
Requires git, tar and rustc on PATH (or set RUSTC). Produce a fresh directory.
"""

import csv
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

BASE = "1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b"
HERE = Path(__file__).resolve().parent


def insert(path, line, addition):
    text = path.read_text()
    if text.count(line) != 1:
        raise ValueError(f"expected one instrumentation site in {path}: {line}")
    path.write_text(text.replace(line, line + "\n" + addition))


def main(blocks, output):
    repo = subprocess.check_output(
        ["git", "rev-parse", "--show-toplevel"], cwd=HERE, text=True
    ).strip()
    blocks, output = blocks.resolve(), output.resolve()
    if output.exists():
        raise ValueError("choose a fresh inventory output directory")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        archive = work / "source.tar"
        subprocess.run(["git", "archive", "-o", archive, BASE, "src"], cwd=repo, check=True)
        subprocess.run(["tar", "xf", archive], cwd=work, check=True)
        open_rs = work / "src/open.rs"
        end_rs = work / "src/open/endpoint.rs"
        shutil.copyfile(HERE / "producer.rs", work / "src/open/producer.rs")
        with open_rs.open("a") as f:
            f.write("\npub(crate) mod producer;\n")
        with (work / "src/lib.rs").open("a") as f:
            f.write("\nfn main() { open::producer::run(); }\n")
        insert(
            open_rs, "            let f = &mut self.f;", "            producer::retain(f.m, w, c);"
        )
        insert(
            end_rs,
            "        self.a[self.top..self.top + RULE].copy_from_slice(&rule);",
            "        super::producer::join(id, left, right, len);",
        )
        insert(
            end_rs,
            "        stats.rules = (e.top - e.base) / RULE;",
            "        super::producer::check_rules(&e.a[e.base..e.top]);",
        )
        insert(
            open_rs,
            "            queue.wire(&mut edges[dst..dst + span], pack);",
            "            producer::band(dst, span, bcode, a as u8);",
        )
        marker = "        (stats, mark, bits)\n    }"
        source = open_rs.read_text()
        if source.count(marker) != 1:
            raise ValueError("cannot find finish_with return")
        open_rs.write_text(
            source.replace(
                marker,
                "        assert!(INDUCE && QUEUE && !xor && !wide);\n"
                "        producer::finish(m, &self.lens, &self.inline16, &self.spelling);\n"
                + marker,
            )
        )
        binary = work / "collect"
        subprocess.run(
            [
                os.environ.get("RUSTC", "rustc"),
                "--edition=2021",
                "-O",
                "--crate-name",
                "mibz2",
                "src/lib.rs",
                "-o",
                binary,
            ],
            cwd=work,
            check=True,
        )
        # A failure leaves the requested output path unused. Check fresh production
        # admission against the frozen ledger before publishing the inventory.
        with (HERE.parent / "return-word-routing/open-word-counts.tsv").open() as f:
            admitted = {row["block"] for row in csv.DictReader(f, delimiter="\t")}
        with tempfile.TemporaryDirectory(dir=output.parent) as staging:
            inventory = Path(staging) / "inventory"
            subprocess.run([binary, blocks, inventory], check=True)
            for ext in ("words", "counts", "rules"):
                if {p.stem for p in inventory.glob(f"*.{ext}")} != admitted:
                    raise ValueError(f"production admission differs for *.{ext}")
            inventory.rename(output)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*map(Path, sys.argv[1:]))
