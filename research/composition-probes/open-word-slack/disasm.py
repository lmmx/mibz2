"""Emit relevant source-loop checks for all compiled monomorphizations."""
import hashlib
import re
import subprocess
import sys
from pathlib import Path

exe = Path(sys.argv[1])
print("sha256", hashlib.sha256(exe.read_bytes()).hexdigest())
data = subprocess.check_output(["objdump", "-Cd", str(exe)], text=True)
seen = []
for chunk in data.split("\n\n"):
    lines = chunk.splitlines()
    if not lines:
        continue
    symbol = lines[0]
    if "out_scratch_flat" not in symbol:
        continue
    if not re.search(r"::(eliminate_narrow_bm8_avx2|checked|cold|put_cold_bm8|study)(::<.*>)?>:", symbol):
        continue
    print(symbol, hashlib.sha256(chunk.encode()).hexdigest())
    for line in lines:
        if "%ymm" in line or ("call" in line and any(name in line for name in (
            "cold", "checked", "eliminate_narrow_bm8", "memmove", "memcpy"
        ))):
            print(line.expandtabs().rstrip())
    if "::checked" in symbol or "::eliminate_narrow_bm8" in symbol:
        assert chunk.count("%ymm") >= 4
        seen.append(symbol)
assert len(seen) >= 4
