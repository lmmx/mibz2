# Normalization from #4219 (ae624fb3), with missing inlined symbols reported.
"""Keep exact build hashes and compare normalized disassembly in matched layouts."""

import re
import subprocess
import sys
from hashlib import sha256
from pathlib import Path

SYMS = {
    "scan": "mibz2::block::read_item_compact_with_scratch",
    "queue": "mibz2::runs::ranks::front",
    "rank": "<mibz2::open::Kernel>::run_ranks",
    "construct": "<mibz2::open::Kernel>::construct_ranks::<[u8]>",
    "induct": "<mibz2::open::Kernel>::induced_out_scratch_flat_with::<mibz2::open::endpoint::Narrow>",
    "elim": "::eliminate_narrow_bm8_avx2",
    "wire": "mibz2::open::wire_fwd_edges_plain_avx2::<1008, 1024, [u8]>",
    "chase17": "::run_out_u16_const_bits::<17, 12, mibz2::open::out_tail_tour::Back>",
    "chase18": "::run_out_u16_const_bits::<18, 12, mibz2::open::out_tail_tour::Back>",
    "spell": "mibz2::open::out_tail_tour::spell_inline_long_avx2",
    "direct": "::spell_direct_settle::<true>",
    "page": "mibz2::open::out_tail_tour::spell_program_page",
    "lf": "mibz2::bwt::room_segments::<32, 1, true>",
}


def parts(exe):
    body = subprocess.check_output(["nm", "-CS", "--defined-only", exe], text=True)
    symbols = {}
    for row in body.splitlines():
        cols = row.split(maxsplit=3)
        if len(cols) < 4 or cols[2] not in ("t", "T"):
            continue
        for key, suffix in SYMS.items():
            if cols[3].endswith(suffix):
                assert key not in symbols, (exe, key)
                symbols[key] = (int(cols[0], 16), int(cols[1], 16))
    return symbols


def instructions(exe, a, size):
    body = subprocess.check_output(
        [
            "objdump",
            "-d",
            "--no-show-raw-insn",
            "--start-address=" + hex(a),
            "--stop-address=" + hex(a + size),
            exe,
        ],
        text=True,
    )
    seq = []
    pads = 0
    for line in body.splitlines():
        row = re.match(r"^\s*[0-9a-f]+:\s+(.*)$", line)
        if not row:
            continue
        stmt = row[1].split("#")[0].strip()
        if re.search(r"\bnop\w*\b", stmt):
            pads += 1
            continue
        stmt = re.sub(r"-?0x[0-9a-f]+\(%rip\)", "RIP", stmt)
        stmt = re.sub(r"\s+[0-9a-f]+\s+<.*>$", " TARGET", stmt)
        seq.append(" ".join(stmt.split()))
    assert seq
    return seq, pads


def normalize(exe, a, size):
    seq, pads = instructions(exe, a, size)
    return [
        len(seq),
        pads,
        sum(x.startswith("call") for x in seq),
        sum(x.startswith("j") and not x.startswith("jmp") for x in seq),
        sum("%rsp" in x for x in seq),
        sum("%ymm" in x for x in seq),
        sha256("\n".join(seq).encode()).hexdigest(),
    ]


def main(w):
    import csv

    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow(
        "layout arm binary symbol bytes instructions nops calls branches stack ymm shape".split()
    )
    for layout in "DJ":
        for arm in ("release", "timeline", "control", "sweep"):
            if arm in ("control", "sweep"):
                exe = w / "check" / (arm + "-" + layout) / "release/examples/reader"
            else:
                path = (
                    ("base/target" if layout == "D" else "J")
                    if arm == "release"
                    else "time" + layout
                )
                exe = w / path / "release/examples/ab"
            binary = sha256(exe.read_bytes()).hexdigest()
            syms = parts(exe)
            for k in SYMS:
                if k not in syms:
                    writer.writerow([layout, arm, binary, k] + ["-"] * 8)
                else:
                    a, n = syms[k]
                    writer.writerow([layout, arm, binary, k, n, *normalize(exe, a, n)])


if __name__ == "__main__":
    main(Path(sys.argv[1]))
