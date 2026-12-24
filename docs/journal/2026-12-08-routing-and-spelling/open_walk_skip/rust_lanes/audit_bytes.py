#!/usr/bin/env python3
"""Byte and per-block CRC audit in separate binaries after pinned_screen.py."""

import argparse
from collections import Counter
import csv
import struct
from hashlib import sha256
import os
from pathlib import Path
import subprocess as sp
import sys

from pinned_screen import driver, fold, here, widths, windows, version


def check_scope(path):
    # Match decoded sizes with decoded sizes, never with the BWT length.
    with (here.parent / "anchor_exposure.csv").open() as f:
        ref = Counter(
            (int(r["decoded"]), int(r["crc"]))
            for r in csv.DictReader(f)
            if r["k"] == "4" and r["anchors"] == "16"
        )
    seen = Counter()
    with path.open("rb") as f:
        while header := f.read(12):
            n, crc = struct.unpack("<QI", header)
            seen[n, crc] += 1
            f.seek(n, 1)
        assert f.tell() == path.stat().st_size
    extra = seen - ref
    assert not ref - seen and sum(ref.values()) == 233 and sum(extra.values()) == 198
    assert sum(n * a for (n, _), a in extra.items()) == 8892


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("windows", type=Path)
    p.add_argument("out", type=Path, help="scratch directory containing build4, build8, build16")
    args = p.parse_args()
    dest = args.out.resolve()
    files = windows(args.windows)
    for name in ("FORCED", "CARGO_TARGET_DIR", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
        os.environ.pop(name, None)
    body = driver.read_text()
    # Keep the profiled driver untouched. Make block boundaries part of equality.
    for before, extra in (
        (
            "    let t = std::time::Instant::now();",
            """
    use std::io::Write;
    let mut sink = std::io::BufWriter::new(std::io::stdout().lock());""",
        ),
        (
            '            let crc = decode_block(b, k, &mut s, &mut out).expect("decode");',
            """
            assert_eq!(crc, b.crc);
            sink.write_all(&(out.len() as u64).to_le_bytes()).unwrap();
            sink.write_all(&crc.to_le_bytes()).unwrap();
            sink.write_all(&out).unwrap();""",
        ),
    ):
        assert body.count(before) == 1
        body = body.replace(before, before + extra)
    assert body.count('    eprintln!("blocks') == 1
    body = body.replace(
        '    eprintln!("blocks', '    sink.flush().unwrap();\n    eprintln!("blocks'
    )
    for k in widths:
        src = dest / f"build{k}"
        assert sp.check_output(["rustc", "-V"], cwd=src, text=True).strip() == version
        assert (src / "examples/tie_driver.rs").read_bytes() == driver.read_bytes()
        (src / "examples/audit.rs").write_text(body)
        sp.run(
            ["cargo", "build", "--locked", "--release", "--example", "audit"],
            cwd=src,
            stdout=sys.stderr,
            check=True,
        )
        path = dest / f"audit{k}.bin"
        with path.open("wb") as f:
            result = sp.run(
                [src / "target/release/examples/audit", "1", *files],
                stdout=f,
                stderr=sp.PIPE,
                check=True,
            )
        assert f"blocks 431 bytes 209700196 fold {fold}" in result.stderr.decode()
        assert path.stat().st_size == 209700196 + 431 * 12
        check_scope(path)
        if k != 4:
            sp.run(["cmp", dest / "audit4.bin", path], check=True)
        with path.open("rb") as f:
            digest = sha256()
            while data := f.read(1048576):
                digest.update(data)
        print(k, fold, digest.hexdigest(), flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled")
    main()
