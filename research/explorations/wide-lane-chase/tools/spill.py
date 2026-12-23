#!/usr/bin/env python3
"""Spill audit: disassemble the chase kernel, find its innermost loops (backward jumps), count
(%rsp) memory operands inside each loop body, and report the loop containing the links load."""
import re, subprocess, sys
binary = sys.argv[1]
sym = sys.argv[2]
nm = subprocess.run(['nm', '-C', binary], capture_output=True, text=True).stdout
cands = [l.split()[0] for l in nm.splitlines() if sym in l and ' t ' in l.lower()]
out = []
for addr in cands:
    a = int(addr, 16)
    dis = subprocess.run(['objdump', '-d', '--no-show-raw-insn', '-M', 'att', f'--start-address={a}',
                          f'--stop-address={a+40000}', binary], capture_output=True, text=True).stdout
    ins = []
    for line in dis.splitlines():
        m = re.match(r'\s+([0-9a-f]+):\s+(.*)', line)
        if m:
            ins.append((int(m.group(1), 16), m.group(2).strip()))
            if m.group(2).strip().startswith('ret') and len(ins) > 50:
                pass
    # cut at the next function symbol
    end = len(ins)
    for i, (ad, t) in enumerate(ins):
        if i > 0 and re.search(r'^int3', t) and i + 1 < len(ins) and ins[i+1][1].startswith('int3'):
            end = i; break
    ins = ins[:end]
    loops = []
    for ad, t in ins:
        m = re.match(r'j\w+\s+([0-9a-f]+)', t)
        if m:
            tgt = int(m.group(1), 16)
            if tgt < ad and tgt >= ins[0][0]:
                body = [x for x in ins if tgt <= x[0] <= ad]
                rsp = [x for x in body if '(%rsp)' in x[1]]
                gather = sum('vpgatherdd' in x[1] for x in body)
                loads4 = sum(bool(re.search(r'\(%r\w+,%r\w+,4\)', x[1])) for x in body)
                loops.append((tgt, ad, len(body), len(rsp), gather, loads4, rsp))
    print(f'{binary.split("/")[-4]} {sym} @{addr}: {len(ins)} insns, {sum("(%rsp)" in t for _, t in ins)} rsp ops in function')
    # the hot step loop: the smallest loop that holds the chase loads (scaled-by-4 index or gathers)
    hot = [l for l in loops if l[4] > 0 or l[5] > 0]
    hot.sort(key=lambda l: l[2])
    for l in hot[:3]:
        print(f'  loop {l[0]:x}-{l[1]:x}: {l[2]} insns, rsp ops {l[3]}, gathers {l[4]}, links loads {l[5]}')
        for x in l[6][:12]:
            print(f'      {x[0]:x}: {x[1]}')
