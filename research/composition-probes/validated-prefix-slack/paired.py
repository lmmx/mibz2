"""Propagate paired timestamp differences through two observed histories."""

import argparse
import gzip
import hashlib
import json
import tarfile
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
from statistics import median

HISTORY = "cb5c1741d74b5204d3ebf88fc4e7ae77a5556d8d22045f6926abdb755b06d976"
TOUR = "392771e38d849b5442dd2551858b40c79065a900"
N = 1724
W = 32
WORKERS = {f"mibz2-{i}" for i in range(8)}
SCAN = "mibz2-scan"
MS = 1_000_000


def require(ok, message):
    """Reject invalid records, even with assertions disabled."""
    if not ok:
        raise ValueError(message)


@dataclass
class Job:
    """Observed stamps for one block, with two nested elapsed spans."""

    wait: int
    slot: int
    inp: int
    issue: int
    prev: int | None
    start: int
    end: int
    publish: int
    request: int
    taken: int
    fold: int = 0
    post: int | None = None
    received: int | None = None


@dataclass
class Trace:
    """A realised schedule in input order."""

    jobs: list[Job]
    final_request: int
    endpoint: int


def marks(lines):
    """Read the pending symbol experiment's archived trace format."""
    for line in lines:
        name, kind, i, t, _, _ = line.split()
        yield name, kind, int(i), int(t)


def historic(timeline):
    """Read the oracle crossing timeline's trace format."""
    for thread in timeline:
        for t, kind, i, _, _ in thread["marks"]:
            yield thread["name"], kind, i, t


def unpack(events, tour):
    """Validate the realised graph without interleaving different thread clocks."""
    last = defaultdict(int)
    issues = []
    slots = []
    waits = []
    inputs = defaultdict(int)
    inp = None
    requests = []
    takes = []
    folds = []
    ends = []
    ret = None
    received = {}
    active = {}
    prior = {}
    prev = {}
    worker_marks = defaultdict(dict)
    inner = {"InvertStart", "InvertEnd", "OpenPass1End"}
    for name, kind, i, t in events:
        require(t >= last[name], "thread clock")
        last[name] = t
        if name == SCAN:
            if kind == "SlotWait":
                require(len(issues) == len(waits) == len(slots) and inp is None, "slot wait")
                waits.append(t)
            elif kind == "SlotGot":
                require(len(waits) == len(slots) + 1, "slot got")
                slots.append(t)
            elif kind == "InputWait":
                require(inp is None and len(slots) == len(issues) + 1, "input start")
                inp = t
            elif kind in ("InputGot", "InputEnd"):
                require(inp is not None, "input end")
                inputs[len(issues)] += t - inp
                inp = None
            elif kind == "Issued":
                require(inp is None and len(issues) == i == len(slots) - 1, "issue order")
                issues.append(t)
        elif name == "main":
            if kind == ("Request" if tour else "ReadWait"):
                require(len(requests) == len(takes) and (not tour or i == len(takes)), "request")
                requests.append(t)
            elif kind == "Taken":
                require(len(takes) == i == len(requests) - 1, "take order")
                takes.append(t)
            elif kind == "FoldStart":
                require(i == len(folds) == len(ends) == len(takes) - 1, "fold order")
                folds.append(t)
            elif kind == "FoldEnd":
                require(i == len(ends) == len(folds) - 1, "fold end")
                ends.append(t)
            elif kind == "Return":
                require(i == N and ret is None and len(requests) == N + 1, "return")
                ret = t
        elif name in WORKERS:
            if kind == "JobGot":
                require(name not in active and i not in received and 0 <= i < N, "job")
                require(prior.get(name, -1) < i, "worker order")
                received[i] = t
                active[name] = i
                prev[i] = prior.get(name)
            elif kind in inner or kind in ("DecodeStart", "DecodeEnd", "Ready"):
                require(name in active, "orphan worker mark")
                if kind in inner:
                    require(tour and i == 2**64 - 1, "inner mark")
                    i = active[name]
                require(active[name] == i and kind not in worker_marks[i], "job association")
                worker_marks[i][kind] = t
                if kind == "Ready":
                    prior[name] = active.pop(name)
        else:
            raise ValueError("unknown thread")
    require(len(slots) == len(waits) == len(requests) == N + 1 and inp is None, "incomplete")
    require(len(issues) == len(received) == len(takes) == N and not active, "job count")
    require(set(prior) == WORKERS, "worker set")
    require(not tour or (len(ends) == len(folds) == N and ret is not None), "caller")
    jobs = []
    for i in range(N):
        m = worker_marks[i]
        start, end = m["DecodeStart"], m["DecodeEnd"]
        require(issues[i] <= received[i] <= start <= end <= m["Ready"], "worker order")
        post = None
        if tour:
            require(start <= m["InvertStart"] <= m["InvertEnd"] <= end, "inverse span")
            if "OpenPass1End" in m:
                require(m["InvertStart"] <= m["OpenPass1End"] <= m["InvertEnd"], "post span")
                post = m["InvertEnd"] - m["OpenPass1End"]
            require(takes[i] <= folds[i] <= ends[i] <= requests[i + 1], "caller order")
        jobs.append(
            Job(
                waits[i],
                slots[i],
                inputs[i],
                issues[i],
                prev[i],
                start,
                end,
                m["Ready"] if tour else end,
                requests[i],
                takes[i],
                ends[i] - folds[i] if tour else 0,
                post,
                received[i],
            )
        )
    require(not tour or sum(j.post is not None for j in jobs) == 932, "marked set size")
    return Trace(jobs, requests[N], ret if tour else requests[N])


