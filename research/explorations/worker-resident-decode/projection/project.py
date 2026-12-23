"""Projection for worker-resident-decode DESIGN.md: arena (reused out) vs fresh out, 1/4/7/10 cores.

project.py LOGDIR WORK XFORM PROJECTORS DSTLPY_DIR
Each log: one worker's whole decode of one block (kernel_trace, stage `front`). Per log, the
output buffer is the largest cluster of 16/32-byte stores in `front`, widened to 4 KiB pages.
Core c of N runs K=3 blocks one after another (logs c, c+1, c+2 of the ten) in one address
space (xform cat). `arena`: as recorded (every block's out at one address: one reused arena a
worker). `fresh`: block j's out moved to its own fresh pages (base 0x7e0000000000 + c*2^32 + j*2^24).
"""
import os, subprocess, sys
import numpy as np
logdir, work, xform, proj, dstl_dir = sys.argv[1:6]
sys.path.insert(0, dstl_dir)
from dstl import read
logs = sorted(f for f in os.listdir(logdir) if f.endswith('.dstl'))
os.makedirs(work, exist_ok=True)
ranges = {}
for f in logs:
    h, r = read(os.path.join(logdir, f))
    st = {v: k for k, v in h['stages'].items()}['front']
    s = r[(r['stage'] == st) & (r['kind'] == 1) & ((r['size'] == 16) | (r['size'] == 32))]
    a = np.sort(s['addr'].astype(np.int64))
    g = max(np.split(a, np.flatnonzero(np.diff(a) > 65536) + 1), key=len)
    ranges[f] = (int(g.min()) & ~4095, (int(g.max()) + 4096) & ~4095)
    # front only
    subprocess.run([xform, 'apply', os.path.join(logdir, f), os.path.join(work, 'front-' + f), 'drop:stage=before|walk|after'], check=True)
print('out ranges', {k: (hex(a), (b - a) >> 10) for k, (a, b) in ranges.items()})
K = 3
def seq(c):
    return [logs[(c + j) % len(logs)] for j in range(K)]
for c in range(10):
    for arm in ('arena', 'fresh'):
        parts = []
        for j, f in enumerate(seq(c)):
            src = os.path.join(work, 'front-' + f)
            if arm == 'fresh':
                lo, hi = ranges[f]
                dst = os.path.join(work, f'fresh-c{c}-j{j}.dstl')
                to = 0x7e0000000000 + (c << 32) + (j << 24)
                subprocess.run([xform, 'apply', src, dst, f'move:range={lo:#x}-{hi:#x}:{to:#x}'], check=True)
                parts.append(dst)
            else:
                parts.append(src)
        subprocess.run([xform, 'cat', os.path.join(work, f'{arm}-c{c}.dstl'), *parts], check=True)
