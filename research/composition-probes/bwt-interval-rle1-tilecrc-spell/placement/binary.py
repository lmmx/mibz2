"""Fingerprint the released executable, its text and relevant disassembled code."""
from collections import Counter
from hashlib import sha256
import re
import subprocess as sp

from measure import ARMS, digest, executable


def tool(name, *args):
    return sp.check_output([name, *args], text=True)


def inspect(arm):
    path = executable(arm)
    [section] = [line for line in tool("readelf", "-SW", path).splitlines() if " .text " in line]
    _, _, pos, n, *_ = section.split(".text")[1].split()
    offset, size = int(pos, 16), int(n, 16)
    raw = path.read_bytes()[offset:offset + size]
    assert len(raw) == size
    print(arm, digest(path), sha256(raw).hexdigest(), size)
    targets = ("run_out_u16_v2", "spell_out_u16_v2", "spell_evac_movups",
               "spell_out_wide_u16", "7Program5spell", "7Program4emit")
    seen = set()
    for line in tool("nm", "--defined-only", "-S", path).splitlines():
        if "5mibz24open" not in line:
            continue
        _, count, kind, symbol = line.split()
        for name in targets:
            if name not in symbol or kind.lower() != "t":
                continue
            instructions = tool("objdump", "-d", "--no-show-raw-insn", "--disassemble=" + symbol, path)
            opcodes = Counter(re.findall(r"^\s*[0-9a-f]+:\s+(\w+)", instructions, re.MULTILINE))
            print(" ", name, int(count, 16), *(opcodes[k] for k in
                  ("pmovmskb", "packuswb", "movups", "movdqu", "call", "callq")))
            seen.add(name)
    if arm in "QT":
        assert {"7Program5spell", "7Program4emit"} <= seen
    elif arm == "B":
        assert "spell_evac_movups" in seen
    elif arm == "E":
        assert "spell_out_wide_u16" in seen


if __name__ == "__main__":
    print("arm executable_sha256 text_sha256 text_bytes")
    print("  symbol symbol_bytes pmovmskb packuswb movups movdqu call callq")
    for a in ARMS:
        inspect(a)
