"""who takes which block: from TALK's lines, both programs"""
import sys, re
t = {}; out = []
for l in sys.stdin:
    m = re.match(r"ThreadId\((\d+)\) plan (\d+) ", l)
    if m:
        if m[2] == "0": out.append([]); t = {}
        out[-1].append("ABCDEFGHIJ"[t.setdefault(m[1], len(t))])
for o in out[-2:]: print("".join(o))