@dataclass
class Node:
    """Two stamps, predecessor shares and signed local differences, in ns."""

    x: int
    y: int
    parents: tuple
    local: dict
    switch: bool = False

    @property
    def delta(self):
        """Return the observed change in timestamp."""
        return self.x - self.y


def rank_weights(lines, rank):
    """Allocate the positive part of a descending order statistic.

    Lines are (x,y) offsets from issue at the two endpoints. For each
    distinct line, sweep from y to x through crossings with the others,
    maintaining the number strictly above. Equal lines share their time.
    Everything left over belongs to issue, including persistent zero.
    """
    require(rank > 0, "rank")
    groups = defaultdict(list)
    for i, (x, y) in enumerate(lines):
        if max(x, y) > 0:
            groups[x, y].append(i)
    weights = [0.0] * len(lines)
    if sum(map(len, groups.values())) < rank:
        return weights
    for (x, y), group in groups.items():
        left = -y / (x - y) if y < 0 else 0.0
        right = y / (y - x) if x < 0 else 1.0
        crossings = []
        above = 0
        for (a, b), other in groups.items():
            u, v = a - x, b - y
            n = len(other)
            if v > 0 or (v == 0 and u > 0):
                above += n
            if u * v < 0:
                crossings.append((v / (v - u), n if u > 0 else -n))
        length = last = 0.0
        for t, change in sorted(crossings) + [(1.0, 0)]:
            if above < rank <= above + len(group):
                length += max(0.0, min(right, t) - max(left, last))
            above += change
            last = t
        for i in group:
            weights[i] = length / len(group)
    require(0 <= sum(weights) <= 1 + 1e-12, "rank shares")
    return weights


