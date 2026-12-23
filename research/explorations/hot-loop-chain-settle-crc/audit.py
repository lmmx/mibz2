#!/usr/bin/env python3
"""Spill audit and llvm-mca extraction for the settle screen's compiled kernels.

    python3 audit.py BINARY OUTDIR [SYMBOL_SUBSTRING ...]

For each matching function: instructions, stack frame (`sub rsp, N`), `rsp`-relative
references, calls, stores to the stack; then the hot loop (the backward branch whose body holds the most
carry-less multiplies, innermost on ties) written as `OUTDIR/<name>.loop.s` and run through
`llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis` with `-noalias=true` and
`-noalias=false` (`<name>.mca-{noalias,alias}.txt`), plus `-mcpu=sapphirerapids` (`.mca-spr.txt`)
for the VM's own core.
"""

import re
import subprocess
import sys
from pathlib import Path


def functions(binary):
    """Map each function in BINARY's Intel-syntax disassembly to its (address, instruction) list."""
    out = subprocess.run(
        ["objdump", "-d", "-C", "--no-show-raw-insn", "-M", "intel", binary],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    funcs, cur, name = {}, None, None
    for line in out.splitlines():
        m = re.match(r"^([0-9a-f]+) <(.*)>:$", line)
        if m:
            name = m.group(2)
            cur = funcs.setdefault(name, [])
            continue
        m = re.match(r"^\s+([0-9a-f]+):\s+(.*)$", line)
        if m and cur is not None:
            ins = re.sub(r"\s+#.*$", "", m.group(2)).strip()
            cur.append((int(m.group(1), 16), ins))
    return funcs


def audit(ins):
    """Instructions, stack frame bytes, `rsp` references, calls and stack stores of one function."""
    frame = 0
    for _, i in ins:
        m = re.match(r"sub\s+rsp,(0x[0-9a-f]+|\d+)", i)
        if m:
            frame = max(frame, int(m.group(1), 0))
    rsp = sum(1 for _, i in ins if "rsp" in i and not i.startswith(("push", "pop", "ret")))
    calls = sum(1 for _, i in ins if i.startswith("call"))
    stack_stores = sum(
        1
        for _, i in ins
        if re.match(
            r"\w+\s+\w*\s*(PTR )?\[rsp", i.split(",")[0].split(" ", 1)[-1] if " " in i else ""
        )
    )
    return len(ins), frame, rsp, calls, stack_stores


def hot_loop(ins):
    """The backward-branch body with the most carry-less multiplies (innermost on ties), or None."""
    addr = {a: k for k, (a, _) in enumerate(ins)}
    best = None
    for k, (a, i) in enumerate(ins):
        m = re.match(r"j\w+\s+([0-9a-f]+)", i)
        if not m:
            continue
        t = int(m.group(1), 16)
        if t <= a and t in addr:
            body = ins[addr[t] : k + 1]
            score = sum("pclmul" in x for _, x in body)
            if score and (
                best is None or score > best[0] or (score == best[0] and len(body) < len(best[1]))
            ):
                best = (score, body)
    return best[1] if best else None


def to_mca(body):
    """The loop body as an llvm-mca input, with every branch retargeted to its head."""
    lines = [".intel_syntax noprefix", "L0:"]
    for _, i in body:
        i = re.sub(r"^(j\w+)\s+[0-9a-f]+.*$", r"\1 L0", i)
        i = re.sub(r"<[^>]*>", "", i)
        lines.append("  " + i)
    return "\n".join(lines) + "\n"


def main():
    """Audit the matching functions and write the llvm-mca inputs and outputs."""
    binary, outdir = sys.argv[1], Path(sys.argv[2])
    subs = sys.argv[3:]
    outdir.mkdir(parents=True, exist_ok=True)
    funcs = functions(binary)
    print("function\tinsns\tframe_B\trsp_refs\tcalls\tloop_insns")
    for name, ins in sorted(funcs.items()):
        if not any(s in name for s in subs):
            continue
        n, frame, rsp, calls, _ = audit(ins)
        loop = hot_loop(ins)
        print(f"{name}\t{n}\t{frame}\t{rsp}\t{calls}\t{len(loop) if loop else '-'}")
        if not loop:
            continue
        safe = re.sub(r"[^A-Za-z0-9]+", "_", name).strip("_")[-60:]
        s = outdir / f"{safe}.loop.s"
        s.write_text(to_mca(loop))
        for tag, args in [
            ("noalias", ["-mcpu=skylake", "-noalias=true"]),
            ("alias", ["-mcpu=skylake", "-noalias=false"]),
            ("spr", ["-mcpu=sapphirerapids", "-noalias=true"]),
        ]:
            r = subprocess.run(
                ["llvm-mca", *args, "-iterations=100", "-bottleneck-analysis", str(s)],
                capture_output=True,
                text=True,
            )
            (outdir / f"{safe}.mca-{tag}.txt").write_text(r.stdout + r.stderr)


if __name__ == "__main__":
    main()
