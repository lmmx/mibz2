#!/usr/bin/env python3
"""bench-stream-placement-i9, the cells `bench/release_preflight.py` does not have:
`i9.py run OUT INPUTS BIN_default BIN_jcc32`, `i9.py score OUT`. README.md beside this file holds
the cells, the rule and the predictions, frozen before any data."""
import importlib.util, json, os, subprocess, sys, tempfile, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / "bench"))
import counters

_spec = importlib.util.spec_from_file_location("gate_i9", HERE.parent / "gate/i9.py")
gate = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(gate)
first = gate.first

# (the t for `rounds`' 48 pairs, which the first run's table lacks)
first.T975[47] = 2.012
ROUNDS, TEXT_ROUNDS, SETTLE = 12, 48, float(os.environ.get("SETTLE", "2"))
PRIMARY = ["wikidata-x1", "wikidata-x4", "distinct-1200"]
GUARDS = ["text-x8", "pattern", "random", "mixed"]
COUNTS, PINNED = [8, 10, 12, 16, 20], [8, 10]
# The last two count a thread's reference clocks, and those while its core's other thread was halted: their
# ratio says how much of a decode ran with a core to itself. Reported, never judged
SHARING = [counters.raw("clocks", 0x3C, 0x01), counters.raw("alone", 0x3C, 0x02)]
COUNTED = ("cycles", "ref-cycles", "instructions", "clocks", "alone")
EVENTS = ",".join(["cycles:u", "ref-cycles:u", "instructions:u", *(e + "u" for e in SHARING)])
# (build, placement, threads, inputs); pinned = that many cores, one CPU each
CELLS = (
    [("default", "all", t, PRIMARY + (GUARDS if t in (8, 10, 20) else ["text-x8", "mixed"]) + ["zeros"] * (t == 10)) for t in COUNTS]
    + [("jcc32", "all", 10, PRIMARY + ["text-x8", "pattern", "mixed"])]
    + [("default", "pinned", t, PRIMARY + GUARDS) for t in PINNED]
)


def rounds(place, n):
    """More for text on shared cores, where today's reader alone varies by a tenth from decode to decode"""
    return TEXT_ROUNDS if (place, n) == ("all", "text-x8") else ROUNDS


def grid():
    for build, place, t, names in CELLS:
        for n in names:
            yield build, place, t, n, ["serial", "api"]


def decode(exe, arm, path, threads, cpus=None, check=False):
    """`first.decode` under `perf stat`, whose counts say whether a slow decode ran more work or a slower clock"""
    with tempfile.NamedTemporaryFile() as f:
        cmd = ["perf", "stat", "-x", ",", "-e", EVENTS, "-o", f.name, "--", exe, arm, path, str(threads)]
        p = subprocess.run(cmd + ["check"] * check, capture_output=True, text=True,
                           preexec_fn=(lambda: os.sched_setaffinity(0, cpus)) if cpus else None)
        if p.returncode:
            raise SystemExit(f"{arm} {path}: exit {p.returncode}: {p.stderr[-800:]}")
        got = {k.split(":")[0]: v[0] for k, v in counters.parse_perf(f.name).items()}
    f = p.stdout.rstrip("\n").split("\t")
    return {"wall": float(f[2]), "cpu": float(f[3]), "rss": int(f[4]), "bytes": int(f[5]), "crc": f[6],
            **{e: got.get(e) for e in COUNTED}}


def run(out, inputs, bins):
    one = first.cores()
    path = lambda n: str(inputs / f"{n}.bz2")
    refs = {}
    with (out / "exact.jsonl").open("w") as o:
        for build, place, t, n, arms in grid():
            for arm in arms:
                r = decode(bins[build], arm, path(n), t, check=True)
                print(json.dumps({"build": build, "threads": t, "input": n, "arm": arm, **r}), file=o, flush=True)
                if refs.setdefault(n, (r["bytes"], r["crc"])) != (r["bytes"], r["crc"]):
                    raise SystemExit(f"{n} {build} {arm} {t}: output differs")
    with (out / "rows.jsonl").open("w") as o:
        for build, place, t, n, arms in grid():
            if place == "pinned" and len(one) < t:
                raise SystemExit(f"pinned {t} needs {t} cores, have {len(one)}")
            cpus = set(one[:t]) if place == "pinned" else None
            for i in range(-1, rounds(place, n)):  # (round -1 is a warm-up, dropped)
                for arm in arms if i % 2 else arms[::-1]:
                    time.sleep(SETTLE)
                    r = decode(bins[build], arm, path(n), t, cpus)
                    if r["bytes"] != refs[n][0]:
                        raise SystemExit(f"{n} {arm}: {r['bytes']} bytes")
                    if i >= 0:
                        print(json.dumps({"build": build, "place": place, "threads": t, "input": n,
                                          "round": i, "arm": arm, **r}), file=o, flush=True)


