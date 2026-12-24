#!/usr/bin/env python3
"""Historical shadow replay, not causal resimulation of the swarm."""

import json
import statistics as st
from datetime import datetime
from pathlib import Path


def mins(a, b):
    return (datetime.fromisoformat(b) - datetime.fromisoformat(a)).total_seconds() / 60


def family(recipe):
    return "bench-recalibrate" if recipe.startswith("bench-recalibrate-") else recipe


def replay(data):
    runs, admissions = data["runs"], data["admissions"]
    completed = [r for r in runs if r.get("end")]
    starts = [r for r in completed if r["start"] >= "2026-11-28T00:00:00Z"]

    def duration(recipe, t):
        history = [r for r in completed if r["end"] <= t]
        same = [r for r in history if family(r["recipe"]) == family(recipe)]
        return st.median(mins(r["start"], r["end"]) for r in same or history)

    def pending(t):
        latest = {a["recipe"]: a for a in admissions if a["at"] <= t}
        return [
            a
            for a in latest.values()
            if not any(
                a["at"] <= r["start"] <= t
                and r["recipe"] == a["recipe"]
                and r["pin"].startswith(a["pin"])
                for r in runs
            )
        ]

    forecasts, gaps = [], []
    for r in starts:
        for h in (60, 90):
            if mins(r["start"], data["cutoff"]) < h:
                continue
            predicted = duration(r["recipe"], r["start"])
            q = [a for a in pending(r["start"]) if a["recipe"] != r["recipe"]]
            qmin = sum(duration(a["recipe"], r["start"]) for a in q)
            busy = sum(
                max(0, min(h, mins(r["start"], x["end"])) - max(0, mins(r["start"], x["start"])))
                for x in completed
            )
            forecasts.append(
                dict(
                    start=r["start"],
                    recipe=r["recipe"],
                    H=h,
                    pred_current=predicted,
                    pending=[a["recipe"] for a in q],
                    pred_pending=qmin,
                    actual_gap=max(0, h - busy),
                    pred_one=max(0, h - predicted),
                    pred_known=max(0, h - predicted - qmin),
                )
            )
    for prev, nxt in zip(starts, starts[1:]):
        matches = [
            a
            for a in admissions
            if a["at"] <= nxt["start"]
            and a["recipe"] == nxt["recipe"]
            and nxt["pin"].startswith(a["pin"])
        ]
        a = matches[-1] if matches else None
        gap = mins(prev["end"], nxt["start"])
        assert gap >= 0
        before = min(gap, max(0, mins(prev["end"], a["at"]))) if a else None
        gaps.append(
            dict(
                prev=prev["recipe"],
                end=prev["end"],
                next=nxt["recipe"],
                start=nxt["start"],
                gap=gap,
                queue=a["at"] if a else None,
                queue_commit=a["commit"] if a else None,
                queue_to_start=mins(a["at"], nxt["start"]) if a else None,
                before_queue=before,
                after_queue=gap - before if a else None,
            )
        )
    summary = []
    for day in ("28", "29"):
        g = [x for x in gaps if x["start"][8:10] == x["end"][8:10] == day]
        m = [x for x in g if x["queue"]]
        summary.append(
            dict(
                day=day,
                total=len(g),
                matched=len(m),
                before=sum(x["before_queue"] for x in m),
                after=sum(x["after_queue"] for x in m),
                unmatched=[x for x in g if not x["queue"]],
                median_after=st.median(x["after_queue"] for x in m),
            )
        )
    performance = []
    for h in (60, 90):
        f = [x for x in forecasts if x["H"] == h]
        row = dict(H=h, n=len(f), actual=st.mean(x["actual_gap"] for x in f))
        for k in ("pred_one", "pred_known"):
            y = [(x[k] >= 15, x["actual_gap"] >= 15) for x in f]
            row[k] = dict(
                mae=st.mean(abs(x[k] - x["actual_gap"]) for x in f),
                bias=st.mean(x[k] - x["actual_gap"] for x in f),
                tp=y.count((True, True)),
                fp=y.count((True, False)),
                fn=y.count((False, True)),
                tn=y.count((False, False)),
            )
        performance.append(row)
    return dict(
        starts=len(starts),
        completed=len(completed),
        missing=sum(not r.get("end") for r in runs),
        summary=summary,
        performance=performance,
        gaps=gaps,
        forecasts=forecasts,
        service_mae=st.mean(
            abs(duration(r["recipe"], r["start"]) - mins(r["start"], r["end"])) for r in starts
        ),
    )


if __name__ == "__main__":
    data = json.loads(Path(__file__).with_name("historical-events.json").read_text())
    print(json.dumps(replay(data), indent=2))