class Graph:
    """Topological list of events with the origin at index zero."""

    def __init__(self):
        self.nodes = [Node(0, 0, (), {})]
        self.routes = []

    def add(self, v):
        """Check the difference identity as each event is built."""
        incoming = sum(self.nodes[i].delta * w for i, w in v.parents)
        require(abs(v.delta - incoming - sum(v.local.values())) < 1e-3, "local identity")
        self.nodes.append(v)
        return len(self.nodes) - 1

    def move(self, p, x, y, **spans):
        """Keep observed elapsed changes on the receiving node."""
        require(all(min(a, b) >= 0 for a, b in spans.values()), "negative interval")
        base = self.nodes[p]
        require(
            x == base.x + sum(a for a, _ in spans.values())
            and y == base.y + sum(b for _, b in spans.values()),
            "span decomposition",
        )
        return self.add(Node(x, y, ((p, 1.0),), {k: a - b for k, (a, b) in spans.items()}))

    def join(self, p, q):
        """Allocate a max change by integrating its slope along the segment."""
        a, b = self.nodes[p], self.nodes[q]
        u, v = a.x - b.x, a.y - b.y
        if u == v:
            w = 0.5 if u == 0 else float(u > 0)
        else:
            w = (max(u, 0) - max(v, 0)) / (u - v)
        require(0 <= w <= 1, "join slope")
        return self.add(Node(max(a.x, b.x), max(a.y, b.y), ((p, w), (q, 1 - w)), {}))

    def capacity(self, issue, pubs, rank):
        """No earlier receipt than issue and the rank-th latest older completion."""
        clock = self.nodes[issue]
        lines = [(self.nodes[p].x - clock.x, self.nodes[p].y - clock.y) for p in pubs]
        weights = rank_weights(lines, rank)
        shares = [(p, w) for p, w in zip(pubs, weights, strict=True) if w > 0]
        shares.append((issue, max(0.0, 1.0 - sum(weights))))
        x, y = clock.x, clock.y
        if len(pubs) >= rank:
            x += max(0, sorted(a for a, b in lines)[-rank])
            y += max(0, sorted(b for a, b in lines)[-rank])
        return self.add(Node(x, y, tuple(shares), {}))

    def free(self, p, q):
        """A different predecessor is a change in assignment, not service."""
        if p == q:
            return p
        a, b = self.nodes[p], self.nodes[q]
        change = (a.x + a.y - b.x - b.y) / 2
        return self.add(Node(a.x, b.y, ((p, 0.5), (q, 0.5)), {"assignment": change}, True))

    def bounds(self, keys):
        """Extrema for non-assignment terms over any mix at every switch."""
        require("assignment" not in keys, "switch residual varies with mixture")
        lo, hi = [], []
        for v in self.nodes:
            own = sum(v.local.get(k, 0) for k in keys)
            if v.switch:
                lo.append(own + min(lo[p] for p, _ in v.parents))
                hi.append(own + max(hi[p] for p, _ in v.parents))
            else:
                lo.append(own + sum(w * lo[p] for p, w in v.parents))
                hi.append(own + sum(w * hi[p] for p, w in v.parents))
        return lo[-1], hi[-1]

    def account(self):
        """Propagate terminal weight back to all local changes."""
        weighted, raw = defaultdict(float), defaultdict(float)
        flow = [0.0] * len(self.nodes)
        flow[-1] = 1.0
        for i in reversed(range(len(self.nodes))):
            v = self.nodes[i]
            for p, w in v.parents:
                flow[p] += flow[i] * w
            for k, d in v.local.items():
                weighted[k] += d * flow[i]
                raw[k] += d
        require(abs(flow[0] - 1) < 1e-9, "lost terminal weight")
        endpoint = self.nodes[-1].delta
        require(abs(sum(weighted.values()) - endpoint) < 1, "terminal identity")
        tracks = {"caller": [], "reuse": []}
        early = 0
        for pub, gate, hidden in self.routes:
            caller = flow[gate] * self.nodes[gate].parents[1][1]
            reuse = flow[pub] - caller
            require(min(caller, reuse) >= -1e-10, "route")
            early += hidden and reuse > 1e-12
            for key, w in (("caller", caller), ("reuse", reuse)):
                local = self.nodes[pub].local
                tracks[key].append((w, w * (local["other"] + local["post"]), w * local["post"]))
        bands = {}
        for label, keys in (
            ("scan", ("scan",)),
            ("service", ("other", "post")),
            ("post", ("post",)),
        ):
            lo, hi = self.bounds(keys)
            central = sum(weighted[k] for k in keys)
            require(lo - 1e-3 <= central <= hi + 1e-3, "mixture bracket")
            bands[label] = {"min_ms": lo / MS, "max_ms": hi / MS, "width_ms": (hi - lo) / MS}
        routes = {}
        for key, xs in tracks.items():
            mass, service, post = map(sum, zip(*xs, strict=True))
            routes[key] = dict(mass=mass, service_ms=service / MS, post_ms=post / MS)
        return dict(
            endpoint_ms=endpoint / MS,
            local_ms={k: v / MS for k, v in raw.items()},
            terminal_ms={k: v / MS for k, v in weighted.items()},
            bands=bands,
            routes=routes,
            switches=sum(v.switch for v in self.nodes),
            early_with_reuse=early,
        )


