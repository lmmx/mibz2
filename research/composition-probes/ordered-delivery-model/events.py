"""Parse real event streams, check causality and reconstruct wait and occupancy."""
from collections import Counter, defaultdict
from dataclasses import dataclass
import gzip
import json
from statistics import mean

from fixtures import DATA, sha
from collect import ARMS, CELLS, dose_ns
from build import TAG
from model import Block

CHUNK_BITS = (4 << 20) * 8
NA = 2**64 - 1


@dataclass(frozen=True)
class Event:
    thread: str
    kind: str
    i: int
    ns: int
    cpu: int
    runq: int
    size: int
    cap: int


def parse(row, spans):
    w = row["w"]
    slots = w if row["arm"] == "narrow" else 4 * w
    threads = defaultdict(list)
    kinds = defaultdict(list)
    for line in row["events"]:
        thread, kind, *numbers = line.split()
        e = Event(thread, kind, *map(int, numbers))
        assert e.cpu != NA and e.runq != NA
        threads[thread].append(e)
        kinds[kind].append(e)
    assert set(threads) == {"main", "mibz2-scan", "mibz2-read", *(f"mibz2-{i}" for i in range(w))}
    n = len(spans)
    measures = Counter()
    for name, events in threads.items():
        a, z = events[0], events[-1]
        assert a.kind == "ThreadStart" and z.kind == "ThreadEnd"
        role = {"main": "caller", "mibz2-read": "feed", "mibz2-scan": "scan"}.get(name, "worker")
        measures[role + "_cpu"] += z.cpu - a.cpu
        measures[role + "_runq"] += z.runq - a.runq
        measures[role + "_elapsed"] += z.ns - a.ns
        for a, b in zip(events, events[1:]):
            assert a.ns <= b.ns and a.cpu <= b.cpu and a.runq <= b.runq
            wait = {"JobRecv": "starved", "SlotWait": "admission", "InputWait": "input",
                    "JobGot": "cap_check"}.get(a.kind)
            if wait:
                measures[wait] += (b.ns - a.ns)
                measures[wait + "_cpu"] += b.cpu - a.cpu
                measures[wait + "_runq"] += b.runq - a.runq
    for k in ("Issued", "JobGot", "DecodeStart", "DecodeEnd", "Ready", "Taken"):
        assert sorted(e.i for e in kinds[k]) == list(range(n))
        if k in ("Issued", "Taken"):
            assert [e.i for e in kinds[k]] == list(range(n))
        kinds[k].sort(key=lambda e: e.i)
    for k in ("ReadWait", "SlotWait", "SlotGot"):
        assert len(kinds[k]) == n + 1
    assert len(kinds["FeedStart"]) == len(kinds["FeedSend"]) + 1
    assert len(kinds["FeedSend"]) == len(kinds["InputGot"]) == 2
    feeds = [(b.cpu - a.cpu) / 1e6 for a, b in zip(kinds["FeedStart"], kinds["FeedSend"])]
    assert all(t >= 0 for t in feeds)
    entries = []
    blocks = []
    for i, (start, end, size) in enumerate(spans):
        slot, got, issue, job, begin, done, ready, req, take = (
            kinds[k][i] for k in ("SlotWait", "SlotGot", "Issued", "JobGot", "DecodeStart",
                                  "DecodeEnd", "Ready", "ReadWait", "Taken"))
        assert slot.ns <= got.ns <= issue.ns <= job.ns <= begin.ns <= done.ns <= ready.ns <= take.ns
        assert job.thread == begin.thread == done.thread == ready.thread
        assert req.ns <= take.ns <= kinds["ReadWait"][i+1].ns
        assert done.size == size
        if i >= slots:
            assert kinds["Taken"][i-slots].ns <= got.ns
        # Include enqueue, synchronization and publication CPU. A sleeping
        # recv is not scan service. Its small syscall CPU remains charged.
        scan = kinds["SlotWait"][i+1].cpu - got.cpu
        work = ready.cpu - job.cpu
        call = kinds["ReadWait"][i+1].cpu - take.cpu
        assert min(scan, work, call) >= 0
        block = Block(scan / 1e6, work / 1e6, call / 1e6, size, (end-1)//CHUNK_BITS + 1)
        blocks.append(block)
        entries.append((ready.ns, 1, i, ready.size))
        entries.append((take.ns, -1, i, 0))
        measures["outstanding_area"] += take.ns - issue.ns
        measures["job_area"] += job.ns - issue.ns
        measures["ready_area"] += take.ns - ready.ns
        measures["bytes_area"] += size * (take.ns - ready.ns)
        measures["decode_cpu"] += done.cpu - begin.cpu
        measures["decode_runq"] += done.runq - begin.runq
        measures["decode_elapsed"] += done.ns - begin.ns
        measures["head"] += take.ns - req.ns
        measures["delivery"] += kinds["ReadWait"][i+1].ns - take.ns
        left = req.ns
        for k, edge in (("pre_issue", issue), ("fifo", job), ("admit", begin),
                        ("decode", done), ("publish", ready), ("wake", take)):
            measures["head_" + k] += max(0, edge.ns - left)
            left = max(left, edge.ns)
    assert measures["head"] == sum(v for k,v in measures.items() if k.startswith("head_"))
    # These two marks are under the same mutex. Replay its exact ready bytes.
    held = peak = count = peak_count = hol = 0
    next_take = 0
    pending = set()
    prev = 0
    for t, d, i, observed in sorted(entries):
        if pending and next_take not in pending:
            hol += max(0, t - max(prev, kinds["ReadWait"][next_take].ns))
        prev = t
        held += d * spans[i][2]
        count += d
        if d > 0:
            assert held == observed
            pending.add(i)
        else:
            assert next_take == i
            next_take += 1
            pending.remove(i)
        peak = max(peak, held)
        peak_count = max(peak_count, count)
    assert held == count == 0
    measures["hol"] = hol
    # The trace epoch and driver timer differ. Use the duration between
    # marks, not the absolute epoch as a wall timestamp.
    span = kinds["ReadWait"][-1].ns - kinds["FeedStart"][0].ns
    measures["span"] = span
    result = {k: v / 1e6 for k, v in measures.items()}
    result.update(peak_bytes=peak, peak_ready=peak_count,
                  job_mean=measures["job_area"]/span, window_mean=measures["outstanding_area"]/span,
                  bytes_mean=measures["bytes_area"]/span, ready_mean=measures["ready_area"]/span,
                  starved_residual=(measures["starved"] - measures["starved_cpu"]
                                    - measures["starved_runq"]) / 1e6,
                  wall=row["wall"]/1e6, fixed=(row["built"] + row["wall"] - row["last"])/1e6)
    return blocks, feeds, result


def load(split):
    shapes = json.loads((DATA / "shapes.json").read_text())
    timing = {}
    traces = {}
    with gzip.open(DATA / (split + ".jsonl.gz"), "rt") as f:
        meta = json.loads(next(f))
        assert meta["release"] == TAG
        if split == "test":
            assert meta["forecast"] == sha(open("forecast.json", "rb").read())
        for line in f:
            r = json.loads(line)
            name, w, arm, rep = key = tuple(r[k] for k in ("name", "w", "arm", "r"))
            spans = shapes[name]["blocks"]
            assert r["reads"] == len(spans) and r["out"] == sum(b[2] for b in spans)
            assert 0 < r["built"] < r["last"] <= r["eof"] <= r["wall"]
            if arm != "stock":
                assert all(a >= b and (b or not a) for a,b in
                           zip(r["dose"], dose_ns(arm, len(spans)), strict=True))
            if "events" in r:
                assert key not in traces
                traces[key] = parse(r, spans)
            else:
                assert key not in timing
                timing[key] = r
    assert set(timing) == {(f,w,a,i) for f,w in CELLS[split]
                           for a in (*ARMS,"stock") for i in range(7)}
    assert set(traces) == {(f,w,a,i) for f,w in CELLS[split] for a in ARMS
                           for i in range(12 if split == "train" and a == "control" else 1)}
    return shapes, timing, traces


if __name__ == "__main__":
    import sys
    for split in sys.argv[1:]:
        _, timing, traces = load(split)
        print(split, len(timing), "untraced,", len(traces), "validated traces")
        for f,w in CELLS[split]:
            print(f,w, traces[f,w,"control",0][2])
