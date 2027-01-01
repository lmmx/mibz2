"""Check the intended AVX2 wire, C4 direct and deferred paths and carryless CRC."""

import hashlib
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

from collect import binary, sha

# The shared function families from the C4 physical gate plus induction, direct tape and CRC.
HOT = (
    "joined::dense",
    "joined::fast",
    "joined::head",
    "joined::lanes",
    "joined::fused",
    "eliminate_narrow_bm8_avx2",
    "wire_fwd_edges",
    "edited_length",
    "run_out_u16_const_bits",
    "BackDirect",
    "spell_inline_long_avx2",
    "try_direct_crc",
    "spell_direct_crc",
    "clmul_update",
)


def inventory(exe):
    code = subprocess.check_output(["objdump", "-d", "-C", "--no-show-raw-insn", exe], text=True)
    groups = defaultdict(list)
    active = []
    for row in code.splitlines():
        m = re.match(r"^[0-9a-f]+ <(.*)>:$", row)
        if m:
            active = [x for x in HOT if x in m[1]]
        elif active and row.startswith(" ") and ":" in row:
            line = row.split(":", 1)[1].split("#")[0]
            line = re.sub(r"-?0x[0-9a-f]+\(%rip\)", "RIP", line)
            line = re.sub(r"\s+[0-9a-f]+\s+<.*>$", " TARGET", line)
            for name in active:
                groups[name].append(" ".join(line.split()))
    for name in HOT:
        lines = groups[name]
        body = "\n".join(lines)
        yield (
            name,
            len(lines),
            body.count("%ymm"),
            body.count("pclmul"),
            sum("nop" in x for x in lines),
            hashlib.sha256(body.encode()).hexdigest(),
        )


def main(work):
    print(
        "build",
        "layout",
        "sha256",
        "family",
        "instructions",
        "ymm_operands",
        "clmul",
        "nops",
        "normalized_sha256",
        sep="\t",
    )
    for layout in "DJ":
        rows = {}
        for variant in ("stock", "diagnostic"):
            exe = binary(work, variant, layout)
            digest = sha(exe)
            rows[variant] = {}
            for name, n, ymm, mul, pad, code in inventory(exe):
                print(variant, layout, digest, name, n, ymm, mul, pad, code, sep="\t", flush=True)
                rows[variant][name] = (n > 0, ymm > 0, mul > 0)
        for name in HOT:
            a, b = rows["stock"][name], rows["diagnostic"][name]
            assert a[0] and a == b, (layout, name, a, b)
        for name in ("spell_inline_long_avx2", "wire_fwd_edges", "eliminate_narrow_bm8_avx2"):
            assert rows["stock"][name][1]
        assert rows["stock"]["clmul_update"][2]


if __name__ == "__main__":
    main(Path(sys.argv[1]))