def graph(x, y, window=W, capacity=None):
    """Use the two observed schedules, preserving each predecessor identity."""
    require(window > 0 and x.jobs and len(x.jobs) == len(y.jobs), "dimensions")
    g = Graph()
    issue = take = 0
    pubs, takes = [], []
    for i, (a, b) in enumerate(zip(x.jobs, y.jobs, strict=True)):
        require((a.post is None) == (b.post is None), "marked set")
        require(all(j.prev is None or 0 <= j.prev < i for j in (a, b)), "prior identity")
        last = g.nodes[issue]
        wait = g.move(issue, a.wait, b.wait, send_gap=(a.wait - last.x, b.wait - last.y))
        gate = g.join(wait, takes[i - window] if i >= window else 0)
        start = g.nodes[gate]
        issue = g.move(
            gate,
            a.issue,
            b.issue,
            slot_extra=(a.slot - start.x, b.slot - start.y),
            input=(a.inp, b.inp),
            scan=(a.issue - a.slot - a.inp, b.issue - b.slot - b.inp),
        )
        p, q = (pubs[j.prev] if j.prev is not None else 0 for j in (a, b))
        if capacity is None:
            receive = g.join(issue, g.free(p, q))
        else:
            receive = g.capacity(issue, pubs[max(0, i - window + 1) :], capacity)
        # Neither the assigned predecessor nor rank has to be later than
        # the other. Both are necessary before the recorded FIFO receipt.
        first = g.nodes[receive]
        for job, gate in ((a, first.x), (b, first.y)):
            require(job.received is None or gate <= job.received <= job.start, "receipt order")
        pub = g.move(
            receive,
            a.publish,
            b.publish,
            dispatch=(a.start - first.x, b.start - first.y),
            other=(a.end - a.start - (a.post or 0), b.end - b.start - (b.post or 0)),
            post=(a.post or 0, b.post or 0),
            publish=(a.publish - a.end, b.publish - b.end),
        )
        pubs.append(pub)
        request = turn(
            g,
            take,
            a.request,
            b.request,
            x.jobs[i - 1] if i else None,
            y.jobs[i - 1] if i else None,
        )
        deliver = g.join(request, pub)
        first = g.nodes[deliver]
        take = g.move(deliver, a.taken, b.taken, take_extra=(a.taken - first.x, b.taken - first.y))
        takes.append(take)
        g.routes.append((pub, deliver, a.publish < a.request and b.publish < b.request))
    final = turn(g, take, x.final_request, y.final_request, x.jobs[-1], y.jobs[-1])
    g.move(
        final,
        x.endpoint,
        y.endpoint,
        tail=(x.endpoint - x.final_request, y.endpoint - y.final_request),
    )
    return g


def turn(g, take, x, y, a, b):
    """Separate measured fold from the remaining inter-request gap."""
    last = g.nodes[take]
    f, h = (a.fold, b.fold) if a else (0, 0)
    return g.move(take, x, y, fold=(f, h), turn=(x - last.x - f, y - last.y - h))


def paired(a, b, capacity=None):
    """Check direction invariance before reporting the forward pair."""
    x = graph(a, b, capacity=capacity).account()
    y = graph(b, a, capacity=capacity).account()

    def opposite(u, v):
        require(abs(u + v) < 1 / MS, "pair reversal")

    opposite(x["endpoint_ms"], y["endpoint_ms"])
    for field in ("terminal_ms", "local_ms"):
        for k, v in x[field].items():
            opposite(v, y[field][k])
    for k, r in x["routes"].items():
        s = y["routes"][k]
        require(abs(r["mass"] - s["mass"]) < 1e-8, "route reversal")
        for m in ("service_ms", "post_ms"):
            opposite(r[m], s[m])
    for k, r in x["bands"].items():
        s = y["bands"][k]
        opposite(r["min_ms"], s["max_ms"])
        opposite(r["max_ms"], s["min_ms"])
    return x


def summary(rows):
    """Keep whole rounds, with the prespecified precision criterion."""
    widths = {}
    for name in ("scan", "service", "post"):
        w = [row["bands"][name]["width_ms"] for row in rows]
        n = sum(d < 5 for d in w)
        widths[name] = dict(
            median_ms=median(w),
            below_5ms=n,
            resolved=median(w) < 5 and n >= {12: 8, 4: 3}[len(rows)],
        )
    return dict(widths=widths, pairs=rows)


