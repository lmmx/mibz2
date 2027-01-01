"""Score frozen forecasts. All ratios are alternative / reference."""
import json
from pathlib import Path
import random
from statistics import mean, median

from collect import ARMS, CELLS, CONTRASTS
from events import load
from predict import interval

MODELS = ("overlap", "add", "max", "unchanged")


def direction(ratio):
    return "faster" if ratio < .97 else "slower" if ratio > 1.03 else "level"


def paired(a,b):
    return [x/y for x,y in zip(a,b,strict=True)]


def change_row(samples, pred, ref, alt, draws):
    obs = paired(samples[alt], samples[ref])
    point = median(obs)
    ci = interval(median(obs[i] for i in ix) for ix in draws)
    ratios = {m: pred[alt][m]/pred[ref][m] for m in MODELS}
    return dict(ref=ref, alt=alt, observed=point, interval=ci,
                resolved=direction(ci[0]) == direction(ci[1]), predicted=ratios,
                relative_error={m: v/point-1 for m,v in ratios.items()},
                hits={m: direction(v) == direction(point) for m,v in ratios.items()})


def score(panels):
    rng = random.Random(4233)
    changes = []
    walls = []
    # Resample matched rounds together within a panel for aggregate uncertainty.
    boot = {m: {"direction": [], "wall_mape": [], "ratio_mape": []} for m in MODELS}
    replicas = []
    for key, (samples, predictions, pairs) in panels.items():
        n = len(next(iter(samples.values())))
        draws = [rng.choices(range(n),k=n) for _ in range(2000)]
        for alt,series in samples.items():
            obs = median(series)
            pred = {m: predictions[alt][m] for m in MODELS}
            walls.append(dict(cell=key, arm=alt, observed=obs,
                              interval=interval(median(series[i] for i in ix) for ix in draws),
                              predicted=pred, relative_error={m: v/obs-1 for m,v in pred.items()}))
        for ref,alt in pairs:
            changes.append(dict(cell=key, **change_row(samples,predictions,ref,alt,draws)))
        replicas.append((samples,predictions,pairs,draws))
    for i in range(2000):
        for m in MODELS:
            wh, hits, re = [], [], []
            for samples,pred,pairs,draws in replicas:
                ix = draws[i]
                wh.extend(abs(pred[a][m]/median(v[j] for j in ix)-1) for a,v in samples.items())
                for ref,alt in pairs:
                    obs = median(samples[alt][j]/samples[ref][j] for j in ix)
                    ratio = pred[alt][m]/pred[ref][m]
                    hits.append(direction(ratio) == direction(obs))
                    re.append(abs(ratio/obs-1))
            for metric,values in zip(("direction","wall_mape","ratio_mape"),(hits,wh,re)):
                boot[m][metric].append(mean(values))
    stats = {}
    resolved = [c for c in changes if c["resolved"]]
    for m in MODELS:
        stats[m] = dict(correct=sum(c["hits"][m] for c in changes), n=len(changes),
                        resolved_correct=sum(c["hits"][m] for c in resolved), resolved=len(resolved),
                        direction=mean(c["hits"][m] for c in changes),
                        wall_mape=mean(abs(r["relative_error"][m]) for r in walls),
                        ratio_mape=mean(abs(r["relative_error"][m]) for r in changes),
                        ranges={k:interval(v) for k,v in boot[m].items()})
    return dict(stats=stats, changes=changes, wall=walls)


def retrospective():
    h = json.loads(Path("history.json").read_text())["spread"]
    return score({"spread": ({t:r["samples"] for t,r in h.items()}, h,
                             [("10",t) for t in h if t != "10"])})


def prospective():
    _, timing, _ = load("test")
    forecasts = json.loads(Path("forecast.json").read_text())
    panels = {}
    for f,w in CELLS["test"]:
        key = f"{f}-{w}"
        series = {a:[timing[f,w,a,r]["wall"]/1e6 for r in range(7)] for a in ARMS}
        panels[key] = series, forecasts[key], CONTRASTS
    result = score(panels)
    stats = result["stats"]
    o = stats["overlap"]
    ok = o["direction"] >= .75 and o["wall_mape"] <= .1 and all(
        o["ratio_mape"] < stats[m]["ratio_mape"] for m in MODELS[1:])
    result["decision"] = "PASS" if ok else "STOP"
    return result


if __name__ == "__main__":
    import sys
    for arg in sys.argv[1:]:
        result = {"history": retrospective, "test": prospective}[arg]()
        print(arg, result.get("decision", "historical"), result["stats"])
        Path(arg + "-scores.json").write_text(json.dumps(result, indent=2)+"\n")
