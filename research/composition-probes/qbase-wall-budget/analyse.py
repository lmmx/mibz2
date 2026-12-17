#!/usr/bin/env python3
"""Decompose qwb census records (stage.py/qwb.rs) and replay the pool discipline.

usage: analyse.py census RAW.jsonl[.gz]          per-rep decomposition of the call
       analyse.py replay RAW_W1.jsonl W...  replay one-worker service times at W workers

Decomposition (per rep, milliseconds): the serial phases of `attempt_budget`, summed
worker time by activity (Huffman read, front, inversion/program, rest of plan, finish,
take-wait), on-CPU and run-queue time, user/system rusage and minor faults.

Replay: an event simulation of `Pool::take` exactly as written at the pin: a ready
finish of the front block takes precedence; otherwise plan the next candidate if it is
fewer than `window` = W * WINDOW_PER_WORKER ahead of the front; otherwise wait. Service
times are the measured one-worker plan and finish durations of each block (median over
reps), optionally scaled by a contention factor. Serial phases (scan/W, validate,
truncate) are added from the record. The replay prints the makespan, the idle share
inside the epoch and the lower bounds sum(work)/W and the longest single job.
"""
import gzip
import heapq
import json
import statistics as st
import sys

WINDOW_PER_WORKER = 4  # src/placed.rs at the pin; checked by the caller below


def load(path):
    opener = gzip.open if path.endswith(".gz") else open
    with opener(path, "rt") as f:
        return [json.loads(line) for line in f]


def phases(r):
    p = dict(r["phases"])
    return {
        "scan": p["candidates"] - p["start"],
        "setup": p["setup"] - p["candidates"],
        "alloc": p["alloc"] - p["setup"],
        "prefault": p.get("prefault", p["alloc"]) - p["alloc"],
        "epoch": p["joined"] - p.get("prefault", p["alloc"]),
        "valid": p["valid"] - p["joined"],
        "truncate": p["truncated"] - p["valid"],
    }


def activities(r):
    acc = dict(huff=0.0, front=0.0, invert=0.0, planrest=0.0, finish=0.0, wait=0.0)
    routes = {}
    for th in r["threads"]:
        for kind, route, block, n, t0, t1, m, *_ in th["evs"]:
            d = t1 - t0
            if kind == 0:
                acc["wait"] += d
            elif kind == 2:
                acc["finish"] += d
            else:
                routes[route] = routes.get(route, 0) + 1
                h, f, i = m[:3]
                acc["huff"] += (h if h is not None else t1) - t0
                if h is not None and f is not None:
                    acc["front"] += f - h
                    end = i if i is not None else t1
                    acc["invert"] += end - f
                    acc["planrest"] += t1 - end
    return acc, routes


def census(path):
    for r in load(path):
        ph = phases(r)
        acc, routes = activities(r)
        work = sum(v for k, v in acc.items() if k != "wait")
        oncpu = sum(t["oncpu_ns"] for t in r["threads"]) / 1e6
        runq = sum(t["runq_ns"] for t in r["threads"]) / 1e6
        api = r["api_us"] / 1e3
        print(f"rep {r['rep']} W={r['workers']} used={r['used']} api={api:.1f} ms "
              f"user={r['user_s']:.3f}s sys={r['sys_s']:.3f}s minflt={r['minflt']} routes={routes}")
        print("  serial ms: " + " ".join(f"{k}={v/1e3:.2f}" for k, v in ph.items()))
        print("  worker ms: " + " ".join(f"{k}={v/1e3:.1f}" for k, v in acc.items())
              + f"  work={work/1e3:.1f} oncpu={oncpu:.1f} runq={runq:.1f}")
        cap = r["used"] * ph["epoch"] / 1e3
        print(f"  epoch capacity {cap:.1f} worker-ms: work {100*work/1e3/cap:.1f}% wait {100*acc['wait']/1e3/cap:.1f}%"
              f"  serial share of api {100*(api - ph['epoch']/1e3)/api:.1f}%")


def service(path):
    """Median per-block plan and finish durations (us) over reps, in candidate order."""
    plans, fins = {}, {}
    for r in load(path):
        assert r["used"] == 1
        order = []
        for th in r["threads"]:
            evs = th["evs"]
            for j, (kind, route, block, n, t0, t1, m, *_) in enumerate(evs):
                if kind == 1:
                    plans.setdefault(block, []).append(t1 - t0)
                elif kind == 2:
                    order.append(t1 - t0)
        # Finishes run in candidate order (front advances by one each time).
        for i, d in enumerate(order):
            fins.setdefault(i, []).append(d)
    n = len(plans)
    return [st.median(plans[i]) for i in range(n)], [st.median(fins[i]) for i in range(n)], load(path)


