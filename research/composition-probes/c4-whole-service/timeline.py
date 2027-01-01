"""Check block ownership, exact coverage and per-stage thread clocks for one C4 call."""

import gzip
import itertools
import statistics
from collections import Counter, defaultdict
from dataclasses import dataclass

from evidence import TARGET, D, read

PHASES = ("front", "rank", "induction", "wire", "edit", "chase", "spell", "crc", "misc", "other")
REF = defaultdict(dict)
LENGTHS = defaultdict(dict)
for row in read(D / "visits.tsv"):
    REF[row["case"]][int(row["place"])] = {k: int(v) for k, v in row.items() if k != "case"}
for row in read(D / "lengths.tsv"):
    LENGTHS[row["corpus"]][int(row["block"])] = int(row["bytes"])


@dataclass(slots=True)
class Event:
    tid: str
    t: int
    cpu: int
    arg: int
    crc: int
    volume: int
    calls: int


def cost(a, b):
    assert a.tid == b.tid and b.cpu >= a.cpu and b.t >= a.t
    return b.cpu - a.cpu


def pct(items, q):
    ordered = sorted(items)
    return ordered[round((len(ordered) - 1) * q)] if ordered else 0


def parse(path, name, extra, prep):
    """Timers are ns. A worker running an independent finish can differ from the planner."""
    blocks = defaultdict(dict)
    current = {}
    marks = {}
    enter, exit = {}, {}
    waits = {}
    nap = 0
    touched = {}
    prep_cpu = 0
    sleeps = 0
    allocations = []
    with gzip.open(path, "rt") as src:
        for line in src:
            tid, t, cpu, kind, arg, crc, volume, calls = line.split()
            e = Event(tid, int(t), int(cpu), int(arg), int(crc), int(volume), int(calls))
            if kind in (
                "start",
                "empty",
                "scan",
                "scanned",
                "reserved",
                "prepare",
                "prepared",
                "epoch",
                "joined",
                "shrink",
                "return",
            ):
                assert kind not in marks, (path, kind)
                marks[kind] = e
            elif kind == "touch":
                touched[tid] = e
            elif kind == "touched":
                prep_cpu += cost(touched.pop(tid), e)
            elif kind == "enter":
                assert tid not in enter
                enter[tid] = e
            elif kind == "exit":
                exit[tid] = e
            elif kind == "sleep":
                assert tid not in waits
                waits[tid] = e
                sleeps += 1
            elif kind == "wake":
                nap += e.t - waits.pop(tid).t
            else:
                if kind in ("job", "finish"):
                    current[tid] = e.arg
                block = e.arg if kind in ("carve", "direct") else current[tid]
                if kind in ("carve", "direct"):
                    allocations.append((e.t, block))
                if kind in ("done", "finished", "direct", "submit"):
                    assert block == e.arg
                assert kind not in blocks[block], (path, block, kind)
                blocks[block][kind] = e
    assert not waits and not touched and enter.keys() == exit.keys()
    n = marks["scanned"].arg
    w = marks["epoch"].arg
    assert n == marks["joined"].arg == len(blocks) == len(LENGTHS[name])
    assert w == len(enter)
    assert [i for t, i in sorted(allocations)] == list(range(n))
    assert set(REF[name]) == {i for i, r in blocks.items() if "rank" in r}
    assert ("prepare" in marks) == bool(prep)
    prepare = marks["prepared"].t - marks["prepare"].t if prep else 0
    assert not prep or marks["prepare"].arg == marks["shrink"].arg
    service = []
    full = Counter()
    pending = []
    backlog = []
    tails = []
    by_worker = Counter()
    for i in range(n):
        r = blocks[i]
        is_rank = i in REF[name]
        direct = "direct" in r
        assert direct == ("done" in r) == ("carve" not in r)
        assert direct or r["submit"].t <= r["carve"].t <= r["finish"].t <= r["finished"].t
        assert direct or r["submit"].t >= r["queued"].t
        assert not direct or r["edited"].t <= r["direct"].t <= r["chase"].t
        if not direct:
            pending.append(r["carve"].t - r["submit"].t)
            backlog.append(r["finish"].t - r["carve"].t)
        elif r["attempt"].t > r["direct"].t:
            raise AssertionError((path, i))
        start = r["job"]
        end = r["done"] if direct else r["queued"]
        plan = cost(start, end)
        write = 0 if direct else cost(r["finish"], r["finished"])
        by_worker[start.tid] += plan
        if not direct:
            by_worker[r["finish"].tid] += write
        d = dict.fromkeys(PHASES, 0)
        width = 0
        again = added = 0
        count_crc = 0
        volume = 0
        if "chase" in r:
            width = r["chase"].arg
            assert (width == 512) == direct
            assert ("again" in r) == bool(extra)
            assert not extra or r["again"].arg == r["chased"].arg
            if extra:
                again = cost(r["again"], r["chased"])
                added = cost(r["chase"], r["again"])
        if is_rank:
            g = REF[name][i]
            assert g["m"] == r["rank"].arg == r["chased"].arg
            assert g["n"] == r["wired"].arg
            assert r["edited"].arg == LENGTHS[name][i]
            assert direct == ("defer" not in r)
            d["front"] = cost(start, r["read"])
            d["rank"] = cost(r["read"], r["induce"])
            d["induction"] = cost(r["induce"], r["wire"])
            d["wire"] = cost(r["wire"], r["wired"])
            d["edit"] = cost(r["edit"], r["edited"])
            d["chase"] = cost(r["chase"], r["chased"])
            wa, wb = (r["chased"], r["done"]) if direct else (r["finish"], r["finished"])
            count_crc = wb.calls - wa.calls
            volume = wb.volume - wa.volume
            assert volume == LENGTHS[name][i], (path, i, volume)
            d["crc"] = wb.crc - wa.crc
            d["spell"] = cost(wa, wb) - d["crc"]
            d["misc"] = plan + write - sum(d.values())
        else:
            assert not direct
            d["other"] = plan + write
        assert min(d.values()) >= 0 and sum(d.values()) == plan + write
        if not direct:
            assert r["queued"].arg == LENGTHS[name][i]
        finish = end if direct else r["finished"]
        active = end.t - start.t + (0 if direct else finish.t - r["finish"].t)
        wall_added = r["again"].t - r["chase"].t if extra and width else 0
        # Count overlap in completions separately from intervals when workers sleep.
        carve = r["direct"].t if direct else r["carve"].t
        tails.append(finish.t)
        x = dict(
            i=i,
            size=LENGTHS[name][i],
            rank_path=int(is_rank),
            direct=int(direct),
            bands=r["wire"].arg if is_rank else 0,
            page_codes=width,
            again=again,
            added=added,
            plan=plan,
            active=active,
            wall_added=wall_added,
            carve=carve,
            moved=int(start.tid != finish.tid),
            write=write,
            total=plan + write,
            crc_calls=count_crc,
            crc_bytes=volume,
            beside=int(r.get("lane", None) is not None and bool(r["lane"].arg)),
            job_ns=start.t,
            end_ns=finish.t,
            carve_wait=0 if direct else pending[-1],
            ready_wait=0 if direct else backlog[-1],
            claim=cost(start, r["attempt"]) if is_rank else plan,
            **d,
        )
        service.append(x)
        full.update(d)
        for k in (
            "direct",
            "rank_path",
            "bands",
            "again",
            "added",
            "active",
            "wall_added",
            "moved",
            "crc_calls",
            "crc_bytes",
            "beside",
            "total",
        ):
            full[k] += x[k]
    assert sum(x["size"] for x in service) == marks["shrink"].arg
    work = sum(cost(enter[tid], exit[tid]) for tid in enter)
    assert work >= full["total"] == sum(by_worker.values())
    full["w"] = w
    assert full["active"] <= w * (marks["joined"].t - marks["epoch"].t)
    assert full["added"] < full["total"]
    for k in ("chase", "spell", "crc", "total"):
        for route in ("dir", "pend"):
            full[k + "_" + route] = sum(
                r[k] for r in service if r["rank_path"] and bool(r["direct"]) == (route == "dir")
            )
    full["moved_rank"] = sum(r["moved"] for r in service if r["rank_path"])
    full["late"] = sum(a["end_ns"] > b["end_ns"] for a, b in zip(service, service[1:]))
    full["overtaken"] = sum(
        r["end_ns"] < max0 for r, max0 in zip(service, itertools.accumulate(tails, max))
    )
    full["tail_after_carve"] = max(tails) - service[-1]["carve"]
    full["work"] = work
    full["pool_cpu"] = work - full["total"]
    full["touch_cpu"] = prep_cpu
    full["prepare"] = prepare
    full["scan"] = marks["scanned"].t - marks["scan"].t
    full["epoch"] = marks["joined"].t - marks["epoch"].t
    full["post"] = marks["return"].t - marks["joined"].t
    full["slept"] = nap / w
    full["sleeps"] = sleeps
    full["idle_end"] = sum(max(tails) - min(max(tails), e.t) for e in exit.values()) / w
    full["end_span"] = max(0, max(tails) - min(e.t for e in exit.values()))
    full["spread"] = max(by_worker.values()) - min(by_worker.values())
    full["start_skew"] = max(e.t for e in enter.values()) - min(e.t for e in enter.values())
    full["wait_p95"] = pct(pending, 0.95)
    full["ready_p95"] = pct(backlog, 0.95)
    full["empty"] = marks["empty"].arg
    full["rank_bytes"] = sum(r["size"] for r in service if r["rank_path"])
    full["other_chases"] = sum(1 for r in service if r["page_codes"] and not r["rank_path"])
    full["evac_frames"] = sum(r["page_codes"] == 1024 for r in service)
    full["blocks"] = n
    full["prep_limit"] = marks["reserved"].arg
    for key in ("plan", "total"):
        costs = [r[key] for r in service if r["rank_path"]]
        for p in (50, 95, 99, 100):
            full[f"{key}_p{p}"] = pct(costs, p / 100)
        full[f"{key}_cv"] = statistics.pstdev(costs) / statistics.mean(costs) if costs else 0
    assert full["rank_bytes"] == full["crc_bytes"]
    full["idle_active"] = full["epoch"] - full["active"] / w
    full["cpu_gap"] = full["epoch"] - work / w
    full["clock_min_cost"] = full["empty"] * full["crc_calls"]
    full["clock_events"] = sum(map(len, blocks.values()))
    for k in ("front", "rank", "induction", "wire", "edit", "chase", "spell", "crc"):
        full[k + "_p50"] = pct([r[k] for r in service if r["rank_path"]], 0.5)
        full[k + "_p95"] = pct([r[k] for r in service if r["rank_path"]], 0.95)
    return dict(full), service


if __name__ == "__main__":
    import sys

    r = read(D / "main.tsv")[int(sys.argv[1])]
    print(parse(D / r["trace"], TARGET, int(r["extra"]), int(r["prep"]))[0])
