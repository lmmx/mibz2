#!/usr/bin/env python3
"""After the run (README.md, "Result"): two comparisons its frozen rule did not ask for. They change no verdict.

station     the slowest station alone (scanner, workers' share or caller) from the same prices, against the replay
service     x4's own measured processor time for each role put into the replay, so that what error is left is scheduling's
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE / "i9")]
import predict as P  # noqa: E402
import score as S  # noqa: E402


def sums(made):
    return sum(b.scan for b in made), sum(b.plan + b.finish for b in made), sum(b.consume for b in made)


def station(contract, threads, file, p):
    engine, workers, made, search = P.blocks(contract, threads, file, p)
    scan, work, consume = sums(made)
    if engine == "stream":
        slowest = max(scan, work / workers, consume)
    else:
        slowest = max((scan + work + consume) / (workers + (engine == "pool")), consume)
    return slowest + search + p["edge"][P.ROUTE[engine]]


def with_service(a, p):
    """x4's wall with each role's measured time on a processor, spread over the blocks as the prices spread it"""
    engine, workers, made, search = P.blocks(a["contract"], a["threads"], "x4", p)
    scan, work, consume = sums(made)
    on = {k: v["on_ms"] for k, v in a["roles"].items()}
    if engine == "stream":
        by = (on["scanner"] / scan, on["worker"] / work, on["caller"] / consume if consume else 0.0)
    else:  # every thread does every kind of work
        by = (sum(on.values()) / (scan + work + consume + search * (workers + (engine == "pool"))),) * 3
        search *= by[0]
    scaled = [P.Block(b.scan * by[0], b.plan * by[1], b.finish * by[1], b.consume * by[2], b.out) for b in made]
    return P.ENGINES[engine](scaled, workers).wall + search * (engine != "stream") + a["head_ms"] + a["tail_ms"]


def main():
    score = json.loads((HERE / "results/score.json").read_text())
    p = P.central(P.fit())
    held = [c for c in score["cells"] if c["held_out"] and c["threads"] > 1]
    pick = {"2 to 20 workers": held, "10 workers": [c for c in held if c["threads"] == 10]}
    out = {"station": {}, "service": []}
    for name, cells in pick.items():
        out["station"][name] = {
            "replay": S.errors([(c["wall_ms"], c["measured_ms"]) for c in cells]),
            "slowest_station": S.errors([(station(c["contract"], c["threads"], c["file"], p), c["measured_ms"]) for c in cells])}
    for a in score["account"]:
        c = next(c for c in score["cells"] if (c["file"], c["contract"], c["threads"]) == ("x4", a["contract"], a["threads"]))
        on, said = (sum(r[k] for r in a["roles"].values()) for k in ("on_ms", "replayed_on_ms"))
        out["service"].append({"contract": a["contract"], "threads": a["threads"], "service_error_pct": 100 * (said / on - 1), "wall_error_pct": c["error_pct"],
                               "wall_error_with_measured_service_pct": 100 * (with_service(a, p) / c["measured_ms"] - 1)})
    (HERE / "results/diagnostics.json").write_text(json.dumps(P.rounded(out), indent=1) + "\n")
    print(json.dumps(P.rounded(out), indent=1))


if __name__ == "__main__":
    main()