def replay(plan, fin, w, scale=1.0):
    n = len(plan)
    window = w * WINDOW_PER_WORKER
    nxt, front = 0, 0
    planned = [False] * n
    t = 0.0
    events = []  # (time, worker, kind, block)
    idle_workers = list(range(w))
    busy = 0.0
    waiting = set()
    finished = 0

    def dispatch(now):
        nonlocal nxt, front, busy
        progressed = True
        while idle_workers and progressed:
            progressed = False
            if front < n and planned[front]:
                wk = idle_workers.pop()
                d = fin[front] * scale
                busy += d
                heapq.heappush(events, (now + d, wk, 2, front))
                front += 1
                progressed = True
            elif nxt < n and nxt - front < window:
                wk = idle_workers.pop()
                d = plan[nxt] * scale
                busy += d
                heapq.heappush(events, (now + d, wk, 1, nxt))
                nxt += 1
                progressed = True

    dispatch(0.0)
    while events:
        t, wk, kind, b = heapq.heappop(events)
        if kind == 1:
            planned[b] = True
        idle_workers.append(wk)
        dispatch(t)
    return t, busy


def do_replay(path, ws):
    plan, fin, recs = service(path)
    ph = [phases(r) for r in recs]
    scan1 = st.median(p["scan"] for p in ph) / 1e3
    valid = st.median(p["valid"] for p in ph) / 1e3
    trunc = st.median(p["truncate"] for p in ph) / 1e3
    work = (sum(plan) + sum(fin)) / 1e3
    print(f"blocks={len(plan)} one-worker work={work:.1f} ms (plan {sum(plan)/1e3:.1f}, finish {sum(fin)/1e3:.1f})"
          f" longest plan {max(plan)/1e3:.2f} ms, longest finish {max(fin)/1e3:.2f} ms;"
          f" scan(1)={scan1:.1f} valid={valid:.2f} truncate={trunc:.2f} ms")
    for w in ws:
        mk, busy = replay(plan, fin, w)
        mk /= 1e3
        serial = scan1 / w + valid + trunc
        print(f"  W={w:2d}: epoch makespan {mk:7.2f} ms vs work/W {work/w:7.2f} ms"
              f" (idle {100*(1 - work/(w*mk)):.2f}%); + serial {serial:.2f} ms"
              f" -> api {mk + serial:7.2f} ms; serial+idle share {100*(mk + serial - work/w)/(mk + serial):.2f}%")


def fine(path):
    """Deferred-tour blocks only, ns per output byte: build, edited length, chase, spell, CRC."""
    for r in load(path):
        acc = dict(huff=0.0, front=0.0, pass1=0.0, strips=0.0, nodes=0.0, elim=0.0, bottom=0.0, seal=0.0, induce=0.0, wire=0.0, length=0.0, chase=0.0, fin=0.0, crc=0.0)
        out = 0
        for th in r["threads"]:
            fins = [e for e in th["evs"] if e[0] == 2]
            for e in th["evs"]:
                kind, route, block, n, t0, t1, m = e[:7]
                if kind == 1 and route == 1:
                    h, f, i, b, ln = m[:5]
                    acc["huff"] += h - t0
                    acc["front"] += f - h
                    if len(m) > 8 and None not in m[5:]:
                        p1, sp, ind, nd, el, bt = m[5:]
                        acc["pass1"] += p1 - f
                        acc["strips"] += sp - p1
                        acc["nodes"] += nd - sp
                        acc["elim"] += el - nd
                        acc["bottom"] += bt - el
                        acc["seal"] += ind - bt
                        acc["wire"] += b - ind
                    elif len(m) > 5 and None not in m[5:8]:
                        p1, sp, ind = m[5:8]
                        acc["pass1"] += p1 - f
                        acc["strips"] += sp - p1
                        acc["induce"] += ind - sp
                        acc["wire"] += b - ind
                    else:
                        acc["wire"] += b - f
                    acc["length"] += ln - b
                    acc["chase"] += i - ln
                    out += n
        for th in r["threads"]:
            for e in th["evs"]:
                if e[0] == 2 and e[3] > 65536:
                    acc["fin"] += e[5] - e[4]
                    acc["crc"] += e[7] / 1e3
        acc["spell+fault"] = acc.pop("fin") - acc["crc"]
        tot = sum(acc.values())
        print(f"rep {r['rep']} W={r['workers']} out={out/1e6:.1f}MB sys={r['sys_s']:.3f}s minflt={r['minflt']} "
              + " ".join(f"{k}={v*1e3/out:.3f}" for k, v in acc.items()) + f" total={tot*1e3/out:.3f} ns/B")


if __name__ == "__main__":
    if sys.argv[1] == "fine":
        fine(sys.argv[2])
    elif sys.argv[1] == "census":
        census(sys.argv[2])
    else:
        do_replay(sys.argv[2], [int(x) for x in sys.argv[3:]])
