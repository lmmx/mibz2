"""Fixed residual sensitivity on the exact pool anchor, not a new benchmark."""

import hashlib
import json
import sys
import tarfile
from pathlib import Path
from statistics import median

PIN = "3daa2cdaf5fca64a12abf8e06b532e2770366407"
SHA = "3a26c3ddddedc16b195a3bad6f1482ba097b7e67fbbcb70940e9a999b5707402"
N = 1724
NS = 1_000_000
EXTRA = 50_000


def require(ok, why):
    """Reject incomplete or impossible traces."""
    if not ok:
        raise ValueError(why)


def observations(path):
    """Restrict the reduction to the preregistered nine-worker timeline."""
    require(hashlib.sha256(path.read_bytes()).hexdigest() == SHA, "archive hash")
    with tarfile.open(path) as tf:
        root = "run-20261208T131145Z/"
        require(
            tf.extractfile(root + "commits.txt").readline().decode().strip() == "head " + PIN, "pin"
        )
        for line in tf.extractfile(root + "raw_runs.jsonl"):
            r = json.loads(line)
            if r["arm"] == "PCa0nLt":
                yield r["round"], r["child"]


def graph(c):
    """Record dependencies and original times in topological order."""
    require(
        (c["pool_window"], c["blocks"], c["candidates"], sum(c["block_sizes"]))
        == (36, N, N, 838800784),
        "route",
    )
    tl = {t["name"]: t["marks"] for t in c["timeline"]}
    require(
        len(c["timeline"]) == 10 and set(tl) == {"main"} | {f"pool-{i}" for i in range(9)},
        "threads",
    )
    main = tl.pop("main")[1:-1]
    require(len(main) == 2 * N, "caller count")
    jobs = {}
    for trace in tl.values():
        prev = None
        require((len(trace) - 2) % 6 == 0, "partial worker")
        for j in range(1, len(trace) - 1, 6):
            group = trace[j : j + 6]
            require(
                [m[1] for m in group]
                == "SlotWait SlotGot JobGot DecodeStart DecodeEnd Ready".split(),
                "worker marks",
            )
            i = group[-1][2]
            require(
                i not in jobs and all(m[2] == i for m in group[1:]) and (prev is None or prev < i),
                "assignment",
            )
            times = [m[0] for m in group]
            require(times == sorted(times), "clock")
            jobs[i] = (prev, *times)
            prev = i
    require(set(jobs) == set(range(N)), "coverage")
    t = {}
    parents = {}
    spans = []
    for i in range(N):
        prev, request, got, _, start, stop, ready = jobs[i]
        ask, take = main[2 * i : 2 * i + 2]
        require(ask[1] == "ReadWait" and take[1:3] == ["Taken", i], "caller marks")
        t[i, "worker"] = request
        parents[i, "worker"] = [] if prev is None else [(prev, "ready")]
        t[i, "slot"] = got
        parents[i, "slot"] = [(i, "worker")] + ([(i - 35, "ask")] if i >= 36 else [])
        t[i, "ready"] = ready
        parents[i, "ready"] = [(i, "slot")]
        t[i, "ask"] = ask[0]
        parents[i, "ask"] = [] if not i else [(i - 1, "take")]
        t[i, "take"] = take[0]
        parents[i, "take"] = [(i, "ask"), (i, "ready")]
        spans.append((stop - start) // 8)
    return t, parents, spans


def replay(t, parents, cuts, linked):
    """Retain the lag from each latest enabling event, moving the join itself."""
    new = {}
    for v, ps in parents.items():
        lag = t[v] - max((t[p] for p in ps), default=0)
        require(lag >= 0, "negative residual at " + str(v))
        i, kind = v
        new[v] = lag + max((new[p] for p in ps), default=0)
        if kind == "ready":
            new[v] = (new[v] if linked else t[v]) - cuts[i]
    return new


def deadlines(t, parents, end):
    """Compute latest event times with fixed residuals and a fixed final take."""
    latest = {end: t[end]}
    for v in reversed(parents):
        ps = parents[v]
        if ps:
            limit = latest[v] - (t[v] - max(t[p] for p in ps))
            for p in ps:
                latest[p] = min(latest.get(p, limit), limit)
    require(all(latest[k] >= t[k] for k in t), "negative slack")
    return latest


def reduce_round(c):
    """Compare direct advancement to the same cuts with worker and slot links."""
    t, ps, d = graph(c)
    end = N - 1, "take"
    for linked in (False, True):
        require(replay(t, ps, [0] * N, linked) == t, "zero replay")
    a, b = (t[end] - replay(t, ps, d, linked)[end] for linked in (False, True))
    late = deadlines(t, ps, end)
    local = [t[i, "ask"] - t[i, "ready"] for i in range(N)]
    slack = [late[i, "ready"] - t[i, "ready"] for i in range(N)]
    eligible = [i for i, g in enumerate(local) if g >= EXTRA]
    unsafe = [i for i in eligible if slack[i] < EXTRA]
    require(eligible and 0 <= a <= b <= sum(d), "bad advance")
    # A local-headroom extension changes nothing for a caller-only model.
    delay = [-EXTRA if gap >= EXTRA else 0 for gap in local]
    require(replay(t, ps, delay, False)[end] == t[end], "local sufficiency")
    hidden_cost = replay(t, ps, delay, True)[end] - t[end]
    require(hidden_cost >= 0 and (not unsafe or hidden_cost > 0), "extension monotonicity")
    return dict(
        last_take_ms=t[end] / NS,
        removed_span_ms=sum(d) / NS,
        own_join_ms=sum(min(x, max(0, -g)) for x, g in zip(d, local, strict=True)) / NS,
        A_ms=a / NS,
        B_ms=b / NS,
        propagation_ms=(b - a) / NS,
        early_50us=len(eligible),
        globally_short=len(unsafe),
        fraction=len(unsafe) / len(eligible),
        joint_extension_cost_ms=hidden_cost / NS,
        on_longest_path=sum(x == 0 for x in slack),
        early_on_path=sum(slack[i] == 0 for i in eligible),
    )


def report(path):
    """Publish all rounds, order statistics and only the two frozen decisions."""
    rows = {i: reduce_round(c) for i, c in observations(path)}
    require(sorted(rows) == list(range(12)), "rounds")

    def stats(k):
        x = sorted(row[k] for row in rows.values())
        return [median(x), x[2], x[9]]

    avg, low, _ = stats("propagation_ms")
    return dict(
        summary={k: stats(k) for k in rows[0]},
        prioritise_reuse=avg > 2 and low > 0,
        reject_local_rule=sum(r["fraction"] >= 0.5 for r in rows.values()) >= 9,
        rounds=rows,
    )


if __name__ == "__main__":
    print(json.dumps(report(Path(sys.argv[1])), indent=2))