def comparison(pairs, fifo, marked):
    """Report a capacity sensitivity separately, keeping the original account."""

    def run(capacity):
        return [dict(round=r, **paired(a, b, capacity)) for r, a, b in pairs]

    rows = run(None)
    if not fifo:
        result = summary(rows)
        if not marked:
            del result["widths"]["post"]
        return result
    other = run(8)
    components = {"scan": ("scan",), "service": ("other", "post")}
    if marked:
        components["post"] = ("post",)
    stability = {}
    for label, keys in components.items():
        diff = [
            abs(sum(a["terminal_ms"][k] - b["terminal_ms"][k] for k in keys))
            for a, b in zip(rows, other, strict=True)
        ]
        n = sum(x < 5 for x in diff)
        stability[label] = dict(
            median_abs_ms=median(diff),
            below_5ms=n,
            stable=median(diff) < 5 and n >= {12: 8, 4: 3}[len(rows)],
        )
    for row in other:
        del row["bands"], row["switches"]
    return dict(stability=stability, pairs=other)


def calibrate(path, fifo=False):
    """Read only the pinned archive, without extracting any paths."""
    require(hashlib.sha256(path.read_bytes()).hexdigest() == HISTORY, "archive SHA-256")
    grid = {}
    with tarfile.open(path, "r:gz") as ar:
        for row in map(json.loads, ar.extractfile("run-20261207T090829Z/raw_runs.jsonl")):
            if row["arm"] not in ("Ca0nLt", "SCa0nLt"):
                continue
            c = row["child"]
            key = row["round"], row["arm"]
            require(
                key not in grid
                and c["arm"] == key[1]
                and c["traced"]
                and (row["rc"], row["timed_out"], c["termination"]) == (0, False, "success")
                and (c["blocks"], c["window"], c["threads"], c["out"]) == (N, W, 8, 838800784)
                and c["hash"] == "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf",
                "grid",
            )
            grid[key] = unpack(historic(c["timeline"]), False)
    require(len(grid) == 24, "round count")
    pairs = [(r, grid[r, "Ca0nLt"], grid[r, "SCa0nLt"]) for r in range(12)]
    return comparison(pairs, fifo, False)


def symbol(path, r):
    """Read all four cells of one traced round, checking the same job set."""
    by = {}
    sets = set()
    for cell in ("LC", "LT", "RC", "RT"):
        with gzip.open(path / f"{r}-{cell}.gz", "rt") as src:
            tr = unpack(marks(src), True)
        sets.add(tuple(i for i, j in enumerate(tr.jobs) if j.post is not None))
        by[cell] = tr
    require(len(sets) == 1, "marked set")
    return {mode: (r, by[mode + "C"], by[mode + "T"]) for mode in ("L", "R")}


def tour(path, fifo=False):
    """Use only after verifying the receipt, archive and exact frozen rescore."""
    require((path / "commit.txt").read_text().strip() == TOUR, "pin")
    score = json.loads((path / "outcome.txt").read_text())
    require(
        "trace_withheld" not in score
        and "diagnostic_flags" in score
        and set(score["trace_ratio"]) == {"LC", "LT", "RC", "RT"}
        and all(0.90 <= x <= 1.10 for x in score["trace_ratio"].values()),
        "trace gate",
    )
    rows = [symbol(path, r) for r in range(13, 17)]
    require(
        len(
            {tuple(i for i, j in enumerate(row["L"][1].jobs) if j.post is not None) for row in rows}
        )
        == 1,
        "marked set across rounds",
    )
    return {k: comparison([row[k] for row in rows], fifo, True) for k in ("L", "R")}


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("mode", choices=["calibrate", "tour", "rehearse"])
    ap.add_argument("source", type=Path)
    ap.add_argument("--fifo", action="store_true", help="compare the FIFO capacity account")
    args = ap.parse_args()
    if args.mode == "rehearse":
        for _, a, b in symbol(args.source, 13).values():
            paired(a, b)
            paired(a, b, 8)
        print("rehearsal schema and identities OK")
    else:
        result = (tour if args.mode == "tour" else calibrate)(args.source, args.fifo)
        print(json.dumps(result, sort_keys=True, indent=2, allow_nan=False))
