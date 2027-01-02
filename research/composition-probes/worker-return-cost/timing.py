"""Decode the per-thread traces. All durations are ms, based on ns clocks."""

import csv
import gzip
import json
from collections import Counter, defaultdict
from statistics import median

from physical import DATA, HASHES

PHASES = ["front", "induction", "wire", "out", "chase", "spell_settle", "other"]
CUTS = ["start", "rank", "bands", "wired", "alloc", "tour", "end"]


def write(name, rows):
    with (DATA / name).open("w") as f:
        w = csv.DictWriter(f, fieldnames=rows[0], delimiter="\t", lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: round(v, 7) if isinstance(v, float) else v for k, v in r.items()})


def parse(src):
    blocks = defaultdict(dict)
    cursor = {}
    slots, scans = [], []
    with gzip.open(src, "rt") as f:
        for line in f:
            tid, t, cpu, k, val = line.split()
            item = int(t) / 1e6, int(cpu) / 1e6, int(val)
            if k == "slot":
                slots.append(item)
                continue
            if k == "scan":
                scans.append(item)
                continue
            if k == "start":
                cursor[tid] = int(val)
            i = cursor[tid] if k in CUTS[1:-1] else int(val)
            assert k not in blocks[i]
            blocks[i][k] = item
    n = len(blocks) - 1
    assert len(scans) == len(slots) == n + 1 and set(blocks[n]) == {"wait"}
    agg = Counter({p + s: 0.0 for p in PHASES for s in ("", "_overlap", "_lo", "_hi")})
    service = []
    for i in range(n):
        r = blocks[i]
        issue, job, start, end, ready, wait, take = (
            r[k][0] for k in "issue job start end ready wait take".split()
        )
        assert scans[i][0] <= issue <= job <= start <= end <= ready <= take
        assert wait <= take and blocks[i + 1]["wait"][0] >= take
        duty = dict.fromkeys(PHASES, 0.0)
        rank = "rank" in r and "tour" in r
        phases = zip(PHASES, CUTS, CUTS[1:]) if rank else [("other", "start", "end")]
        for name, a, b in phases:
            t0, c0, _ = r[a]
            t1, c1, _ = r[b]
            assert t0 <= t1 and c0 <= c1
            cpu = c1 - c0
            duty[name] = cpu
            # How much elapsed interval and CPU can fall in the caller's wait?
            # Clock reads are consecutive, not simultaneous. Clip tiny inversions.
            overlap = max(0.0, t1 - max(t0, wait))
            agg[name] += cpu
            agg[name + "_overlap"] += overlap
            agg[name + "_lo"] += min(overlap, max(0.0, cpu - (t1 - t0 - overlap)))
            agg[name + "_hi"] += min(overlap, cpu)
        assert abs(sum(duty.values()) - (r["end"][1] - r["start"][1])) < 1e-6
        scan = r["issue"][1] - (blocks[i - 1]["issue"][1] if i else slots[0][1])
        caller = blocks[i + 1]["wait"][1] - r["take"][1]
        service.append(
            dict(block=i, scan=scan, caller=caller, **duty, m=r["rank"][2] if rank else 0)
        )
        agg["scan"] += scan
        agg["delivery"] += caller
        agg["waiting"] += take - wait
        agg["before_issue"] += max(0.0, issue - wait)
        agg["queue"] += max(0.0, start - max(wait, issue))
        agg["publish"] += max(0.0, ready - max(wait, end))
        agg["wake"] += take - max(wait, ready)
        agg["slot_stall"] += scans[i][0] - slots[i][0]
        agg["late"] += int(ready > wait)
    check = sum(
        agg[k]
        for k in ["before_issue", "queue", "publish", "wake"] + [p + "_overlap" for p in PHASES]
    )
    assert abs(check - agg["waiting"]) < 1e-5
    # Advance only this block, holding issue, worker start, notification residual
    # and caller gaps fixed. No feedback from newly released slots or workers.
    for delta in (0.0, 0.2, 1.0):
        t = blocks[0]["wait"][0]
        for i, s in enumerate(service):
            r = blocks[i]
            earlier = max(r["start"][0], r["ready"][0] - delta * sum(s[k] for k in PHASES))
            residual = r["take"][0] - max(r["wait"][0], r["ready"][0])
            t = max(t, earlier) + residual + blocks[i + 1]["wait"][0] - r["take"][0]
        gain = blocks[n]["wait"][0] - t
        if delta == 0:
            assert abs(gain) < 1e-6
        else:
            agg[f"earlier{int(100 * delta)}"] = gain
    return agg, service


def analyze():
    summaries, totals, shape = [], [], []
    folder = DATA / "traces"
    groups = defaultdict(list)
    for call in map(json.loads, (folder / "calls.jsonl").read_text().splitlines()):
        assert call["hash"] == HASHES[call["corpus"]] and not call["err"]
        groups[call["layout"], call["corpus"]].append(call)
    assert len(groups) == 18
    for (layout, name), calls in sorted(groups.items()):
        key = dict(layout=layout, corpus=name)
        seq = []
        measured = []
        for c in calls:
            if c["traced"]:
                agg, rows = parse(folder / f"{layout}-{name}-{c['trial']}.gz")
                measured.append(agg)
                seq.append(rows)
                totals.append(dict(**key, trial=c["trial"], **agg))
        assert len(seq) == (10 if name in ("wikidata", "wikidata-h06") else 1)
        assert len({len(v) for v in seq}) == 1
        for vv in zip(*seq):
            shape.append(dict(**key, **{k: median(v[k] for v in vv) for k in vv[0]}))
        stat = dict(**key, count=len(seq), blocks=len(seq[0]))
        for traced, prefix in [(False, "stock"), (True, "trace")]:
            for k in ["wall", "cpu", "last_byte_s"]:
                stat[prefix + "_" + k.removesuffix("_s") + "_ms"] = (
                    median(c[k] for c in calls if c["traced"] == traced) * 1000
                )
        for k in measured[0]:
            stat[k] = median(r[k] for r in measured)
        summaries.append(stat)
    write("timeline.tsv", totals)
    write("blocks.tsv", shape)
    write("native.tsv", summaries)


if __name__ == "__main__":
    analyze()
