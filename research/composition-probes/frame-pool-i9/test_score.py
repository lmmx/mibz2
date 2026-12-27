"""The gate and the verdict on synthetic runs, and one test for each way a run could look complete
and not be."""

import copy
import json
import random

import plan
import score


def perf_lines(read_mb, write_mb):
    return [
        f"{v},MB,uncore_imc/data_{k}/,1000000,100.00,," for k, v in (("reads", read_mb), ("writes", write_mb))
    ]


def synth(
    f=0.985,
    p=0.99,
    reads=(-180, 50),
    faults=(-4800, -4200),
    sd=0.018,
    rss=(0.98, 0.98),
    slow=None,
    seed=1,
    timed=True,
):
    """A complete run. `f` and `p` are the two arms' x4 time over base (also x1's and h06's);
    `slow` maps (file, arm) or (layout, file, arm) to a ratio of its own."""
    rng, slow = random.Random(seed), slow or {}
    delta = dict(zip(plan.ARMS, (0, reads[1], reads[0])))
    fault = dict(zip(plan.ARMS, (0, faults[1], faults[0])))
    mem = dict(zip(plan.ARMS, (1, rss[1], rss[0])))
    rows = [{"phase": "machine", "smoke": False, "thp": "always [madvise] never", "anon_huge_kb": 0}]

    def add(phase, layout, arm, file, rnd, **more):
        size, digest, _ = plan.FILES[file]
        row = dict(
            phase=phase,
            layout=layout,
            arm=arm,
            file=file,
            round=rnd,
            threads=10,
            output_bytes=size,
            hash=digest,
        )
        if phase == "route":
            row |= dict(workers=10, fallback=False)
        else:
            usual = dict(zip(plan.ARMS, (1, p, f)))[arm] if file in ("x4", "x1", "h06") else 1
            r = slow.get((layout, file, arm), slow.get((file, arm), usual))
            ms = {"x4": 120.0, "x1": 33.0, "h06": 22.0}.get(file, 5.0)
            row |= dict(api_ms=ms * r * (1 + rng.gauss(0, sd)), maxrss_kb=900_000 * mem[arm], anon_huge_kb=0)
            row |= dict(minflt=230_000 + fault[arm] + rng.gauss(0, 100))
        rows.append(row | more)

    for x, a, c in plan.checks():
        add("check", x, a, c, 0)
        add("route", x, a, c, 0)
    for r in range(plan.GATE_ROUNDS):
        for a in plan.ARMS:
            read = 1400 + delta[a] + rng.gauss(0, 25)
            add("gate", "default", a, "x4", r, perf_lines=perf_lines(read, 1800 + rng.gauss(0, 25)))
    if timed:
        for x, a, c in plan.checks():
            add("warm", x, a, c, 0)
        for rnd, c, x, a in plan.visits():
            add("time", x, a, c, rnd)
    return rows


def pick(rows, **want):
    return [r for r in rows if all(r.get(k) == v for k, v in want.items())]


def without(**want):
    return lambda rows: [r for r in rows if not all(r.get(k) == v for k, v in want.items())]


def on_first(field, value, **want):
    def edit(rows):
        r = pick(rows, **want)[0]
        r.pop(field) if value is None else r.update({field: value})

    return edit


def lines(change, **want):
    def edit(rows):
        r = pick(rows, **want)[0]
        r["perf_lines"] = [change(x) for x in r["perf_lines"]]

    return edit


def field(i, v):
    return lambda s: ",".join(v if k == i else x for k, x in enumerate(s.split(",")))


