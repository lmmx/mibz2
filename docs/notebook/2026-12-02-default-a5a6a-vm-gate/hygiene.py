import re, sys, subprocess

asm = subprocess.run(
    ["objdump", "-d", "-C", "--no-show-raw-insn", sys.argv[1]], capture_output=True, text=True
).stdout.split("\n")
funcs = {}
cur = None
for l in asm:
    m = re.match(r"^([0-9a-f]+) <(.*)>:$", l)
    if m:
        cur = m.group(2)
        funcs[cur] = []
        continue
    if cur is not None and l.strip():
        funcs[cur].append(l.strip())
for name, body in funcs.items():
    if not re.search(r"process_chunk_slot8|take_thick|OutQMeta.*push_slow", name):
        continue
    txt = "\n".join(body)
    extra = ""
    if "<true, true>" in name:
        # hot loop: from first backward-branch target to the backward branch
        addrs = [int(b.split(":")[0], 16) for b in body]
        loops = []
        for b in body:
            m = re.match(r"([0-9a-f]+):\s+j\w+\s+([0-9a-f]+) <", b)
            if m and int(m.group(2), 16) < int(m.group(1), 16):
                loops.append((int(m.group(2), 16), int(m.group(1), 16)))
        lo, hi = min(loops, key=lambda x: x[1] - x[0]) if loops else (0, 0)
        lb = [b for b in body if lo <= int(b.split(":")[0], 16) <= hi]
        extra = (
            f" hot_loop=[{lo:x},{hi:x}] insns={len(lb)} rsp_refs={sum('(%rsp)' in b for b in lb)}"
        )
    print(f"{name}: vzeroupper={txt.count('vzeroupper')} ymm={txt.count('%ymm')}{extra}")
