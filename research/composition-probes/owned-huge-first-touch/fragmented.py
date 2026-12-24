#!/usr/bin/env python3
"""fragmented.py EXE FRAG FILE ROUNDS OUT.jsonl MODE ARM...: memory is fragmented anew before every
call, because one compaction repairs it for the next. MODE movable, or locked (run with
vm.compact_unevictable_allowed=0 so that compaction cannot succeed)."""
import json
import math
import statistics as st
import subprocess
import sys

exe, frag, file, rounds, raw, mode, *arms = sys.argv[1:]
rows = {a: [] for a in arms}


def vm():
    return {k: int(v) for k, v in (l.split() for l in open("/proc/vmstat")) if k in ("compact_stall", "compact_fail", "thp_fault_alloc", "thp_fault_fallback")}


with open(raw, "a") as f:
    for r in range(int(rounds)):
        for a in arms[r % len(arms):] + arms[: r % len(arms)]:
            h = subprocess.Popen([frag, "13000", "2100"] + ["lock"] * (mode == "locked"), stdout=subprocess.PIPE, text=True)
            assert h.stdout.readline() == "held\n"
            v = vm()
            row = json.loads(subprocess.run([exe, file, a, "4"], check=True, capture_output=True, text=True).stdout)
            row |= {k: n - v[k] for k, n in vm().items()} | {"mode": mode, "round": r}
            h.kill()
            h.wait()
            rows[a].append(row)
            f.write(json.dumps(row) + "\n")
base = st.median(x["ms"] for x in rows[arms[0]])
for a in arms:
    m = lambda k: st.median(x[k] for x in rows[a])
    g = math.exp(st.mean(math.log(x["ms"] / y["ms"]) for x, y in zip(rows[a], rows[arms[0]])))
    print(f"{mode:8} {a} ms {m('ms'):6.1f} max {max(x['ms'] for x in rows[a]):6.1f} ({max(x['ms'] for x in rows[a])/base:.3f} of base) sys {m('sys'):6.1f} "
          f"stalls {m('compact_stall'):4.0f} fail {m('compact_fail'):4.0f} huge {m('thp_fault_alloc'):4.0f} fallback {m('thp_fault_fallback'):4.0f} slowest {m('slowest_ms'):6.2f} "
          f"gave up {sum(x['gave_up'] >= 0 for x in rows[a])}/{len(rows[a])}  ratio {g:.4f}")
