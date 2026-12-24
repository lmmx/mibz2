"""Compare the original capacity-32 indexed assembly in two native wire orders.

Usage: python3 chunks.py RECOVERED_BLOCKS > chunks.tsv
The source pin and corpus recovery are documented in the adjacent journal.
"""

import argparse
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile


JOURNAL = Path(__file__).resolve().parents[1]
ORIGINAL = JOURNAL / "group-ranking"
SOURCE_SHA256 = "3d8bee7b8b3548c2213f08f3609bf31ac222595678ac1b688f9f3ad7d6bebe08"

# Keep the checker's recorder, every operation in run<32>, and its assertions.
# Only its outer driver changes: one capacity, two orders, same event triples.
OLD_CALLS = (
    "run<32>(id,r,text,decoded,crc);run<16>(id,r,text,decoded,crc);run<64>(id,r,text,decoded,crc);"
)
NEW_CALLS = """
            run<32>(id,r,text,decoded,crc);
            std::sort(r.events.begin(),r.events.end(),
                      [](const Event &a,const Event &b){return a.dst<b.dst;});
            for (U32 j=0;j<r.m;++j) need(r.events[j].dst==j,"row rank mismatch");
            run<32>("row_"+id,r,text,decoded,crc);
"""

# All byte columns in the output describe the original indexed-RAM schedule.
FIELDS = [
    "tokens",
    "groups",
    "code_moves",
    "component_births",
    "peak_live_chunks",
    "reserved_chunks",
    "endpoint_logical_B",
    "header_logical_B",
    "builder_directory_B",
    "code_initial_write_B",
    "code_move_B",
    "producer_length_B",
    "acquisition_logical_B",
    "delivery_logical_B",
    "total_capacity_B",
    "supplied_sparse_resident_B",
    "crc32_bzip2",
]


def build(tmp):
    original = (ORIGINAL / "group_census.cpp").read_bytes()
    if hashlib.sha256(original).hexdigest() != SOURCE_SHA256:
        raise ValueError("group_census.cpp differs from the pinned source")
    text = original.decode()
    if text.count(OLD_CALLS) != 1:
        raise ValueError("capacity call site is ambiguous")
    (tmp / "chunks.cpp").write_text(text.replace(OLD_CALLS, NEW_CALLS))
    census = (JOURNAL / "assembly-checks/assembly_open_census.cpp").read_text()
    column, marker, _ = census.partition("\nstruct Retained {")
    if not marker:
        raise ValueError("original_column source boundary missing")
    (tmp / "column.cpp").write_text(column + "\n")
    exe = tmp / "chunks"
    subprocess.run(
        [
            os.environ.get("CXX", "c++"),
            "-std=c++17",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Werror",
            tmp / "chunks.cpp",
            tmp / "column.cpp",
            "-o",
            exe,
        ],
        check=True,
    )
    return exe


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("blocks", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as dirname:
        exe = build(Path(dirname))
        raw = subprocess.check_output(
            [exe, JOURNAL / "return-word-routing/open-word-counts.tsv", args.blocks]
        )
    prior = (ORIGINAL / "groups.tsv").read_bytes().splitlines(keepends=True)
    expected = [prior[0]] + [line for line in prior[1:] if line.split(b"\t", 2)[1] == b"32"]
    lines = raw.splitlines(keepends=True)
    queued = [line for line in lines if not line.startswith(b"row_")]
    if len(expected) != 234 or queued != expected:
        raise ValueError("queued C32 ledger failed byte-for-byte reproduction")
    rows = list(csv.DictReader(raw.decode().splitlines(), delimiter="\t"))
    if len(rows) != 466:
        raise ValueError("expected both orders for 233 blocks")
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow(["block", "order", *FIELDS])
    for q, r in zip(rows[::2], rows[1::2]):
        if r["block"] != "row_" + q["block"] or any(
            q[k] != r[k] for k in ("tokens", "words", "pre_rle1_B", "decoded_B", "crc32_bzip2")
        ):
            raise ValueError("paired input or output differs")
        for name, row in [("queued", q), ("row", r)]:
            writer.writerow([q["block"], name, *(row[key] for key in FIELDS)])


if __name__ == "__main__":
    main()
