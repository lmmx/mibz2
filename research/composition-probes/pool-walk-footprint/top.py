#!/usr/bin/env python3
"""Top functions by self cache-model DRAM bytes in one callgrind file (pool-walk-footprint).
usage: top.py CG_FILE [N]"""
import re, sys
path, N = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 15
names, selfc, events, cur, after_call = {}, {}, None, None, False
def nm(tok):
    m = re.match(r'\((\d+)\)(?:\s+(.*))?', tok)
    if not m: return tok
    if m.group(2): names[m.group(1)] = m.group(2)
    return names[m.group(1)]
for line in open(path):
    line = line.rstrip('\n')
    if line.startswith('events:'): events = line.split()[1:]; continue
    if line.startswith('fn='): cur = nm(line[3:]); after_call = False; continue
    if line.startswith('cfn='): nm(line[4:]); continue
    if line.startswith('calls='): after_call = True; continue
    if not line or not (line[0].isdigit() or line[0] in '+-*'): continue
    if after_call: after_call = False; continue
    c = [int(x) for x in line.split()[1:]]
    a = selfc.setdefault(cur, [0] * len(events))
    for i, v in enumerate(c): a[i] += v
ix = {e: i for i, e in enumerate(events)}
def dram(c): return 64 * sum(c[ix[e]] for e in ('ILmr','DLmr','DLmw','ILdmr','DLdmr','DLdmw') if e in ix) / 1e6
rows = sorted(selfc.items(), key=lambda kv: -dram(kv[1]))
tot = sum(dram(c) for _, c in rows)
print(f"total self DRAM MB {tot:.1f}")
for fn, c in rows[:N]:
    print(f"{dram(c):8.1f}  rd {64*c[ix['DLmr']]/1e6:7.1f} wrmiss {64*c[ix['DLmw']]/1e6:7.1f} dirty {64*(c[ix['DLdmr']]+c[ix['DLdmw']])/1e6:7.1f}  {fn[:110]}")
