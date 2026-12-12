"""Adversary search over second parent moves on one failing branch (driver for deeper.py).

For branch (FIRST, K): for every legal, useful second parent query A, look for one outcome OI
such that the reader cannot rescue the branch: plain parent-first fails AND, for every legal
child query Q, some child outcome GI fails. A second move A is 'refuted' when such an OI is
found. Every case runs as a subprocess with its own timeout; four at a time.
"""
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path
from runpy import run_path
import os

os.environ["FAIR"] = "1"
HERE = Path(__file__).resolve().parent
G = run_path(str(HERE.parent / "two-level" / "parent_game.py"), run_name="lib")
OBSERVE = G["J"]["OBSERVE"]
PARENTS, pobs = G["PARENTS"], G["pobs"]
FIRST, K = int(sys.argv[1]), int(sys.argv[2])
EX = ThreadPoolExecutor(int(os.environ.get("THREADS", "4")))
CHILDREN = list(product((0, 1), repeat=16))


def run(*args):
    try:
        out = subprocess.run([sys.executable, str(HERE / "deeper.py"), *map(str, args)],
                             capture_output=True, text=True, timeout=900).stdout
    except subprocess.TimeoutExpired:
        return None, f"TIMEOUT {args}"
    line = next((l for l in out.splitlines() if l.startswith("RESULT")), "ERROR " + out[-300:])
    return (line.split()[7] == "True") if line.startswith("RESULT") else None, line


def branch_state():
    keys = sorted({pobs(p, FIRST) for p in PARENTS})
    key = keys[K]
    m1 = [i for i in range(len(PARENTS)) if pobs(PARENTS[i], FIRST) == key]
    paid = sum(1 << r for r in range(key[2], key[3] + 1))
    return m1, paid, {key[3] + 1}


m1, paid1, succ1 = branch_state()
ONLY = os.environ.get("ONLY_A")
log = open(HERE / f"deeper_{FIRST}_{K}{'' if ONLY is None else '_A' + ONLY}.txt", "w")
refuted_all = True
for A in sorted(G["GP"] | succ1):
    if A >= 8 or paid1 >> A & 1 or (ONLY is not None and A != int(ONLY)):
        continue
    groups = {}
    for i in m1:
        groups.setdefault(pobs(PARENTS[i], A), []).append(i)
    order = sorted(range(len(groups)), key=lambda oi: -len(groups[sorted(groups)[oi]]))
    refuted = False
    for OI in order:
        key = sorted(groups)[OI]
        targets = {0} | {2 * r + (key[0] if r == A else key[1]) for r in range(key[2], key[3] + 1)}
        k1 = sorted({pobs(p, FIRST) for p in PARENTS})[K]
        targets |= {2 * r + (k1[0] if r == FIRST else k1[1]) for r in range(k1[2], k1[3] + 1)}
        pf_ok, line = run(FIRST, K, A, OI, -1, 0)
        print(line, file=log, flush=True)
        if pf_ok is not False:
            continue  # reader survives (or undecided) at this outcome; try another outcome
        all_q_fail = True
        for Q in sorted(targets):
            cg = {}
            for c in CHILDREN:
                cg.setdefault(OBSERVE(c, Q), 0)
                cg[OBSERVE(c, Q)] += 1
            gorder = sorted(range(len(cg)), key=lambda gi: -cg[sorted(cg)[gi]])
            futs = [EX.submit(run, FIRST, K, A, OI, Q, GI) for GI in gorder]
            res = [f.result() for f in futs]
            for ok, line in res:
                print(line, file=log, flush=True)
            if not any(ok is False for ok, _ in res):
                all_q_fail = False
                break
        if all_q_fail:
            refuted = True
            print(f"SECOND MOVE {A}: refuted at outcome {key}", file=log, flush=True)
            break
    if not refuted:
        refuted_all = False
        print(f"SECOND MOVE {A}: NOT refuted", file=log, flush=True)
print(f"BRANCH {FIRST} {K}: every second parent move refuted (with or without one child query): {refuted_all}", file=log, flush=True)
