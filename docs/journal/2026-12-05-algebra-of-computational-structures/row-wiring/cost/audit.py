"""Print per-block source-level wiring counts. Run with Python 3.12+, rustc 1.99.1.

    python3 path/to/cost/audit.py recovered_blocks > observed.tsv

Set RUSTC to an absolute compiler path if needed. No cargo dependencies or clock.
"""

import csv
import io
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile


PIN = "1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b"
HERE = Path(__file__).resolve().parent
REPO = Path(
    subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
)

# Observe actual visits to the two band-index expressions in the pinned unqueued loop.
INSERTIONS = [
    ("let mut stream = starts(thin);", "let (mut intersections, mut previous) = (0u32, 0u32);"),
    ("let ci = cursors[a];", "intersections += 1; previous += u32::from(ci != 0);"),
    (
        "stream[a] = end;\n            });",
        'println!("{}\\t{}\\t{}\\t{}\\t{}", m, records.len(), self.bands.len(), intersections, previous);',
    ),
    (
        "let res = self.construct_capped::<INDUCE, QUEUE>(records, n, p, limit, cap, out);",
        """
        if let Some((ref stats, mark, bits)) = res {
            assert!(INDUCE && QUEUE);
            assert!(self.predecessor.is_none() && self.extra.is_empty());
            assert!(lanes::fits(false, self.lens.len(), stats.retained as u32, bits));
            let mut alternate = Kernel::default();
            let (other, other_mark, other_bits) = alternate
                .construct_capped::<true, false>(records, n, p, limit, cap, &mut Vec::new())
                .expect("unqueued admission differs");
            assert_eq!((stats.retained, stats.bands, mark, bits),
                       (other.retained, other.bands, other_mark, other_bits));
            assert_eq!(&self.edges[..stats.retained], &alternate.edges[..stats.retained]);
            assert_eq!((&self.lens, &self.spelling, &self.inline16),
                       (&alternate.lens, &alternate.spelling, &alternate.inline16));
            check_routing(self, records, n as usize, p, limit, stats.retained, bits);
        }""",
    ),
]


def build(tmp):
    raw = subprocess.check_output(["git", "-C", str(REPO), "archive", PIN, "src"])
    with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
        archive.extractall(tmp, filter="data")
    path = tmp / "src/open.rs"
    source = path.read_text()
    for anchor, addition in INSERTIONS:
        assert source.count(anchor) == 1, anchor
        source = source.replace(anchor, anchor + "\n" + addition)
    path.write_text(source + "\n" + (HERE / "check.rs").read_text())
    rust = os.environ.get("RUSTC", "rustc")
    subprocess.run(
        [
            rust,
            "--edition=2021",
            "-O",
            "--crate-type=rlib",
            "--crate-name=mibz2",
            "src/lib.rs",
            "-o",
            "libmibz2.rlib",
        ],
        cwd=tmp,
        check=True,
    )
    subprocess.run(
        [
            rust,
            "--edition=2021",
            "-O",
            HERE / "driver.rs",
            "--extern",
            "mibz2=libmibz2.rlib",
            "-o",
            "cost",
        ],
        cwd=tmp,
        check=True,
    )


def main():
    columns = Path(sys.argv[1]).resolve()
    with (HERE.parent.parent / "return-word-routing/open-word-counts.tsv").open() as f:
        expected = {r["block"]: int(r["m"]) for r in csv.DictReader(f, delimiter="\t")}
    with tempfile.TemporaryDirectory() as scratch:
        tmp = Path(scratch)
        build(tmp)
        print("block\tm\trecords\tbands\tintersections\tprevious_band_ends")
        blocks = sorted(columns.glob("*.coded"))
        assert len(blocks) == 431
        for coded in blocks:
            row = subprocess.check_output([tmp / "cost", coded], text=True).strip()
            if row:
                assert int(row.split("\t")[0]) == expected.pop(coded.stem)
                print(coded.stem, row, sep="\t")
        assert not expected


if __name__ == "__main__":
    main()
