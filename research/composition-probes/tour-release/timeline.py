"""Account for elapsed intervals using real queue, worker and caller events."""

from collections import Counter, defaultdict

N = 1724
UNREAD = 2**64 - 1
SCAN = "mibz2-scan"
WORKERS = {f"mibz2-{i}" for i in range(8)}


def require(ok, why):
    """Fail closed on inconsistent evidence."""
    if not ok:
        raise ValueError(why)


def waits(events):
    """Integrate worker recv spans against issued-minus-got, including last recv."""
    pending = receiving = issued = last = 0
    totals = dict(empty=0, pending=0, drain=0)
    for ns, kind in sorted(events):
        label = "pending" if pending else "drain" if issued == N else "empty"
        totals[label] += (ns - last) * receiving
        last = ns
        if kind == "Issued":
            pending += 1
            issued += 1
        elif kind == "JobGot":
            pending -= 1
            receiving -= 1
        elif kind == "JobRecv":
            receiving += 1
        elif kind == "ThreadEnd":
            receiving -= 1
    require((pending, receiving, issued) == (0, 0, N), "unbalanced worker events")
    return totals


def describe(path):
    """Account for worker receive time and the caller's ordered waits in ms."""
    by_place = defaultdict(dict)
    ordered = "Issued Request Taken FoldStart FoldEnd".split()
    indexed = set(ordered + "JobGot DecodeStart DecodeEnd Ready Return".split())
    events = []
    endpoints = defaultdict(dict)
    last = Counter()
    recv = {}
    extra = Counter()
    slot = inp = None
    owner = {}
    for row in path.read_text().splitlines() if hasattr(path, "read_text") else path:
        name, kind, place, ns, cpu, wait = row.split()
        i, t = int(place), int(ns)
        require(t >= last[name], "thread clock")
        last[name] = t
        if kind in ("ThreadStart", "ThreadEnd"):
            require(kind not in endpoints[name], "duplicate endpoint")
            endpoints[name][kind] = (int(cpu), int(wait))
        if kind in indexed:
            expected = (
                SCAN
                if kind == "Issued"
                else "main"
                if kind in ordered or kind == "Return"
                else None
            )
            if expected:
                require(name == expected, "wrong thread")
            else:
                require(name in WORKERS and owner.setdefault(i, name) == name, "worker changed")
            require(i not in by_place[kind], "duplicate place")
            by_place[kind][i] = t
        if kind == "Issued" or (name in WORKERS and kind in ("JobRecv", "JobGot", "ThreadEnd")):
            events.append((t, kind))
        if name in WORKERS:
            if kind == "JobRecv":
                require(name not in recv, "nested recv")
                recv[name] = t
            elif kind in ("JobGot", "ThreadEnd"):
                extra["recv"] += t - recv.pop(name)
        if name == SCAN:
            if kind == "SlotWait":
                require(slot is None, "nested slot")
                slot = t
            elif kind == "SlotGot":
                extra["slot"] += t - slot
                slot = None
            elif kind == "InputWait":
                require(inp is None, "nested input")
                inp = t
            elif kind in ("InputGot", "InputEnd"):
                extra["input"] += t - inp
                inp = None
    require(slot is None and inp is None and not recv, "unfinished waits")
    require(set(endpoints) == WORKERS | {"main", SCAN}, "thread set")
    for name, ends in endpoints.items():
        for idx, metric in enumerate(("cpu", "runnable")):
            first, final = (ends[k][idx] for k in ("ThreadStart", "ThreadEnd"))
            require(0 <= first <= final < UNREAD, "unread clock")
            role = "worker" if name in WORKERS else "scan" if name == SCAN else "caller"
            extra[role + "_" + metric] += final - first
    for kind in indexed:
        d = by_place[kind]
        expected = [N] if kind == "Return" else list(range(N + (kind == "Request")))
        require((list(d) if kind in ordered else sorted(d)) == expected, kind)
    extra.update(waits(events))
    require(extra["empty"] + extra["pending"] + extra["drain"] == extra["recv"], "recv sum")
    extra["input"] += 0
    for i in range(N):
        issue, got, start, stop, ready, take, fold, end, req = (
            by_place[k][i]
            for k in "Issued JobGot DecodeStart DecodeEnd Ready Taken FoldStart FoldEnd Request".split()
        )
        require(
            issue
            <= got
            <= start
            <= stop
            <= ready
            <= take
            <= fold
            <= end
            <= by_place["Request"][i + 1]
            and req <= take,
            "event order",
        )
        extra["decode"] += stop - start
        extra["publication"] += ready - stop
        extra["fold"] += end - fold
        extra["ahead"] += max(0, req - ready)
        # Partition request-to-take without double counting later work hidden
        # by the preceding fold. Service includes publication.
        left = req
        for k, right in zip(
            ("unissued", "queued", "service", "published"), (issue, got, ready, take), strict=True
        ):
            extra[k] += max(0, right - left)
            left = max(left, right)
        extra["request_to_take"] += take - req
        if (i + 1) % 431 == 0:
            extra[f"issue{i + 1}"] = issue
            extra[f"delivered{i + 1}"] = end
    require(
        sum(extra[k] for k in ("unissued", "queued", "service", "published"))
        == extra["request_to_take"],
        "caller sum",
    )
    extra["return"] = by_place["Return"][N]
    extra["tail"] = extra["return"] - extra["issue1724"]
    require(extra["return"] >= by_place["Request"][N], "early return")
    return {k: v / 1e6 for k, v in extra.items()}
