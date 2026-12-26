"""Verdicts on synthetic runs, and one test for each way a run could look complete and not be"""

import copy
import json
import math
import random

import plan
import score


def synth(grid, effect, sd=0.03, seed=1, **fields):
    """A complete run. `effect(build, corpus, arm)` is the arm's true wall time against the first's."""
    rng = random.Random(seed)
    cores = [f"{c},{c + 10}" for c in range(plan.CORES)]
    rows = [
        {"phase": "machine", "grid": grid, "smoke": False, "thp": "always [madvise] never"}
        | {"anon_huge_kb": 0, "cpus": 20, "cores": cores}
    ]

    def row(phase, b, a, c, r):
        n, digest = plan.CORPORA[c]
        x = {"phase": phase, "build": b, "arm": a, "corpus": c, "round": r, "output_bytes": n}
        x |= {
            "anon_huge_kb": 0,
            "user_us": 10**6,
            "sys_us": 10**5,
            "minflt": 5,
            "maxrss_kb": 900_000,
        }
        x["call_ms"] = 126 * effect(b, c, a) * math.exp(rng.gauss(0, sd / 2**0.5))
        if phase == "verify":
            x["fnv64"] = digest
        if grid == "lifecycle":
            return x | {"threads": 10}
        x["asked"] = 10
        if a != "ship":
            p, f, pinned = plan.SMT_SHAPE[a]
            x |= {"pretend": False, "planners": p if c in plan.WIKIDATA else 8, "finishers": f}
            x |= {"pinned": pinned, "blocks": 1724, "planned": 1724, "plan_ns": 9, "finish_ns": 5}
            x |= {"finished_by_finishers": 1500 if f else 0, "peak_buffers": 40}
            x |= {"finishers_ns": 4 if f else 0, "peak_bytes": 11_000_000, "epochs": 1}
        return x | {k: v(b, c, a) for k, v in fields.items()}

    rows += [row("verify", b, a, c, 0) for b, a, c in plan.verifications(grid)]
    for (b, c), (arms, every) in plan.GRIDS[grid]["cells"].items():
        for r in plan.rounds(grid, every):
            rows += [row("time", b, a, c, r) for a in arms]
    return rows


def two(life, t16, joint=1.0, only=plan.WIKIDATA, elsewhere=1.0):
    def effect(_, corpus, arm):
        if corpus not in only:
            return elsewhere if arm != "base" else 1.0
        both = life * t16 * joint
        return {"base": 1.0, "life": life, "t16": t16, "life_t16": both}[arm]

    return effect


def arms(**by):
    return lambda _b, _c, arm: by.get(arm, 1.0)


def verdicts():
    def says(grid, effect, want, **k):
        got = score.score(grid, synth(grid, effect, **k))
        assert got["verdict"] == want, (want, got["verdict"], json.dumps(got)[:1500])
        return got

    says("lifecycle", two(0.98, 0.98), "ADOPT_BOTH")
    says("lifecycle", two(0.98, 1.0), "ADOPT_LIFE", seed=5)
    says("lifecycle", two(1.02, 0.97), "ADOPT_T16")
    says("lifecycle", two(1.0, 1.0), "NO_CHANGE", sd=0.004, seed=8)
    # each helps alone and they do not add: the better one goes, not the pair
    got = says("lifecycle", two(0.95, 0.97, joint=1.05), "ADOPT_LIFE")
    assert got["interaction"][1] > 1.0
    # both effects positive on Wikidata, but the text guard loses 3%
    says(
        "lifecycle",
        lambda b, c, a: 1.03 if c == "text" and a != "base" else two(0.97, 0.97)(b, c, a),
        "OWNER",
    )

    # a change that passes over both levels while its own arm shows a guard loss is Louis's to decide
    def split(b, c, arm):
        if c == "text":
            return {"life": 1.025, "life_t16": 0.985}.get(arm, 1.0)
        return two(0.97, 1.0)(b, c, arm)

    got = says("lifecycle", split, "OWNER", sd=0.01)
    assert got["factor"]["life"]["reading"] == "PASS"
    # one layout alone does not carry it
    lone = lambda b, c, a: two(0.97, 0.97)(b, c, a) if b == "default" else two(1.02, 1.02)(b, c, a)  # noqa: E731
    says("lifecycle", lone, "OWNER")

    fast = arms(free8=0.9, free10=0.88, sib8=0.9, sib10=0.87)
    got = says("smt", fast, "PURSUE")
    assert got["read"] == ["free10", "sib10"]
    assert says("smt", arms(free8=0.88, free10=0.93), "PURSUE")["read"][0] == "free8"
    says("smt", arms(sib8=0.88), "NEEDS_PINNING")
    says("smt", arms(sib10=0.88), "NEEDS_PINNING")
    says("smt", arms(free8=1.04, free10=1.05, sib8=1.03, sib10=1.02), "STOP")
    says("smt", arms(free8=0.965, free10=0.965, sib8=0.965, sib10=0.965), "SMALL")
    # one layout alone does not carry it
    says("smt", lambda b, c, a: fast(b, c, a) if b == "default" else 1.0, "SMALL")
    # a gain the new pool has without any finisher is not the finishers'
    says("smt", arms(free0=0.9, free8=0.9, free10=0.9, pin0=0.9, sib8=0.9, sib10=0.9), "SMALL")
    says("smt", lambda b, c, a: 1.09 if c == "text" and a == "free10" else fast(b, c, a), "OWNER")
    says("smt", fast, "OWNER", maxrss_kb=lambda _b, _c, a: 1_100_000 if a == "free10" else 900_000)
    known_rates()


