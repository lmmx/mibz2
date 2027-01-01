#!/usr/bin/env python3
"""screen.py EXE FILE ROUNDS OUT.jsonl MODE ARM...: paired, rotated, one fresh process a call, four workers.
Ratios of call time to the first arm: geometric mean, 95% t interval, wins.
MODE plain; or NAME:FRAG:BIG, where FRAG (frag.c) fragments memory anew before every call, some 8 s, and takes
BIG MiB of the free 2 MiB blocks. On this VM 2600 leaves too few to be admitted and 1100 just enough."""
import json
import math
import statistics as st
import subprocess
import sys

exe, file, rounds, raw, mode, *arms = sys.argv[1:]
n = int(rounds)
T = {4: 3.182, 8: 2.365, 12: 2.201, 16: 2.131}[n]
rows = {a: [] for a in arms}


def free():
    return sum(int(c) << o - 9 for l in open("/proc/buddyinfo") for o, c in enumerate(l.split("zone")[1].split()[1:]) if o >= 9)


def vm():
    keys = ("compact_stall", "compact_fail", "thp_fault_alloc", "thp_fault_fallback")
    return {k: int(v) for k, v in map(str.split, open("/proc/vmstat")) if k in keys}


with open(raw, "a") as f:
    for r in range(n):
        order = arms[r % len(arms):] + arms[:r % len(arms)]
        for a in order[::-1] if r % 2 else order:
            held = None
            if mode != "plain":
                _, frag, big = mode.split(":")
                held = subprocess.Popen([frag, "13000", big], stdout=subprocess.PIPE, text=True)
                assert held.stdout.readline() == "held\n"
            blocks, v = free(), vm()
            row = json.loads(subprocess.run([exe, file, a, "4"], check=True, capture_output=True, text=True).stdout)
            if held:
                held.kill()
                held.wait()
            row |= {k: x - v[k] for k, x in vm().items()}
            assert row["out"] == "some", row
            row |= {"round": r, "file": file.split("/")[-1], "exe": exe.split("/")[-1], "mode": mode.split(":")[0], "free2m": blocks}
            rows[a].append(row)
            f.write(json.dumps(row) + "\n")
            f.flush()
base = rows[arms[0]]
mid = st.median(x["ms"] for x in base)
print(exe.split("/")[-1], file.split("/")[-1], mode.split(":")[0], "free 2 MiB blocks", st.median(x["free2m"] for a in arms for x in rows[a]))
for a in arms:
    d = [math.log(x["ms"] / y["ms"]) for x, y in zip(rows[a], base)]
    m, h = st.mean(d), T * st.stdev(d) / math.sqrt(n)
    g = lambda k: st.median(x[k] for x in rows[a])
    print(f"  {a:3} ms {g('ms'):6.1f} max {max(x['ms'] for x in rows[a]) / mid:.2f} free {g('free'):5.1f} user {g('user'):6.0f} sys {g('sys'):5.0f} flt {g('flt'):7.0f} "
          f"rss {g('rss'):6.1f} waits {g('waits'):3.0f} {g('wait_ms'):4.1f} ms fill {g('fill_ms'):5.1f} worst {g('slowest_ms'):5.2f} huge {g('thp_fault_alloc'):4.0f} stall {g('compact_stall'):3.0f} "
          f"adm {sum(x['admitted'] for x in rows[a])}/{n}  {math.exp(m):.4f} [{math.exp(m - h):.4f}, {math.exp(m + h):.4f}] {sum(x < 0 for x in d)}/{n}")
