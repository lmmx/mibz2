"""Machine-code check of stock against cand, once validate.py has built them: `parity.py CACHE`.

Every function of the library's decoding path outside par_fused.rs must have the same instructions
in both builds of a layout, so that a timing difference is the lifecycle's. Addresses, and names'
hashes, are left out of the comparison.
"""
from collections import Counter
from pathlib import Path
import re
import subprocess
import sys


def functions(exe):
    text = subprocess.run(["objdump", "-d", "--no-show-raw-insn", "-C", exe], check=True, capture_output=True,
                          text=True).stdout
    out = {}
    for block in text.split("\n\n"):
        lines = block.strip().split("\n")
        name = re.fullmatch(r"[0-9a-f]+ <(.*)>:", lines[0])
        if not name or "mibz2::" not in name[1]:
            continue
        body = [re.sub(r"\b(0x)?[0-9a-f]{4,}\b", "@", re.sub(r"\s*[#<].*", "", l.split("\t", 1)[-1])).strip()
                for l in lines[1:]]
        while body and re.match(r"nop|int3|xchg +%ax,%ax|(data16|cs) ", body[-1]):
            body.pop()
        out.setdefault(re.sub(r"::h[0-9a-f]{16}$", "", name[1]), []).append("\n".join(body))
    return out


for layout in "DJ":
    old, new = (functions(Path(sys.argv[1]) / f"{k}-{layout}/cell") for k in ("stock", "cand"))
    same, differ = [], []
    for name in sorted(old.keys() | new.keys()):
        (same if Counter(old.get(name, [])) == Counter(new.get(name, [])) else differ).append(name)
    wide = [sum("%ymm" in b for v in f.values() for b in v) for f in (old, new)]
    size = sum(b.count("\n") + 1 for n in same for b in old[n])
    print(f"{layout}: {len(same)} functions identical ({size} instructions), {len(differ)} not; "
          f"functions with 256-bit instructions {wide[0]} and {wide[1]}")
    for name in differ:
        print(f"   {name}  {[b.count(chr(10)) + 1 for b in old.get(name, [])]} -> {[b.count(chr(10)) + 1 for b in new.get(name, [])]}")
