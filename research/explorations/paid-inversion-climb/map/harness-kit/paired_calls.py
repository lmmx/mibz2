#!/usr/bin/env python3
"""paired_calls.py OUT.jsonl FILE WORKERS ROUNDS REF=EXE ARM=EXE [ARM=EXE ...] [options]

An optional v2 whole-call driver (map/harness.md 3.4), beside the frozen harness/screen.py. One fresh process per call (`fresh_call`,
first call of the process unless --calls), every arm once a round, the arms' order rotated a step
each round and reversed in every other cycle of len(arms) rounds (examples/ab.rs `arm_order`), so
over 2 x arms rounds each arm runs in each position equally often. The first arm is the reference;
put an A/A copy of it (the same executable under another name) in every screen.

Options:
  --vm-pages     keep this VM's default anonymous memory (16 KiB folios). Without it the driver sets
                 PR_SET_THP_DISABLE, inherited by every child, so the output takes 4 KiB faults as on
                 the i9 (research/composition-probes/local-finish-schedule/RULE.md, owned-huge-first-touch).
  --warmup N     discarded rounds first (default 1): page cache, binaries, the guest's memory.
  --calls C      calls per process (default 1); call 0 is the fresh-process call that decides.
  --max-busy B   before each round wait until other processes keep at most B CPUs busy
                 (default 0.3, sampled over 0.5 s; up to 120 s, then the round runs and is marked).
  --expect-hash H  every call's hash must equal H (from a verified reference run).

Statistic: per round, cand/ref of the first call's `ms` (and of user+sys CPU); geometric mean of
the paired ratios with a two-sided 95% Student-t interval (bench/mtf_fold.py paired_ratio_ci,
the house convention of examples/ab.rs `ratio_ci` and bench/coop_decoder.py `geo_ci`).
Every output hash must be equal, and no call may have fallen back to production."""
import ctypes
import json
import math
import os
import statistics as st
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[5]
sys.path.insert(0, str(REPO / "bench"))
from mtf_fold import paired_ratio_ci  # noqa: E402


def opt(name, default, cast=str):
    if name in sys.argv:
        i = sys.argv.index(name)
        v = sys.argv[i + 1]
        del sys.argv[i : i + 2]
        return cast(v)
    return default


def flag(name):
    if name in sys.argv:
        sys.argv.remove(name)
        return True
    return False


def busy_cpus(span=0.5):
    """CPUs kept busy by everything on the machine over `span` seconds (/proc/stat)"""
    def read():
        f = open("/proc/stat").readline().split()[1:]
        v = list(map(int, f))
        idle = v[3] + v[4]
        return sum(v) - idle, sum(v)
    b0, t0 = read()
    time.sleep(span)
    b1, t1 = read()
    ncpu = os.cpu_count() or 1
    return (b1 - b0) / max(1, t1 - t0) * ncpu


def thp_sys():
    """The machine-wide THP and mTHP switches: global state another process can change mid-run
    (on this VM hugepages-16kB/enabled was rewritten at 15:10:53 on 24 Dec, always -> never)"""
    base = Path("/sys/kernel/mm/transparent_hugepage")
    sel = lambda f: f.read_text().split("[")[1].split("]")[0] if f.exists() else "?"  # noqa: E731
    sizes = sorted(base.glob("hugepages-*kB/enabled"), key=lambda f: int(f.parent.name[10:-2]))
    return " ".join([f"thp={sel(base / 'enabled')}", f"defrag={sel(base / 'defrag')}"]
                    + [f"{f.parent.name[10:]}={sel(f)}" for f in sizes])


