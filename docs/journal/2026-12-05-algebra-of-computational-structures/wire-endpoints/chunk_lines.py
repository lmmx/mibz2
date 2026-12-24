"""Count touched lines in the tagged C32 builder's cold, fully resident arrays.

Run with python3 chunk_lines.py RECOVERED_BLOCKS > chunk-lines.tsv. Each
distinct dirty line costs one 64-byte fill including write-allocate and one
64-byte eventual writeback. Cid, directory and each 256-slot page start on
line boundaries. Reads of initialized data in these arrays hit already-touched
lines. Other decoder traffic and root schedules are outside this scenario.
The output is per block; sum an order's bytes and multiply by four for x4.
"""

import argparse
import csv
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import boundary
from chunks import JOURNAL


def insert(source, target, replacement, expected=1):
    if source.count(target) != expected:
        raise ValueError(f"unexpected instrumentation site count: {target}")
    return source.replace(target, replacement)


def instrument(tmp):
    # Reuse boundary's actual generated translation unit, including all its
    # event-by-event checks against the original assembly and output oracle.
    boundary.build(tmp)
    path = tmp / "census.cpp"
    src = path.read_text()
    hook = "explicit Arena(U32 m,Counters &count):moved(m),c(count) {"
    src = insert(
        src,
        hook,
        """
    std::vector<U8> dirty;
    void note_write(U32 id,U32 offset) {
        dirty.at((U64(id)*sizeof(Storage)+offset)/64)=1;
    }
    """
        + hook
        + """
        static_assert(sizeof(Storage)*page_chunks % 64 == 0);
        dirty.resize((U64(m)*sizeof(Storage)+63)/64);
    """,
    )
    # A new or reused chunk writes its 20-byte header and first 4-byte code.
    # Later header/neighbor/free-list writes are subsets of those same bytes.
    src = insert(
        src,
        "address(id).code[0]=code;",
        "note_write(id,0);note_write(id,20);address(id).code[0]=code;",
    )
    src = insert(
        src, "address(id).code[pos]=code;", "note_write(id,20+4*pos);address(id).code[pos]=code;"
    )
    src = insert(
        src, "dst.code[di]=src.code[si];", "note_write(to,20+4*di);dst.code[di]=src.code[si];", 2
    )
    field = '{"peak_chunks",arena.peak},'
    src = insert(
        src,
        field,
        field + '{"arena_written_lines",std::count(arena.dirty.begin(),arena.dirty.end(),1)},',
    )
    path.write_text(src)
    exe = tmp / "line-census"
    subprocess.run(
        [
            os.environ.get("CXX", "c++"),
            "-std=c++17",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Werror",
            path,
            tmp / "column.cpp",
            "-o",
            exe,
        ],
        check=True,
    )
    return exe


def lines(size):
    return (size + 63) // 64


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("blocks", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as dirname:
        exe = instrument(Path(dirname))
        raw = subprocess.check_output(
            [exe, JOURNAL / "return-word-routing/open-word-counts.tsv", args.blocks], text=True
        )
    rows = list(csv.DictReader(io.StringIO(raw), delimiter="\t"))
    with Path(__file__).with_name("chunks.tsv").open() as stream:
        prior = list(csv.DictReader(stream, delimiter="\t"))
    if len(rows) != 466 or len(prior) != len(rows):
        raise ValueError("incomplete population")
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow(
        [
            "block",
            "order",
            "m",
            "peak_chunks",
            "used_pages",
            "cid_lines",
            "page_pointer_lines",
            "arena_first24_lines",
            "arena_lines",
            "added_cold_resident_B",
        ]
    )
    for r, p in zip(rows, prior):
        if any(r[k] != p[k] for k in ("block", "order", "groups", "crc32_bzip2")):
            raise ValueError("tagged chunk population or CRC differs")
        m, peak, arena = [int(r[k]) for k in ("m", "peak_chunks", "arena_written_lines")]
        pages = (peak + 255) // 256
        if peak != int(p["peak_live_chunks"]) or 256 * pages != int(r["reserved_chunks"]):
            raise ValueError("high-water/page count differs")
        # Header + code[0] ranges of distinct slots never share a line.
        mandatory = sum(1 + ((148 * i) % 64 + 24 > 64) for i in range(peak))
        if not mandatory <= arena <= lines(148 * peak):
            raise ValueError("touched-line count exceeds layout bounds")
        cid = lines(4 * (m + 16))
        directory = lines(8 * pages)
        writer.writerow(
            [
                r["block"],
                r["order"],
                m,
                peak,
                pages,
                cid,
                directory,
                mandatory,
                arena,
                128 * (cid + directory + arena),
            ]
        )


if __name__ == "__main__":
    main()
