#!/usr/bin/env python3
"""Keep whole induced disassembly and static stack-reference inventory (not dynamic traffic)."""

import gzip, json, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
summary = HERE / "results/assembly-summary.json"
result = json.loads(summary.read_text()) if summary.exists() else {}
for arm in sys.argv[1:] or ("base", "candidate"):
    s = (ROOT / "target/endpoint-packed-tie" / f"{arm}.asm").read_text()
    sections = re.split(r"(?=^[0-9a-f]+ <)", s, flags=re.M)
    chosen = [v for v in sections if "induced_with::" in v.splitlines()[0]]
    with gzip.open(HERE / "results" / f"{arm}-induced-assembly.txt.gz", "wt") as f:
        f.write("".join(chosen))
    result[arm] = {}
    for text in chosen:
        name = "Narrow" if "Narrow" in text.splitlines()[0] else "Wide"
        instructions = []
        stack = []
        for line in text.splitlines()[1:]:
            m = re.match(r"^\s*[0-9a-f]+:\s+(?:[0-9a-f]{2} )+\s*([a-z].*)$", line)
            if not m:
                continue
            op = m[1]
            instructions.append(op)
            # rsp is the explicit stack base here; rbp may be a general-purpose register.
            if "(%rsp" in op and not op.startswith(("lea", "nop")):
                stack.append(line)
        result[arm][name] = {
            "static_instructions": len(instructions),
            "static_rsp_memory_instructions": len(stack),
        }
        (HERE / "results" / f"{arm}-{name}-stack.txt").write_text("\n".join(stack) + "\n")
(HERE / "results/assembly-summary.json").write_text(json.dumps(result, indent=2) + "\n")
print(json.dumps(result, indent=2))