def known_rates():
    """The rate of a busy core comes back from rows made with it, whatever part planners finished."""
    plan_ms, finish_ms = 660.0, 340.0
    for rate, planner in ((1.0, 0.5), (1.1, 0.55), (1.1, 0.7), (1.3, 0.65), (1.5, 0.6)):
        for own in (0.0, 0.2):  # the part of the finishing that planners did themselves
            theirs = (1 - own) * finish_ms / (rate - planner)
            # beside a finish a planner gets `planner` of a core's speed, else all of it
            busy = plan_ms + own * finish_ms + theirs * (1 - planner)
            assert busy > theirs
            sib = {"plan_ns": busy - own * finish_ms, "finishers_ns": theirs}
            sib |= {"finish_ns": theirs + own * finish_ms}
            pin = {"plan_ns": plan_ms, "finish_ns": finish_ms, "finishers_ns": 0}
            worked = ("free8", "free10", "sib8", "cores10")
            of = lambda k: (
                lambda _b, _c, a: (  # noqa: E731
                    sib[k] if a == "sib10" else pin[k] or int(a in worked)
                )
            )
            rows = synth("smt", lambda *_: 1.0, **{k: of(k) for k in pin})
            got = score.score("smt", rows)["two_threads_of_a_core"]["rate"]
            assert all(abs(x - rate) < 1e-9 for x in got), (rate, planner, own, got)


GOOD = {}


def invalid(grid, name, edit, says):
    rows = copy.deepcopy(GOOD[grid])
    rows = edit(rows) or rows
    got = score.score(grid, rows)
    assert got["verdict"] == "INVALID" and set(got) == {"verdict", "reasons", "reason_count"}, (
        grid,
        name,
    )
    assert any(says in w for w in got["reasons"]), (grid, name, got["reasons"][:4])


def first(rows, **want):
    return next(r for r in rows if all(r.get(k) == v for k, v in want.items()))


def put(field, value, **want):
    def edit(rows):
        r = first(rows, **want)
        r.pop(field, None)
        if value is not None:
            r[field] = value

    return edit


def drop(n, **want):
    def edit(rows):
        gone = [id(r) for r in rows if all(r.get(k) == v for k, v in want.items())][:n]
        return [r for r in rows if id(r) not in gone]

    return edit


