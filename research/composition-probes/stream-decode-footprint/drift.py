"""Locate changes in the two narrow chase bodies in each paid binary."""
from difflib import SequenceMatcher
from pathlib import Path
import subprocess
import sys

from codegen import instructions, normalize, parts
from receipts import table


def compare(w):
    rows = []
    added = []
    for layout in ("D", "J"):
        binary = w / "bin" / ("base-" + layout)
        reference = parts(binary)
        for arm in ("q", "overlay"):
            name = arm + "-" + layout
            paid = w / "bin" / name
            trial = parts(paid)
            prefix = ("<mibz2::open::out_tail_tour::Arena>::retired" if arm == "q"
                      else "<mibz2::open::Kernel>::run_overlay")
            symbols = [prefix, prefix + "::{closure#0}"]
            if arm == "overlay":
                symbols.append("<mibz2::open::Kernel>::make_room")
            body = subprocess.check_output(["nm", "-CS", "--defined-only", paid], text=True)
            for symbol in symbols:
                match, = (line for line in body.splitlines() if line.endswith(" " + symbol))
                address, size = (int(v, 16) for v in match.split()[:2])
                added.append([name, symbol, hex(address), address % 64, size,
                              *normalize(paid, address, size)])
            for stage in ("chase17", "chase18"):
                a, _ = instructions(binary, *reference[stage])
                b, _ = instructions(paid, *trial[stage])
                edits = SequenceMatcher(None, a, b, autojunk=False).get_opcodes()
                if a == b:
                    rows.append([name, stage, "same", len(a), len(b), "", ""])
                for op, i, j, k, l in edits:
                    if op != "equal":
                        rows.append([name, stage, op, i, k,
                                     " | ".join(a[i:j]), " | ".join(b[k:l])])
    table("chase-code.tsv", "arm stage change old_index new_index old new", rows)
    table("added-code.tsv", "arm symbol address mod64 bytes insns nop calls jcc rsp ymm norm_sha256",
          added)


if __name__ == "__main__":
    compare(Path(sys.argv[1]))
