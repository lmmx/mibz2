"""One registered comparison. Reject partial grids and mismatched decodes."""
import json
import math
from pathlib import Path
import random
from statistics import fmean, median
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure
import cooperative as coop

PLAN = ROOT / "bench/cooperative/bench-ordered-rank-j3-i9.json"
DIGEST = "0bb184f44d120804"
GB = .838800784
CYCLE = 8
DRAWS = 20000
SEED = 3940232


def arm_stats(series):
    api = median(x["api_s"] for x in series)
    return dict(api_ms=1000 * api, gb_s=GB / api,
                median_wall_ms=1000 * median(x["wall"] for x in series),
                median_cpu_s=median(x["cpu"] for x in series),
                rss_median_kib=median(x["rss_kb"] for x in series),
                rss_peak_kib=max(x["rss_kb"] for x in series))


def interval(pairs, batch_len):
    # Resample each balanced cycle (D and J together) within its batch.
    if len(pairs) % batch_len or batch_len % CYCLE:
        raise ValueError("incomplete cycle")
    block = [fmean(pairs[k:k+CYCLE]) for k in range(0,len(pairs),CYCLE)]
    b = batch_len // CYCLE
    rng = random.Random(SEED)
    scores = []
    for _ in range(DRAWS):
        score = sum(block[j + rng.randrange(b)] for j in range(0,len(block),b)
                    for _ in range(b))
        scores.append(math.exp(score / len(block)))
    scores.sort()
    return [scores[DRAWS//40 - 1], scores[39*DRAWS//40 - 1]]


def compare(plan, batches):
    samples = measure.verify_grid(plan, batches)
    for s in samples:
        if s.get("hash") != DIGEST or s.get("termination") != "success":
            raise ValueError("output or termination mismatch")
        if type(s.get("rss_kb")) is not int or s["rss_kb"] <= 0:
            raise ValueError("missing RSS")
        for k in ("read_s", "api_s", "verify_s"):
            v = s.get(k)
            if not isinstance(v,(int,float)) or not math.isfinite(v) or not 0 < v <= s["wall"]:
                raise ValueError(f"invalid {k}")
    scores = {}
    combined = []
    n = plan["rounds_per_batch"]
    for build, suffix in (("default",""), ("jcc32","32")):
        def series(label):
            return [x for x in samples if x["arm"].partition("@")[0] == label + suffix]
        c, t = series("base"), series("ordered")
        if not c or [x["round"] for x in c] != [y["round"] for y in t]:
            raise ValueError("incomplete pairing")
        ratios = [math.log(y["api_s"] / x["api_s"]) for x,y in zip(c,t)]
        combined.append(ratios)
        predicted = plan["prediction"][build]["api_ratio"]
        ratio = math.exp(fmean(ratios))
        ctrl, candidate = arm_stats(c), arm_stats(t)
        scores[build] = dict(
            control=ctrl, ordered=candidate, pairs=len(ratios), wins=sum(r<0 for r in ratios),
            api_ratio=ratio, api_ratio_ci=interval(ratios,n),
            forecast_api_ratio=predicted, miss_pp=100*(ratio-predicted),
            median_paired_ratio=math.exp(median(ratios)),
            ms_for_measured_control=ctrl["api_ms"]*predicted,
            ms_difference_at_control=ctrl["api_ms"]*(ratio-1),
            rss_ratio=candidate["rss_median_kib"]/ctrl["rss_median_kib"],
            cpu_ratio=math.exp(fmean(math.log(y["cpu"]/x["cpu"]) for x,y in zip(c,t))),
            by_batch=[math.exp(fmean(ratios[i:i+n])) for i in range(0,len(c),n)],
            by_order={order:math.exp(fmean(r for x,y,r in zip(c,t,ratios)
                        if (x["position"]<y["position"])==base_first))
                      for order,base_first in (("base_first",True), ("ordered_first",False))},
        )
    pooled = [fmean(r) for r in zip(*combined)]
    ci = interval(pooled,n)
    keep = (all(b["api_ratio"] < 1 and b["rss_ratio"] <= 1.01 for b in scores.values())
            and ci[1] < 1)
    return dict(verdict="KEEP" if keep else "STOP", builds=scores,
                pooled=math.exp(fmean(pooled)), pooled_ci=ci)


def readback(path, pin):
    plan = json.loads(PLAN.read_bytes())
    digest = coop.registration_digest(plan)
    identity = json.loads((path / "identity.json").read_bytes())
    report = json.loads((path / "completeness.json").read_bytes())
    if (json.loads((path / "plan.json").read_bytes()) != plan
            or report["completeness"] != "final" or report["registration"] != digest
            or identity["registration"] != digest or identity["pin"] != pin):
        raise ValueError("requires final evidence for the exact registration and ready pin")
    rows = coop.verify(path, plan, identity)
    return dict(pin=pin, registration=digest, **compare(plan, rows))


if __name__ == "__main__":
    print(json.dumps(readback(Path(sys.argv[1]),sys.argv[2]), indent=2))
