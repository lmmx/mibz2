"""Run the local boundary-chunk builder and verify its paired C32 ledger.

Usage: python3 boundary.py RECOVERED_BLOCKS > boundary.tsv
"""

import argparse
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from chunks import JOURNAL, OLD_CALLS, ORIGINAL, SOURCE_SHA256


def build(tmp):
    src = (ORIGINAL / "group_census.cpp").read_bytes()
    if hashlib.sha256(src).hexdigest() != SOURCE_SHA256:
        raise ValueError("group-ranking source differs")
    prefix, main, driver = src.decode().partition("int main(int argc,char **argv) {")
    if not main or driver.count(OLD_CALLS) != 1:
        raise ValueError("original driver boundary differs")
    calls = """boundary_run(id,"queued",r,text,decoded,crc);
            std::sort(r.events.begin(),r.events.end(),
                      [](const Event &a,const Event &b){return a.dst<b.dst;});
            for (U32 j=0;j<r.m;++j) need(r.events[j].dst==j,"row rank mismatch");
            boundary_run(id,"row",r,text,decoded,crc);"""
    here = Path(__file__).resolve().parent
    (tmp / "census.cpp").write_text(
        prefix
        + (here / "boundary.cpp").read_text()
        + "\n"
        + main
        + driver.replace(OLD_CALLS, calls)
    )
    census = (JOURNAL / "assembly-checks/assembly_open_census.cpp").read_text()
    column, marker, _ = census.partition("\nstruct Retained {")
    if not marker:
        raise ValueError("original_column source boundary missing")
    (tmp / "column.cpp").write_text(column + "\n")
    exe = tmp / "boundary"
    subprocess.run(
        [
            os.environ.get("CXX", "c++"),
            "-std=c++17",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Werror",
            tmp / "census.cpp",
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
    rows = list(csv.DictReader(raw.decode().splitlines(), delimiter="\t"))
    with Path(__file__).with_name("chunks.tsv").open() as file:
        prior = list(csv.DictReader(file, delimiter="\t"))
    if len(rows) != 466 or len(prior) != 466:
        raise ValueError("incomplete ledger")
    for r, p in zip(rows, prior):
        if any(r[k] != p[k] for k in ("block", "order", "groups", "crc32_bzip2")):
            raise ValueError("partition count or CRC mismatch")
        m = int(r["m"])
        # Old versus near-only Cid: halve the initialization and both near reads;
        # delete the two far mate writes. Unchanged arena operations are also
        # checked individually by field in the C++ binary.
        if int(p["acquisition_logical_B"]) - int(r["acquisition_logical_B"]) != 20 * m + 64:
            raise ValueError("acquisition delta failed")
        if int(p["delivery_logical_B"]) - int(r["delivery_logical_B"]) != 64:
            raise ValueError("delivery delta failed")
        if int(p["total_capacity_B"]) - int(r["producer_capacity_excl_F_B"]) != 4 * (m + 16):
            raise ValueError("producer allocation delta failed")
    sys.stdout.buffer.write(raw)


if __name__ == "__main__":
    main()
