"""Independent Cachegrind output parser (spi--check). Reads a cachegrind.out file directly (no cg_annotate).

usage: python3 cg_parse.py CGOUT [--fn F1,F2,...] [--lines FN]
  default: prints one JSON object {fn: {event: total}} for every function whose name contains one of the given
  substrings (default: merge3,dfs2,roots,memcpy,merge2,dfs_k,front_emit,check,load).
  --lines FN: prints per-source-line totals of function FN (JSON list sorted by Ir), for splitting a function's
  misses between its chain-step loop and its cell loop.
Event names come from the file's own 'events:' header; missing trailing counts are zero (Cachegrind format).
"""
import json
import sys
from collections import defaultdict


def parse(path):
    events = None
    fn = None
    fl = None
    tot = defaultdict(lambda: None)
    per_fn = {}
    per_line = {}
    names = {}
    for raw in open(path, errors="replace"):
        line = raw.rstrip("\n")
        if line.startswith("events:"):
            events = line.split()[1:]
            continue
        if line.startswith("fl="):
            fl = line[3:]
            continue
        if line.startswith("fn="):
            fn = line[3:]
            continue
        if not line or not line[0].isdigit() or events is None or fn is None:
            continue
        parts = line.split()
        ln = int(parts[0])
        vals = [int(x) for x in parts[1:]] + [0] * (len(events) - (len(parts) - 1))
        acc = per_fn.setdefault(fn, [0] * len(events))
        for i, v in enumerate(vals):
            acc[i] += v
        la = per_line.setdefault((fn, fl, ln), [0] * len(events))
        for i, v in enumerate(vals):
            la[i] += v
    return events, per_fn, per_line


def main():
    a = sys.argv[1:]
    path = a[0]
    want = "merge3,dfs2,roots,memcpy,merge2,dfs_k,front_emit,check,load,p_split"
    lines_fn = None
    if "--fn" in a:
        want = a[a.index("--fn") + 1]
    if "--lines" in a:
        lines_fn = a[a.index("--lines") + 1]
    events, per_fn, per_line = parse(path)
    if lines_fn:
        rows = []
        for (fn, fl, ln), v in per_line.items():
            if lines_fn in fn:
                d = dict(zip(events, v))
                d.update(fn=fn, file=fl.rsplit("/", 1)[-1], line=ln)
                rows.append(d)
        rows.sort(key=lambda d: -d["Ir"])
        print(json.dumps(rows))
        return
    keys = [w for w in want.split(",") if w]
    out = {}
    for fn, v in per_fn.items():
        short = fn.rsplit("::", 1)[-1]
        for k in keys:
            if k in short:
                d = out.setdefault(k if k != short else short, dict.fromkeys(events, 0))
                for e, x in zip(events, v):
                    d[e] += x
                break
    print(json.dumps(out))


if __name__ == "__main__":
    main()
