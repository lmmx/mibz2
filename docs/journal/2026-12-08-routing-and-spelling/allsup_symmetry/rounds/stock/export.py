#!/usr/bin/env python3
"""Write restored Open graphs and verify independent redecodes against LF."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys

OPEN = Path(__file__).resolve().parents[2] / "open"
sys.path.insert(0, str(OPEN))
import measure

DUMP = """
    let mut data = Vec::<u8>::new();
    for x in [m as u32, mark, k.lens.len() as u32] {
        data.extend_from_slice(&x.to_le_bytes());
    }
    for &edge in &k.edges[..m] {
        data.extend_from_slice(&(edge & ((1u32 << bits) - 1)).to_le_bytes());
        data.extend_from_slice(&(edge >> bits).to_le_bytes());
    }
    for (code, &len) in k.lens.iter().enumerate() {
        let word = if len == LONG {
            long_word(&k.inline16[code], &k.spelling)
        } else {
            &k.inline16[code][..len as usize]
        };
        data.extend_from_slice(&(word.len() as u32).to_le_bytes());
        data.extend_from_slice(word);
    }
    std::fs::write(format!("{path}.bin"), data).unwrap();
"""


def decode(data):
    m, mark, codes = struct.unpack_from("<III", data)
    offset = 12 + 8 * m
    words = []
    for _ in range(codes):
        (length,) = struct.unpack_from("<I", data, offset)
        offset += 4
        words.append(data[offset : offset + length])
        offset += length
    assert offset == len(data)
    row = mark
    seen = bytearray(m)
    output = bytearray()
    for _ in range(m):
        assert not seen[row]
        seen[row] = 1
        row, code = struct.unpack_from("<II", data, 12 + 8 * row)
        assert words[code]
        output.extend(words[code])
    assert row == mark
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("columns", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("dumps", type=Path)
    parser.add_argument("--repo", type=Path, default=Path.cwd())
    args = parser.parse_args()
    work = args.work.resolve()
    work.mkdir()
    args.dumps.mkdir()
    marker = "    drop(k);"
    wrapper = (OPEN / "harness.rs").read_text()
    assert wrapper.count(marker) == 1
    (work / "harness.rs").write_text(wrapper.replace(marker, DUMP + marker))
    shutil.copyfile(OPEN / "driver.rs", work / "driver.rs")
    measure.here = work
    measure.build(args.repo.resolve(), work)
    manifest = json.loads((args.columns / "manifest.json").read_text())
    infos = {r["provenance"]["large_block_index"]: r for r in manifest["blocks"]}
    for b in measure.blocks:
        info = infos[b]
        raw = (args.columns / info["file"]).read_bytes()
        assert hashlib.sha256(raw).hexdigest() == info["sha256"] and len(raw) == info["n"]
        p = info["primary_index"]
        records, want = measure.prepare(raw, p)
        src, dst = work / "runs", work / str(b)
        src.write_bytes(records)
        subprocess.run(
            [work / "target/release/examples/price_open", src, str(len(raw)), str(p), dst],
            check=True,
        )
        graph = dst.with_suffix(".bin").read_bytes()
        assert dst.read_bytes() == decode(graph) == want
        (args.dumps / f"{b}.bin").write_bytes(graph)
        print(b, hashlib.sha256(graph).hexdigest(), flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    main()