def refusals():
    time = {"phase": "time"}
    for grid, arm in (("lifecycle", "life"), ("smt", "free10")):
        GOOD[grid] = synth(grid, lambda *_: 1.0)
        for name, edit, says in [
            ("no machine", drop(1, phase="machine"), "0 machine records"),
            ("smoke", put("smoke", True, phase="machine"), "not a full run"),
            ("the other grid", put("grid", "other", phase="machine"), "not a full run"),
            ("huge pages", put("anon_huge_kb", 2048, phase="machine"), "AnonHugePages is 2048"),
            ("huge pages unread", put("anon_huge_kb", None, phase="machine"), "is None"),
            ("huge always", put("thp", "[always] madvise never", phase="machine"), "transparent"),
            ("eight cores", put("cores", ["0,8"], phase="machine"), "cores"),
            ("not hashed", drop(1, phase="verify", arm=arm, corpus="text"), "not hashed"),
            ("wrong hash", put("fnv64", "0", phase="verify", arm=arm), "output of"),
            ("hashed twice", lambda rs: [*rs, first(rs, phase="verify")], "output of"),
            ("wrong length", put("output_bytes", 5, **time), "wrong length"),
            ("failed", put("failed", "boom", **time), "failed"),
            ("no time", put("call_ms", None, **time), "no time"),
            ("nan", put("call_ms", math.nan, **time), "no time"),
            ("zero", put("call_ms", 0, **time), "no time"),
            ("a truth value", put("call_ms", True, **time), "no time"),
            ("no memory", put("maxrss_kb", None, **time), "no time"),
            ("process huge pages", put("anon_huge_kb", -1, **time), "AnonHugePages -1"),
            ("twice", lambda rs: [*rs, first(rs, phase="time")], "twice"),
            ("another arm", put("arm", "new", **time), "unregistered"),
            ("another round", put("round", 999, **time), "unregistered"),
            ("another phase", put("phase", "extra", **time), "unregistered"),
            ("short", drop(9, phase="time", corpus="text", arm=arm), "complete rounds"),
            ("a cell gone", drop(999, phase="time", corpus="distinct"), "0 complete rounds"),
        ]:
            invalid(grid, name, edit, says)
        # one lost record leaves its round out and no more
        rows = drop(1, phase="time", corpus="x4", arm=arm)(copy.deepcopy(GOOD[grid]))
        assert score.score(grid, rows)["verdict"] != "INVALID"
    invalid("lifecycle", "eight threads", put("threads", 8, **time), "8 threads")
    invalid("lifecycle", "the tests' entry", put("direct", True, **time), "not decode_parallel")
    for name, edit, says in [
        ("not pinned", put("pinned", 19, phase="time", arm="sib10"), "pinned"),
        ("pretended", put("pretend", True, phase="time", arm="sib10"), "pretended"),
        (
            "fewer planners",
            put("planners", 8, phase="time", arm="free10", corpus="x4"),
            "8 planners",
        ),
        ("fewer asked", put("asked", 2, phase="time"), "asked for 2"),
        ("no work", put("plan_ns", 0, phase="time", arm="pin0"), "no account"),
        ("no peak", put("peak_bytes", None, phase="time", arm="pin0"), "no account"),
        ("no role's time", put("finishers_ns", None, phase="time", arm="sib8"), "took None"),
        ("too much time", put("finishers_ns", 6, phase="time", arm="sib8"), "took 6"),
        ("planned twice", put("planned", 1725, phase="time", arm="free8"), "1725 plans"),
        ("too many buffers", put("peak_buffers", 41, phase="time", arm="free8"), "41 buffers"),
        ("too many bytes", put("peak_bytes", 40 << 20, phase="time", arm="sib8"), "at once"),
        (
            "no finisher worked",
            put("finished_by_finishers", 0, phase="time", arm="free10", corpus="x4"),
            "finished 0",
        ),
        (
            "finishers unread",
            put("finished_by_finishers", None, phase="time", arm="free10"),
            "finished None",
        ),
        (
            "finishers in a control",
            put("finished_by_finishers", 3, phase="time", arm="pin0"),
            "finished 3",
        ),
    ]:
        invalid("smt", name, edit, says)

    def idle(rows):
        for r in rows:
            if r.get("arm") == "sib8":
                r["finished_by_finishers"] = 700

    invalid("smt", "idle finishers", idle, "under half of the work")

    # a control whose finishers did little, or nothing, costs its own comparisons and no verdict
    want = score.score("smt", GOOD["smt"])
    for done, took in ((700, 4), (0, 0)):
        rows = copy.deepcopy(GOOD["smt"])
        for r in rows:
            if r.get("arm") == "cores10":
                r |= {"finished_by_finishers": done, "finishers_ns": took}
        got = score.score("smt", rows)
        assert got["verdict"] == want["verdict"]
        for name, v in want["controls"].items():
            assert got["controls"][name] == (None if "cores10" in name else v), name


def main():
    assert abs(score.t_crit(11) - 2.20099) < 1e-3 and abs(score.t_crit(63) - 1.99834) < 1e-3
    for g in plan.GRIDS.values():
        for a, _ in g["cells"].values():
            lead = [plan.order(a, i)[0] for i in range(2 * len(a))]
            assert all(lead.count(x) == 2 for x in a), lead
    verdicts()
    refusals()
    print("score.py: every verdict reached, every fault refused")


if __name__ == "__main__":
    main()