def verdicts():
    def says(want, passes=None, **k):
        got = score.score(synth(**k))
        assert got["verdict"] == want, (want, k, got["verdict"], got.get("reasons"))
        if passes is not None:
            assert tuple(got["passes"].values()) == passes, (k, got["passes"], got["reasons"])
        json.dumps(got, allow_nan=False)
        return got

    n = 0
    for want, passes, k in [
        ("FRAMES", (True, True, True), dict(f=0.975, p=0.99)),
        ("FRAMES", (True, False, True), dict(f=0.975, p=1.0)),
        # both pass and nothing separates them: the smaller change
        ("LAZY_PAGES", (True, True, False), dict(f=0.985, p=0.985)),
        ("LAZY_PAGES", (False, True, False), dict(f=1.0, p=0.985)),
        # the pool passes, #3987 just does not, and nothing separates them: neither is taken
        ("STOP", (True, False, False), dict(f=0.985, p=0.985, slow={("text", "lazy-pages"): 1.06})),
        ("STOP", (False, False, False), dict(f=1.0, p=1.0)),
        ("STOP", (False, False, False), dict(f=1.02, p=1.02)),
        # resolved, but worth less than half a millisecond
        ("STOP", (False, False, None), dict(f=0.9975, p=1.0, sd=0.001)),
        # one layout gains, the other does not
        (
            "STOP",
            (False, False, False),
            dict(p=1.0, sd=0.005, slow={("default", "x4", "frames"): 0.97, ("jcc32", "x4", "frames"): 1.002}),
        ),
        # guards
        ("LAZY_PAGES", (False, True, False), dict(f=0.97, p=0.99, slow={("h06", "frames"): 1.03})),
        ("LAZY_PAGES", (False, True, True), dict(f=0.97, p=0.99, slow={("runs", "frames"): 1.05})),
        ("FRAMES", (True, True, True), dict(f=0.97, p=0.99, slow={("runs", "frames"): 1.012})),
        (
            "LAZY_PAGES",
            (True, True, False),
            dict(f=0.975, p=0.99, slow={("x1", "frames"): 0.99, ("x1", "lazy-pages"): 0.95}),
        ),
        ("LAZY_PAGES", (False, True, False), dict(f=0.97, p=0.985, rss=(1.06, 0.98))),
        ("STOP", (False, False, True), dict(f=0.97, p=0.985, rss=(1.06, 1.06))),
    ]:
        got = score.score(synth(**k))
        assert got["verdict"] == want, (want, k, got["verdict"], got.get("reasons"))
        for a, b in zip(got["passes"].values(), passes, strict=True):
            assert b is None or a == b, (k, got["passes"], got["reasons"])
        json.dumps(got, allow_nan=False)
        n += 1
    good = says("FRAMES", f=0.975, p=0.99)["forecast"]
    assert good["x4 reads MB, frames"]["inside"] and good["x4 ms, frames"]["inside"] and len(good) == 7

    # the stop: each test closes it alone, and a time cannot open it
    for k in (
        dict(reads=(-60, 0)),
        dict(reads=(10, 0)),
        dict(faults=(-3000, -2900)),
        dict(reads=(180, 0), f=0.9),
    ):
        rows = synth(timed=False, **k)
        assert score.gate(rows)["decision"] == "CLOSED", k
        got = score.score(rows)
        assert got["verdict"] == "STOP_AT_GATE" and "ratios" not in got and len(got["forecast"]) == 4
        assert any("gate was not open" in w for w in score.score(synth(**k))["reasons"])
        n += 1
    # about -120 MB on average, but one round of the twelve makes the interval reach zero
    rows = synth(timed=False, reads=(-180, 0))
    pick(rows, phase="gate", arm="frames")[0]["perf_lines"] = perf_lines(1950, 1800)
    g = score.gate(rows)
    assert g["decision"] == "CLOSED" and [*g["tests"].values()] == [False, True, True], g
    assert score.gate(synth(timed=False))["decision"] == "OPEN"
    # no time of a counted run is read
    rows = synth(timed=False)
    for r in pick(rows, phase="gate", arm="frames"):
        r["api_ms"] *= 3
    assert score.gate(rows) == score.gate(synth(timed=False))
    return n + 3