def arm_order(r, n):
    o = list(range(n))
    o = o[r % n :] + o[: r % n]
    return o[::-1] if (r // n) % 2 == 1 else o


vm_pages = flag("--vm-pages")
warmup = opt("--warmup", 1, int)
calls = opt("--calls", 1, int)
max_busy = opt("--max-busy", 0.3, float)
expect = opt("--expect-hash", None)
out, file, workers, rounds, *specs = sys.argv[1:]
rounds = int(rounds)
arms = [s.split("=", 1) for s in specs]
assert len(arms) >= 2 and all(len(a) == 2 for a in arms), __doc__
names = [a for a, _ in arms]
assert len(set(names)) == len(names), "arm names must differ"
if not vm_pages:
    assert ctypes.CDLL(None).prctl(41, 1, 0, 0, 0) == 0  # PR_SET_THP_DISABLE, inherited
rows = []
with open(out, "a") as f:
    for r in range(-warmup, rounds):
        sysfs = thp_sys()
        busy, waited = busy_cpus(), 0.0
        while busy > max_busy and waited < 120:
            time.sleep(2)
            waited += 2.5
            busy = busy_cpus()
        for pos, i in enumerate(arm_order(r, len(arms)) if r >= 0 else range(len(arms))):
            name, exe = arms[i]
            p = subprocess.run([exe, file, workers, str(calls)], check=True, capture_output=True, text=True)
            for line in p.stdout.splitlines():
                row = json.loads(line) | {
                    "arm": name, "exe": exe, "round": r, "pos": pos, "file": Path(file).name,
                    "busy_before": round(busy, 3), "gate_wait_s": waited, "warmup": r < 0,
                    "vm_pages": vm_pages, "thp_sys": sysfs,
                }
                rows.append(row)
                f.write(json.dumps(row) + "\n")
        f.flush()
hashes = {x["hash"] for x in rows}
assert len(hashes) == 1, f"outputs differ: {hashes}"
assert expect is None or hashes == {expect}, f"hash {hashes} != expected {expect}"
assert not any(x["fell_back"] for x in rows), "a call fell back to production"
assert all(x["thp_enabled"] == (1 if vm_pages else 0) or x["thp_enabled"] == -1 for x in rows), "THP state"
states = {x["thp_sys"] for x in rows}
if len(states) > 1:
    print(f"WARNING: the machine's THP switches changed during the run: {sorted(states)}", file=sys.stderr)
timed = [x for x in rows if not x["warmup"]]
print(f"{Path(file).name} workers {workers} rounds {rounds} pages {'vm-default' if vm_pages else '4k'} "
      f"hash {hashes.pop()} {' | '.join(sorted(states))}")
for lap, sel in (("first", lambda x: x["call"] == 0), ("later", lambda x: x["call"] > 0)):
    if lap == "later" and calls == 1:
        continue
    by = {n: {} for n in names}
    for x in timed:
        if sel(x):
            by[x["arm"]].setdefault(x["round"], []).append(x)
    pick = lambda n, r, k: st.median(y[k] for y in by[n][r])  # noqa: E731
    cpu = lambda n, r: pick(n, r, "user_ms") + pick(n, r, "sys_ms")  # noqa: E731
    ref = names[0]
    for n in names:
        rs = sorted(set(by[n]) & set(by[ref]))
        med = lambda k: st.median(pick(n, r, k) for r in rs)  # noqa: E731
        line = (f"  {lap:5} {n:10} ms {med('ms'):8.2f} user {med('user_ms'):8.1f} sys {med('sys_ms'):7.1f} "
                f"minflt {med('minflt'):8.0f} free {med('free_ms'):6.2f} rss {med('maxrss_kib') / 1024:6.0f} MiB")
        if n != ref:
            g = paired_ratio_ci([pick(n, r, "ms") for r in rs], [pick(ref, r, "ms") for r in rs])
            c = paired_ratio_ci([cpu(n, r) for r in rs], [cpu(ref, r) for r in rs])
            wins = sum(pick(n, r, "ms") < pick(ref, r, "ms") for r in rs)
            sd = st.stdev(math.log(pick(n, r, "ms") / pick(ref, r, "ms")) for r in rs)
            line += (f"  wall {g[0]:.4f} [{g[1]:.4f}, {g[2]:.4f}] cpu {c[0]:.4f} [{c[1]:.4f}, {c[2]:.4f}] "
                     f"wins {wins}/{len(rs)} sd(log) {sd * 100:.2f}%")
        print(line)