def verdict(c):
    """`c[(build, place, threads, input)]` = the new reader over `serial`, wall [ratio, low, high]"""
    lines, passed = [], {}
    for place, counts in (("all", COUNTS), ("pinned", PINNED)):
        for t in counts:
            mine = [(k[3], v) for k, v in c.items() if (k[1], k[2]) == (place, t)]
            no = gate.admits([v for n, v in mine if n in PRIMARY], [(n, v) for n, v in mine if n not in PRIMARY])
            lines.append(f"{place} {t}: {no or 'passes'}")
            passed[place, t] = not no
    # (each placement is taken from eight threads up or not at all)
    took = [p for p, counts in (("all", COUNTS), ("pinned", PINNED)) if all(passed[p, t] for t in counts)]
    return lines, "ACCEPT" if len(took) == 2 else f"PARTIAL {took[0]}" if took else "REJECT"


def slow(rows):
    """The decodes 20 ms and 15% over their cell's median, and whether the clock or the work was off"""
    med = lambda v: sorted(v)[len(v) // 2]
    for (*cell, arm), g in rows.items():
        m = med([r["wall"] for r in g.values()])
        for i, r in sorted(g.items()):
            if r["wall"] < max(m + 0.02, 1.15 * m):
                continue
            why = "not counted"
            if all(x[e] for x in g.values() for e in ("cycles", "ref-cycles", "instructions")):
                clock = r["cycles"] / r["ref-cycles"] / med([x["cycles"] / x["ref-cycles"] for x in g.values()])
                cycles, ins = (r[e] / med([x[e] for x in g.values()]) for e in ("cycles", "instructions"))
                kind = "clock" if clock <= 0.9 and cycles <= 1.1 else "work" if ins >= 1.1 else "stalls" if cycles >= 1.1 else "waiting"
                why = f"{kind}: clock {clock:.2f}, cycles {cycles:.2f}, instructions {ins:.2f} of the median"
            yield f"slow: {' '.join(map(str, cell))} {arm} round {i}: {r['wall'] * 1e3:.0f} ms against {m * 1e3:.0f}, {why}"


def alone(g):
    """The median share of a cell's thread time spent with the core's other thread halted, if counted"""
    got = sorted(r["alone"] / r["clocks"] for r in g.values() if r.get("clocks") and r.get("alone") is not None)
    return f"{got[len(got) // 2]:.2f}" if len(got) == len(g) else "?"


def score(out):
    rows = {}
    for l in (out / "rows.jsonl").open():
        r = json.loads(l)
        rows.setdefault((r["build"], r["place"], r["threads"], r["input"], r["arm"]), {})[r["round"]] = r
    text, c = [], {}
    for build, place, t, n, (a, b) in grid():
        got = [rows.get((build, place, t, n, x), {}) for x in (b, a)]
        if any(sorted(g) != list(range(rounds(place, n))) for g in got):
            raise SystemExit(f"incomplete cell {build} {place} {t} {n}")
        rs = {m: first.ratio(*([max(g[i][m], 1e-2 if m == "cpu" else 0) for i in range(rounds(place, n))] for g in got))
              for m in ("wall", "cpu", "rss")}
        c[build, place, t, n] = rs["wall"]
        mib = max(r["rss"] for r in got[0].values()) - min(r["rss"] for r in got[1].values())
        text.append(f"{build:7} {place:6} {t:2} {n:13} {b:4} " + "  ".join(
            f"{m} {v[0]:.3f} [{v[1]:.3f}, {v[2]:.3f}]" for m, v in rs.items()) + f"  at most {mib / 1024:+.0f} MiB  alone {alone(got[0])} against {alone(got[1])}")
    lines, v = verdict(c)
    text += [*slow(rows), *lines, "VERDICT " + v]
    (out / "summary.txt").write_text("\n".join(text) + "\n")
    (out / "verdict.txt").write_text(text[-1] + "\n")
    print("\n".join(text))


if __name__ == "__main__":
    if sys.argv[1] == "run":
        run(Path(sys.argv[2]), Path(sys.argv[3]), {"default": sys.argv[4], "jcc32": sys.argv[5]})
    else:
        score(Path(sys.argv[2]))
