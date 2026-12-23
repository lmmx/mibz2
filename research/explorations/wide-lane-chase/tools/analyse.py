#!/usr/bin/env python3
"""Per build and worker count: per-round ratios of each arm to s8q32 in the same round (paired),
median and min-max, for walk (chase + emit), chase per code, and call wall."""
import re, statistics as st, sys, collections
rows = [dict(re.findall(r'(\w+)=(\S+)', l), rot=re.match(r'round=(\d+)', l).group(1)) for l in open(sys.argv[1])]
by = collections.defaultdict(dict)
for r in rows:
    assert r['digest'] == 'd89853b7', r
    key = (r['build'], r['threads'], r['rot'])
    # the harness prints round= twice (rotation round, then process round); findall keeps the last
    by[key][r['arm']] = r
def ratios(metric):
    out = collections.defaultdict(list)
    for (b, t, _), arms in by.items():
        base = arms.get('s8q32')
        if not base:
            continue
        for a, r in arms.items():
            out[(b, t, a)].append(metric(r) / metric(base))
    return out
walk = lambda r: int(r['chase_ns']) + int(r['emit_ns'])
chase = lambda r: int(r['chase_ns'])
wall = lambda r: int(r['wall_ns'])
print('build threads arm n | chase ratio med [min,max] | walk ratio med [min,max] | wall ratio med [min,max] | s8q32-abs chase ns/code, walk ms, wall ms')
W, C, L = ratios(walk), ratios(chase), ratios(wall)
for k in sorted(W):
    b, t, a = k
    base = [arms['s8q32'] for (bb, tt, _), arms in by.items() if bb == b and tt == t and 's8q32' in arms]
    f = lambda xs: f'{st.median(xs):.3f} [{min(xs):.3f},{max(xs):.3f}]'
    absn = f"{st.median(int(x['chase_ns'])/int(x['chase_codes']) for x in base):.2f}, {st.median(walk(x) for x in base)/1e6:.1f}, {st.median(wall(x) for x in base)/1e6:.1f}"
    print(f'{b} {t} {a} {len(W[k])} | {f(C[k])} | {f(W[k])} | {f(L[k])} | {absn}')
