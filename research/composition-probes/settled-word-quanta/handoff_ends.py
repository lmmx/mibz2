"""F20. Distinguish full pages at segment ends, leaving every old trace byte intact."""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess as sp

import latest
from handoff_emit import ANCHORS
from lab import FLAGS, HOME, RAW, WIKI, build, digest, edit, run


def setup(src):
    latest.observe(src)
    program = src / "src/open/out_tail_tour/program.rs"
    edit(
        program,
        "let mut w = std::io::BufWriter::new(std::fs::File::create(file).unwrap());",
        """let mut segment_ends = Vec::new();
        let mut w = std::io::BufWriter::new(std::fs::File::create(&file).unwrap());""",
    )
    edit(
        program,
        "                word(words);",
        """                word(words);
                segment_ends.push(u8::from(p == last));""",
    )
    edit(
        program,
        "        w.flush().unwrap();",
        f"""        w.flush().unwrap();
        assert_eq!(segment_ends.len(), pages);
        assert_eq!(segment_ends.iter().filter(|&&b| b == 1).count(), {ANCHORS});
        std::fs::write(file.with_extension("ends"), segment_ends).unwrap();""",
    )


def capture(layouts, existing=False):
    src = HOME / "census-segments"
    if not existing:
        setup(src)
    old = None
    stream = HOME / "wikidata.bz2"
    raw = HOME / "wikidata.raw"
    assert (digest(stream), digest(raw)) == (WIKI, RAW)
    for layout in layouts:
        exe = (
            src / f"target-{layout}/release/examples/sq_census"
            if existing
            else build(src, "sq_census", layout)
        )
        folder = HOME / f"segments-{layout}"
        folder.mkdir(exist_ok=True)
        msg = run(exe, stream, raw, folder, stdout=sp.PIPE).stdout.decode().strip()
        result = latest.compare(folder, HOME / f"trace-wikidata-{layout}")
        ref = HOME / f"current-wikidata-{layout}"
        assert result["extended"] == digest(ref / "rows.tsv")
        files = sorted(folder.glob("*.ends"))
        assert len(files) == result["programs"]
        assert {f.stem for f in files} == {f.stem for f in folder.glob("*.bin")}
        data = {p.name: p.read_bytes() for p in files}
        assert all(set(b) <= {0, 1} and sum(b) == ANCHORS and b[-1] for b in data.values())
        assert old is None or data == old
        old = data
        h = hashlib.sha256()
        for b in data.values():
            h.update(hashlib.sha256(b).digest())
        print(
            json.dumps(
                dict(
                    rev=latest.NOW,
                    layout=layout,
                    sha=digest(exe),
                    summary=msg,
                    boundaries=h.hexdigest(),
                    **result,
                )
            ),
            flush=True,
        )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--existing", action="store_true")
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    args = p.parse_args()
    capture(args.layout, args.existing)
