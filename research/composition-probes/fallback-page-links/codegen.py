"""Record binary hashes and hot instructions for the default release builds."""

from collections import Counter
import hashlib
import re
from pathlib import Path
import subprocess as sp
import sys

print(sp.check_output(["rustc", "-Vv"], text=True).strip())
for path in map(Path, sys.argv[1:]):
    print(path.name, hashlib.sha256(path.read_bytes()).hexdigest())
    code = sp.check_output(["objdump", "-Cd", "--no-show-raw-insn", path], text=True)
    for symbol in code.split("\n\n"):
        header = symbol.split("\n", 1)[0]
        if not re.search(
            r"room_segments::<32, 1, true>|fill_avx2_trusted>|Segmented .*>::invert_runs>|bwt::(laps|paired)::",
            header,
        ):
            continue
        lines = symbol.splitlines()[1:]
        inst = [x.split("\t")[-1].strip() for x in lines if "\t" in x and x.split("\t")[-1].strip()]
        counts = Counter(x.split()[0] for x in inst)
        print(
            header,
            len(inst),
            {
                k: v
                for k, v in counts.items()
                if k
                in (
                    "movzbl",
                    "prefetcht0",
                    "prefetcht1",
                    "shr",
                    "shrx",
                    "vpaddd",
                    "vmovdqu",
                    "vpbroadcastd",
                    "vpshufb",
                    "bsr",
                    "tzcnt",
                    "imul",
                    "cmovb",
                    "movzwl",
                )
            },
        )
        for key in ("prefetcht0", "vpaddd", "shrx", "rep movs"):
            where = [i for i, x in enumerate(inst) if key in x]
            if where:
                i = where[len(where) // 2]
                print("  ", " | ".join(inst[max(0, i - 5) : i + 2]))
