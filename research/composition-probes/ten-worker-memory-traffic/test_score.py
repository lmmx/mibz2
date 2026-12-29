"""Verdicts on synthetic runs, and one test for each way a run could look complete and not be."""

import copy
import random

import plan
import score


def perf_lines(events, on="100.00"):
    return [f"{v},{u},{e},1000000,{on},," for e, (v, u) in events.items()]


def synth(ratio=1.0, dram_mb=0.0, sd=0.03, rss=1.0, slow=None, seed=1):
    """A complete registered run. `slow` maps "build corpus" to a wall ratio of its own."""
    rng = random.Random(seed)
    rows = [
        {"phase": "machine", "smoke": False, "thp": "always [madvise] never", "anon_huge_kb": 0}
    ]
    for b, a, c in plan.verifications():
        n, fnv = plan.CORPORA[c]
        rows.append(
            dict(
                phase="verify",
                group=None,
                build=b,
                arm=a,
                corpus=c,
                threads=10,
                round=0,
                output_bytes=n,
                fnv64=fnv,
                call_ms=1.0,
            )
        )
    step = {("time", b, c, t): every for b, c, t, _, every in plan.TIME}
    for (ph, g, b, c, t), (arms, n) in plan.grid().items():
        for i in range(n):
            for a in arms:
                r = (
                    (slow or {}).get(f"{b} {c}", ratio if c in plan.WIKIDATA else 1.0)
                    if a == "A2"
                    else 1.0
                )
                row = dict(
                    phase=ph,
                    group=g,
                    build=b,
                    arm=a,
                    corpus=c,
                    threads=t,
                    round=i * step.get((ph, b, c, t), 1),
                )
                row |= dict(output_bytes=plan.CORPORA[c][0], anon_huge_kb=0, user_us=1_000_000)
                row |= dict(
                    call_ms=126.0 * r * (1 + rng.gauss(0, sd / 2**0.5)),
                    maxrss_kb=900_000 * (rss if a == "A2" else 1),
                )
                if ph == "imc":
                    mb = 3200 + (dram_mb if a == "A2" else 0) + rng.gauss(0, 10)
                    row["perf_lines"] = perf_lines(
                        {
                            "uncore_imc/data_reads/": (mb * 0.44, "MB"),
                            "uncore_imc/data_writes/": (mb * 0.56, "MB"),
                        }
                    )
                elif ph == "count":
                    row["perf_lines"] = perf_lines({"cycles": (1e9, ""), "llc_miss": (1e6, "")})
                rows.append(row)
    return rows


def pick(rows, **want):
    return [r for r in rows if all(r.get(k) == v for k, v in want.items())]


def invalid(name, edit, says):
    rows = copy.deepcopy(GOOD)
    rows = edit(rows) or rows
    got = score.score(rows)
    assert got["verdict"] == "INVALID", (name, got["verdict"])
    assert any(says in w for w in got["reasons"]), (name, got["reasons"][:4])
    assert "production" not in got, name


GOOD = synth(0.978, -110)


def without(**want):
    return lambda rows: [r for r in rows if not all(r.get(k) == v for k, v in want.items())]


def on_first(field, value, **want):
    def edit(rows):
        r = pick(rows, **want)[0]
        if value is None:
            del r[field]
        else:
            r[field] = value

    return edit


def lines(change, **want):
    def edit(rows):
        r = pick(rows, **want)[0]
        r["perf_lines"] = [change(x) for x in r["perf_lines"]]

    return edit


def unit(u):
    return lambda s: ",".join([s.split(",")[0], u, *s.split(",")[2:]])


def count(n):
    return lambda s: n + "," + s.split(",", 1)[1]


def some_rounds(keep, **want):
    def edit(rows):
        drop = {id(r) for r in pick(rows, **want)[2 * keep :]}
        return [r for r in rows if id(r) not in drop]

    return edit


