"""List a straight-line compact-symbol BMI2 hot loop for each binary."""

import re
import subprocess
import sys

from check import exe

SYMBOL = "mibz2::block::decode_runs_bmi2::<mibz2::block::SymBuf>"


def emit(arm: str) -> None:
    binary = exe(arm)
    symbols = subprocess.check_output(["nm", "-S", "-C", binary], text=True)
    (line,) = (s for s in symbols.splitlines() if s.endswith(" " + SYMBOL))
    address, length = (int(x, 16) for x in line.split()[:2])
    text = subprocess.check_output([
        "objdump", "--no-show-raw-insn", "-dC",
        f"--start-address={address}", f"--stop-address={address + length}", binary,
    ], text=True)
    body = []
    offsets = {}
    for line in text.splitlines():
        m = re.match(r"^\s*([0-9a-f]+):\s+(.*)", line)
        if m:
            offsets[m[1]] = len(body)
            body.append(f"{m[1]}  {m[2].split(' <')[0]}")
    loops = []
    for i, op in enumerate(body):
        fields = op.split()
        if len(fields) < 3 or fields[1] not in ("jbe", "jb", "jne", "ja", "jae"):
            continue
        j = offsets.get(fields[2], i)
        if not 35 <= i - j <= 135:
            continue
        loop = body[j:i + 1]
        if any("call" in ins for ins in loop):
            continue
        if sum("shlx" in ins for ins in loop) == (3 if arm == "join" else 4):
            loops.append(loop)
    chosen = loops[0]
    print(f"{arm} {SYMBOL} function_bytes={length} vzeroupper={text.count('vzeroupper')}")
    print(f"straight paths with requested step count: {[len(x) for x in loops]}")
    print(f"first path instructions={len(chosen)} stack_references={sum('%rsp' in x for x in chosen)}")
    print(*chosen, sep="\n")


if __name__ == "__main__":
    for requested in sys.argv[1:]:
        emit(requested)
