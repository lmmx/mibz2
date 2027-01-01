#!/usr/bin/env python3
"""#4233's reader after the event: how much of its forecast's miss was work, and what the replay makes of the rest.

A hindcast. Its walls were known when this was written, nothing is fitted to them, and no frozen prediction changes.
The reader's scheduling is the `pool` engine's (nine workers, and a caller that decodes when its next block is not
ready) with its own 12 MiB cap and `cores + 2` floor. Its processor time is the measured one, spread over the blocks as
0.5.42's in-memory prices have it. `hindcast_4233.py` prints README.md's table."""
import inspect
import json
import math
import statistics
from pathlib import Path

import predict as P
import replay as R

VERDICT = json.loads((Path(__file__).resolve().parents[2] / "composition-probes/stream-critpath/readback/verdict.json").read_text())
FORECAST = {"wall_ms": (26.5, 29.5), "cpu_ms": (215, 228)}  # wikidata, #4233's FORECAST.md section 3

# The lent arm's timed call begins by reading the whole file on one thread, before any decoding (`read_s`, the median of
# its samples in the run's evidence bundle). A page-cache copy, so its processor time is taken as its wall.
LENT_READ_MS = 16.3


def median(kind: str, file: str, arm: str = "cand") -> float:
    return statistics.mean(VERDICT[f"{kind}_ms_10t"][f"{file} {arm}-{layout}"] for layout in "DJ")


def engine():
    """`pool` with #4233's limits, the source otherwise as it is"""
    source = inspect.getsource(R.pool)
    for a, b in (("POOL_READY", "STREAM_READY"), ("min(cores + 4,", "min(cores + 2,")):
        if source.count(a) != 1:
            raise SystemExit(f"replay.py's pool has changed: {a}")
        source = source.replace(a, b)
    space = dict(vars(R))
    exec(source, space)  # noqa: S102
    return space["pool"]


def wall(copies: int, cpu: float, caller: float) -> float:
    """`caller` ms of the processor time are the caller's own hashing and copying, in order of the bytes"""
    made = P.blocks("memory", 10, "x1", P.PLAIN)[2] * copies
    have, out = sum(b.scan + b.plan + b.finish + b.consume for b in made), sum(b.out for b in made)
    k = (cpu - caller) / have
    return engine()([R.Block(b.scan * k, b.plan * k, b.finish * k, b.consume * k + caller * b.out / out, b.out) for b in made], 9).wall


def main() -> None:
    f = {k: statistics.mean(v) for k, v in FORECAST.items()}
    w, c = median("wall", "wikidata"), median("cpu", "wikidata")
    work, total = math.log(c / f["cpu_ms"]), math.log(w / f["wall_ms"])
    print(f"wikidata: wall {w:.1f} against {f['wall_ms']:.1f}, {100 * math.expm1(total):+.0f}% = work {100 * math.expm1(work):+.0f}% x cores busy {c / w:.2f} for {f['cpu_ms'] / f['wall_ms']:.2f} ({100 * math.expm1(total - work):+.0f}%); work is {100 * work / total:.0f}% of it")
    cpu, got = median("cpu", "wikidata-x4"), median("wall", "wikidata-x4")
    copy = VERDICT["cpu_ms_10t"]["wikidata-x4 cand-D"] - VERDICT["cpu_ms_10t"]["wikidata-x4 cand-lent-D"]
    lent = [VERDICT[f"{k}_ms_10t"]["wikidata-x4 cand-lent-D"] for k in ("cpu", "wall")]
    # the caller copies and hashes; lent, it only hashes, which is taken as between none and half of the copy
    decoding = [x - LENT_READ_MS for x in lent]
    for name, (cpu_, got_), callers in (("read", (cpu, got), (0.0, copy, 1.5 * copy)), ("lent, decoding alone", decoding, (0.0, 0.5 * copy))):
        for caller in callers:
            r = wall(4, cpu_, caller)
            print(f"wikidata-x4 {name}: {cpu_:.0f} ms of processor time, {caller:3.0f} of it the caller's own: replay {r:.1f}, measured {got_:.1f} ({100 * (r / got_ - 1):+.0f}%)")


if __name__ == "__main__":
    main()