def main():
    def verdict(*a, **k):
        r = score.score(synth(*a, **k))
        return r["verdict"], r.get("production"), r

    assert verdict(0.978, -110)[:2] == ("ADOPT_CANDIDATE", "PASS")
    assert verdict(0.978, 0)[:2] == ("TIME_ONLY", "PASS")
    assert verdict(0.999, -110, sd=0.02)[0] == "TRAFFIC_ONLY"
    assert verdict(1.0, 0, sd=0.02, seed=3)[1] in ("NO_GAIN", "PASS")
    v = verdict(1.03, 0)
    assert v[:2] == ("STOP", "OWNER") and "Wikidata loss" in v[2]["production_reasons"][0]
    assert verdict(0.978, -110, rss=1.05)[0] == "STOP"
    v = verdict(0.978, -110, slow={"default records": 1.06})
    assert v[1] == "OWNER" and "records" in v[2]["production_reasons"][0], v[:2]
    v = verdict(0.978, -110, slow={"default distinct": 1.06})
    assert v[1] == "OWNER" and "Wikidata" in v[2]["production_reasons"][0]
    assert verdict(0.978, -110, slow={"jcc32 x4": 1.004}, sd=0.01)[1] in ("NO_GAIN", "OWNER")
    assert abs(score.t_crit(11) - 2.20099) < 1e-3 and abs(score.t_crit(95) - 1.98525) < 1e-3

    imc = dict(phase="imc", arm="A2", threads=10)
    x1 = dict(phase="verify", corpus="x1", arm="A2")
    time_x1 = dict(phase="time", corpus="x1")
    cases = [
        ("the x1 verification is missing", without(**x1), "0 verifications of default A2 x1"),
        (
            "the base x1 verification is missing",
            without(phase="verify", corpus="x1", arm="base"),
            "default base x1",
        ),
        (
            "the x1 digest is wrong",
            on_first("fnv64", "0" * 16, **x1),
            "wrong output: default A2 x1",
        ),
        ("the x1 digest is absent", on_first("fnv64", None, **x1), "wrong output: default A2 x1"),
        ("the x1 digest is empty", on_first("fnv64", "", **x1), "wrong output: default A2 x1"),
        (
            "an x4 digest is wrong",
            on_first("fnv64", "0" * 16, phase="verify", corpus="x4", build="jcc32"),
            "wrong output",
        ),
        ("a verification is there twice", lambda rows: rows + pick(rows, **x1), "2 verifications"),
        ("no x1 pair was timed", without(**time_x1), "default x1 10: 0 complete rounds of 48"),
        ("too few x1 pairs were timed", some_rounds(39, **time_x1), "39 complete rounds of 48"),
        (
            "one x1 arm was never timed",
            without(arm="A2", **time_x1),
            "default x1 10: 0 complete rounds",
        ),
        (
            "the second layout is missing",
            without(phase="time", build="jcc32"),
            "jcc32 x4 10: 0 complete",
        ),
        ("a guard is missing", without(phase="time", corpus="text"), "default text 10: 0 complete"),
        (
            "a timed decode failed",
            on_first("failed", "exit 101", phase="time", arm="A2"),
            "failed: time",
        ),
        ("a timed output is short", on_first("output_bytes", 5, phase="time"), "wrong length 5"),
        ("a time is not a number", on_first("call_ms", float("nan"), phase="time"), "no time"),
        ("a round is there twice", lambda rows: rows + pick(rows, phase="time")[:1], "twice"),
        ("an unregistered cell", on_first("threads", 9, phase="time"), "unregistered"),
        (
            "the percentage field is empty",
            lines(lambda s: s.replace("100.00", ""), **imc),
            "no enabled percentage",
        ),
        (
            "the percentage field is cut off",
            lines(lambda s: ",".join(s.split(",")[:4]), **imc),
            "no enabled percentage",
        ),
        (
            "the percentage is not a number",
            lines(lambda s: s.replace("100.00", "nan"), **imc),
            "enabled nan%",
        ),
        (
            "the counters were multiplexed",
            lines(lambda s: s.replace("100.00", "98.90"), **imc),
            "enabled 98.9%",
        ),
        (
            "a counter was not counted",
            lines(lambda s: "<not counted>," + s.split(",", 1)[1], **imc),
            "<not counted>",
        ),
        ("the unit is absent", lines(unit(""), **imc), "unit ''"),
        ("the unit is unknown", lines(unit("TiB"), **imc), "unit 'TiB'"),
        ("no traffic was counted", lines(count("0"), **imc), "nothing counted"),
        ("a memory count is negative", lines(count("-5"), **imc), "count -5"),
        ("a memory count is not a number", lines(count("nan"), **imc), "count nan"),
        ("a memory count is infinite", lines(count("inf"), **imc), "count inf"),
        ("the CPU time is absent", on_first("user_us", None, phase="time"), "no CPU time"),
        ("the CPU time is zero", on_first("user_us", 0, phase="time"), "no CPU time"),
        ("there are no perf lines", on_first("perf_lines", None, **imc), "no counters"),
        (
            "only the read counter came back",
            on_first("perf_lines", perf_lines({"uncore_imc/data_reads/": (1, "MB")}), **imc),
            "one read and one write",
        ),
        (
            "the 0.5.38 arm is missing",
            without(phase="imc", arm="v0.5.38"),
            "imc default x4 10: 0 complete",
        ),
        (
            "the machine had huge pages",
            on_first("anon_huge_kb", 2048, phase="machine"),
            "machine AnonHugePages is 2048",
        ),
        (
            "the machine's huge pages are unread",
            on_first("anon_huge_kb", None, phase="machine"),
            "machine AnonHugePages is None",
        ),
        (
            "huge pages are always on",
            on_first("thp", "[always] madvise never", phase="machine"),
            "transparent huge pages",
        ),
        (
            "one process had huge pages",
            on_first("anon_huge_kb", 2048, phase="time", arm="A2"),
            "AnonHugePages 2048",
        ),
        (
            "a process did not report them",
            on_first("anon_huge_kb", None, phase="time"),
            "AnonHugePages None",
        ),
        (
            "the kernel could not report them",
            on_first("anon_huge_kb", -1, **imc),
            "AnonHugePages -1",
        ),
        ("there is no machine record", without(phase="machine"), "0 machine records"),
        ("a smoke run", on_first("smoke", True, phase="machine"), "not a full run"),
    ]
    for c in cases:
        invalid(*c)

    # The two readings answer two questions and may differ; only `production` decides shipping.
    assert verdict(0.978, 60)[:2] == ("STOP", "PASS")
    assert verdict(0.978, -110, rss=1.05)[:2] == ("STOP", "PASS")

    # A core-counter group that cannot be read is named and not read; it does not void the run.
    rows = copy.deepcopy(GOOD)
    lines(lambda s: ",".join(s.split(",")[:4]), phase="count", group="llc")(rows)
    r = score.score(rows)
    assert r["verdict"] == "ADOPT_CANDIDATE" and "UNUSABLE" in r["core_counters"]["llc"]
    assert "UNUSABLE" not in r["core_counters"]["rfo"]
    # A lost perf bracket costs its pair, down to the registered floor.
    rows = copy.deepcopy(GOOD)
    for x in pick(rows, phase="imc", arm="A2", threads=10)[:4]:
        x["failed"] = "perf exit 1"
    assert score.score(rows)["verdict"] == "ADOPT_CANDIDATE"
    print(f"test_score.py: 14 verdict checks and {len(cases)} incomplete or altered runs refused")


if __name__ == "__main__":
    main()