def main():
    assert abs(score.t_crit(11) - 2.20099) < 1e-3 and abs(score.t_crit(128) - 1.97867) < 1e-3
    n = verdicts()

    gate_f = dict(phase="gate", arm="frames")
    time_f = dict(phase="time", arm="frames")
    before = [  # void the run before anything is timed
        (
            "an output check is missing",
            without(phase="check", file="h06", arm="frames"),
            "not every arm was checked",
        ),
        (
            "a route check is missing",
            without(phase="route", file="runs", layout="jcc32"),
            "not every arm was checked",
        ),
        (
            "a checked digest is wrong",
            on_first("hash", "0" * 16, phase="check", arm="frames"),
            "wrong output: check",
        ),
        (
            "the base's digest is wrong",
            on_first("hash", "0" * 16, phase="check", arm="base"),
            "wrong output: check",
        ),
        ("a checked digest is absent", on_first("hash", None, phase="check"), "wrong output: check"),
        (
            "the direct attempt's digest is wrong",
            on_first("hash", "0" * 16, phase="route"),
            "wrong output: route",
        ),
        ("an arm falls back", on_first("fallback", True, phase="route", arm="frames"), "falls back"),
        ("the fallback flag is absent", on_first("fallback", None, phase="route"), "falls back"),
        ("the public call is on another route", on_first("workers", 0, phase="route"), "0 workers"),
        ("a check is there twice", lambda rows: rows + pick(rows, phase="check")[:1], "twice"),
        ("a counted decode failed", on_first("failed", "exit 1", **gate_f), "failed: gate"),
        ("a counted output is wrong", on_first("hash", "0" * 16, **gate_f), "wrong output: gate"),
        ("no counted round has the pool", without(**gate_f), "gate: 0 complete rounds of 12"),
        (
            "no counted round has #3987",
            without(phase="gate", arm="lazy-pages"),
            "gate: 0 complete rounds of 12",
        ),
        ("a counted round is there twice", lambda rows: rows + pick(rows, **gate_f)[:1], "twice"),
        ("a round past the last", on_first("round", 12, **gate_f), "unregistered"),
        ("the faults are absent", on_first("minflt", None, **gate_f), "no minflt"),
        ("the percentage is empty", lines(field(4, ""), **gate_f), "no enabled percentage"),
        (
            "the percentage is cut off",
            lines(lambda s: ",".join(s.split(",")[:4]), **gate_f),
            "no enabled percentage",
        ),
        ("the percentage is not a number", lines(field(4, "nan"), **gate_f), "enabled nan%"),
        ("the counters were multiplexed", lines(field(4, "98.90"), **gate_f), "enabled 98.9%"),
        ("a counter was not counted", lines(field(0, "<not counted>"), **gate_f), "<not counted>"),
        ("the unit is absent", lines(field(1, ""), **gate_f), "unit ''"),
        ("the unit is unknown", lines(field(1, "TiB"), **gate_f), "unit 'TiB'"),
        ("no traffic was counted", lines(field(0, "0"), **gate_f), "nothing counted"),
        ("a count is negative", lines(field(0, "-5"), **gate_f), "count -5"),
        ("a count is infinite", lines(field(0, "inf"), **gate_f), "count inf"),
        ("there are no perf lines", on_first("perf_lines", None, **gate_f), "no counters"),
        (
            "only reads came back",
            on_first("perf_lines", perf_lines(1, 1)[:1], **gate_f),
            "one read and one write",
        ),
        ("a counted run had huge pages", on_first("anon_huge_kb", 2048, **gate_f), "AnonHugePages 2048"),
        (
            "the machine had huge pages",
            on_first("anon_huge_kb", 2048, phase="machine"),
            "machine AnonHugePages is 2048",
        ),
        (
            "the machine's are unread",
            on_first("anon_huge_kb", None, phase="machine"),
            "machine AnonHugePages is None",
        ),
        (
            "huge pages are always on",
            on_first("thp", "[always] madvise never", phase="machine"),
            "transparent huge",
        ),
        ("there is no machine record", without(phase="machine"), "0 machine records"),
        ("a smoke run", on_first("smoke", True, phase="machine"), "not a full run"),
    ]
    after = [
        (
            "nothing was timed",
            lambda rows: [r for r in rows if r["phase"] not in ("time", "warm")],
            "time x4: 0 complete",
        ),
        (
            "the second layout is missing",
            without(phase="time", layout="jcc32"),
            "time x4: 0 complete rounds of 129",
        ),
        ("a guard is missing", without(phase="time", file="text"), "time text: 0 complete rounds of 24"),
        (
            "#3987 missed a guard",
            without(phase="time", file="onebyte", arm="lazy-pages"),
            "time onebyte: 0 complete",
        ),
        ("the run was cut", lambda rows: rows[:-900], "complete rounds"),
        ("a timed decode failed", on_first("failed", "exit 101", **time_f), "failed: time"),
        ("a timed output is wrong", on_first("hash", "0" * 16, **time_f), "wrong output: time"),
        ("a timed output is short", on_first("output_bytes", 5, **time_f), "wrong output: time"),
        ("a time is not a number", on_first("api_ms", float("nan"), **time_f), "no api_ms"),
        ("a time is zero", on_first("api_ms", 0, **time_f), "no api_ms"),
        ("a time is absent", on_first("api_ms", None, **time_f), "no api_ms"),
        ("the peak memory is absent", on_first("maxrss_kb", None, **time_f), "no maxrss_kb"),
        ("a round is there twice", lambda rows: rows + pick(rows, **time_f)[:1], "twice"),
        ("an unregistered arm", on_first("arm", "v2", **time_f), "unregistered"),
        ("an unregistered phase", on_first("phase", "again", **time_f), "unregistered"),
        ("another thread count", on_first("threads", 9, **time_f), "9 threads"),
        ("a timed run had huge pages", on_first("anon_huge_kb", 2048, **time_f), "AnonHugePages 2048"),
        ("a timed run did not report them", on_first("anon_huge_kb", None, **time_f), "AnonHugePages None"),
        ("the kernel could not report them", on_first("anon_huge_kb", -1, **time_f), "AnonHugePages -1"),
    ]
    full = synth(f=0.975)
    short = [r for r in full if r["phase"] not in ("time", "warm")]
    for name, edit, says in before + after:
        early = (name, edit, says) in before
        for good in (short, full) if early else (full,):
            rows = copy.deepcopy(good)
            rows = edit(rows) or rows
            got = score.score(rows)
            assert got["verdict"] == "INVALID", (name, got["verdict"])
            assert any(says in w for w in got["reasons"]), (name, got["reasons"][:4])
            assert "ratios" not in got, name
            if early:
                assert score.gate(rows)["decision"] == "INVALID", name
    # up to a sixth of a cell may be missing, and no more
    for drop, want in ((21, "FRAMES"), (22, "INVALID")):
        rows = [r for r in full if not (r["phase"] == "time" and r["file"] == "x4" and r["round"] < drop)]
        assert score.score(rows)["verdict"] == want, drop
    print(f"test_score.py: {n} verdicts and gates, and {len(before) + len(after)} altered runs refused")


if __name__ == "__main__":
    main()
