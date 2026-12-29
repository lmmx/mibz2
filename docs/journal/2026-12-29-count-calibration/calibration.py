"""Replay published fits and two paired out-of-sample comparisons. No benchmarks.
Python 3.11+ and NumPy. Paths relative to a mibz2 checkout. See README.md.
"""
import argparse
import csv
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
import tarfile

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
R = ROOT / "research"
COST = R / "cost-map"
RES = COST / "results"
sys.path.insert(0, str(COST))
import plan

CELLS = ("default-w1", "default-w10", "jcc32-w1", "jcc32-w10")
RUN = "run-20261218T105848Z"
METRICS = ("min", "med")
LONG = "long_spells"
NEW = "sealed_long"
M3 = HERE/"m3.tsv"


def extract(path):
    """Return deterministic text from 4 x 233 x 25 raw ns observations."""
    assert sha256(path.read_bytes()).hexdigest() == "b0d5f0f30f8dd99289aa3150d33950b0102e5fcbaf6e26dad0ada2fcba51d40e"
    columns = {}
    crc = {}
    with tarfile.open(path, "r:gz") as tf:
        for cell in CELLS:
            text = tf.extractfile(f"{RUN}/m3/{cell}.tsv").read().decode()
            records = {}
            for line in text.splitlines()[1:]:
                fields = line.split()
                b = int(fields[0])
                assert crc.setdefault(b, fields[1]) == fields[1] and b not in records
                reps = sorted(map(int, fields[2:]))
                assert len(reps) == 25 and reps[0] > 0
                records[b] = (reps[0], reps[12])
            assert len(records) == len(crc) == 233
            for j, metric in enumerate(METRICS):
                columns[cell+"-"+metric] = {b: r[j] for b, r in records.items()}
    out = io.StringIO()
    w = csv.writer(out, delimiter="\t", lineterminator="\n")
    w.writerow(["block", "crc", *columns])
    for b in sorted(crc):
        w.writerow([b, crc[b], *(col[b] for col in columns.values())])
    return out.getvalue()


def table(p):
    with p.open() as src:
        return list(csv.DictReader((r for r in src if not r.startswith("#")), delimiter="\t"))


def indexed(p, **keys):
    rows = [r for r in table(p) if all(r[k] == v for k, v in keys.items())]
    d = {int(r["block"]): r for r in rows}
    assert len(rows) == len(d)
    return d


def column(data, k):
    return np.array([float(data[b][k]) for b in ids])


def inputs():
    global ids, base, sealed, edited, delta, windows, hold, x, prices, chase
    costs = indexed(RES/"block-costs.tsv", is_open="1")
    ids = sorted(costs)
    assert len(ids) == 233
    fp = R/"distillate/results/footprint-233.tsv"
    long = indexed(fp, stage="long")
    ev = indexed(fp, stage="evac")
    chase = indexed(fp, stage="chase")
    ledger = indexed(HERE.parent/"2026-12-29-evacuation-census/blocks.tsv")
    edits = indexed(R/"composition-probes/ordered-phrase-column/edits.tsv", arm="id")
    counts = indexed(R/"composition-probes/carried-facts/results/counts.tsv")
    checks = indexed(R/"distillate/checks.tsv")
    m3 = indexed(M3)
    vm = indexed(RES/"stage-times-vm.tsv", is_open="1")
    walk = indexed(R/"distillate/results/walktime-vm.tsv")
    for d in (long, ev, chase, ledger, edits, checks, m3, vm, walk):
        assert sorted(d) == ids
    assert all(m3[b]["crc"] == checks[b]["crc"] == checks[b]["decoder_crc"] for b in ids)
    x = {k: column(costs, k) for k in ("m", "n", LONG, "rle1_runs", "evac_codes")}
    for d in (long, edits, checks, walk, counts):
        assert np.array_equal(x["m"], column(d, "m"))
    assert np.array_equal(x["evac_codes"], column(ledger, "plain"))
    base = x[LONG]
    sealed = column(long, "loads")-column(long, "stores")
    edited = column(edits, "post_long")
    delta = sealed-base
    assert np.array_equal(sealed, column(edits, NEW))
    assert np.array_equal(sealed, column(counts, "longs"))
    assert np.array_equal(delta, column(counts, "legacy_inner"))
    assert delta.min() == 0 and delta.sum() == 341 and np.count_nonzero(delta) == 30
    (grid,) = [r for r in table(RES/"param-sweep-grid.tsv") if r["limit"] == r["inline"] == "16"]
    assert int(grid[LONG]) == sealed.sum()
    real = [r for r in table(R/"explorations/long-visit-residual/results/totals.tsv") if r["stream"] == "real" and int(r["codes"]) == x["m"].sum()]
    assert real and all(int(r["long_visits"]) == edited.sum() for r in real)
    prices = json.loads((RES/"i9-prices.json").read_text())
    assert base.sum() == prices["counts_x1"][LONG] == prices["counts_x4"][LONG]/4
    manifest = json.loads((ROOT/"bench/wikidata.json").read_text())
    stream = [w["name"] for w in manifest["windows"] for _ in range(w["blocks"])]
    assert len(stream) == 431
    windows = np.array([stream[b] for b in ids])
    hold = np.array([edits[b]["split"] == "hold" for b in ids])
    assert np.array_equal(hold, np.arange(233) >= 117)
    stores = column(ev, "stores")
    merged = np.ceil(column(ledger, "settled")/32)
    assert np.array_equal(stores, column(ledger, "stores"))
    assert (stores > merged).all()
    print("probed sealed edited, blocks changed at edit", int(base.sum()), int(sealed.sum()),
          int(edited.sum()), np.count_nonzero(edited-sealed))
    print("EVAC merged actual missing", *(int(t.sum()) for t in (merged, stores, stores-merged)))
    for name, subset in [("train", ~hold), ("hold", hold)]:
        print(name, "blocks changed missing", subset.sum(), np.count_nonzero(delta[subset]),
              int(delta[subset].sum()), "windows", *np.unique(windows[subset]))
    y = {k: column(m3,k)/1000 for k in next(iter(m3.values())) if k not in ("block","crc")}
    y["vm-direct"] = column(vm, "spelling_med_us")
    y["vm-walk"] = column(walk, "min_us")
    return y


def design(names):
    a = np.column_stack([np.ones(len(ids))]+[x[k] for k in names])
    j = names.index(LONG)+1
    b = a.copy()
    b[:,j] = sealed
    return a, b, j


def fit(a, y):
    beta, _, rank, _ = np.linalg.lstsq(a, y, rcond=None)
    assert rank == a.shape[1]
    return beta


def models(targets):
    # Published full-sample coefficients. Time in us, convert m3 slopes from ns.
    specs = {}
    names = ["m", LONG, "rle1_runs"]
    for cell in CELLS:
        for stat in METRICS:
            k = cell+"-"+stat
            data = prices["distillate_m3_i9"][cell]["ols_3term_"+stat]
            coeff = data["coeffs"]
            beta = np.array([coeff["intercept"]["est"]]+[coeff[t]["est"]/1000 for t in names])
            specs[k] = (names, targets[k], beta, data["rmse"])
    doc = json.loads((RES/"analysis-summary.json").read_text())["stages"]
    keys = {
        "spelling (VM 1T direct)": "vm-direct",
        "settled_walk (VM 1T min, walktime)": "vm-walk",
        "settled_walk (i9 1T min, #m3)": "default-w1-min",
        "settled_walk (i9 1T med, #m3)": "default-w1-med",
        "settled_walk (i9 1T jcc32 min)": "jcc32-w1-min",
        "settled_walk (i9 10T min, #m3)": "default-w10-min",
    }
    matched = 0
    for stage, rec in doc.items():
        for model, data in rec["models"].items():
            if LONG not in model:
                continue
            matched += 1
            cols = model.split(" + ")
            key = keys[stage]
            beta = np.array([data["beta"][t] for t in ["intercept"]+cols])
            if key in CELLS_KEYS and cols == names:
                assert np.allclose(beta, specs[key][2], rtol=1e-7, atol=1e-9)
            else:
                specs[key+"-"+str(len(cols))] = (cols, targets[key], beta, data["rmse_us"])
    assert matched == 8 and len(specs) == 12
    return specs


CELLS_KEYS = [k+"-"+s for k in CELLS for s in METRICS]


def rmse(e):
    return np.sqrt(np.mean(e**2))


def fmt(*xs):
    return " ".join(f"{v:.6f}" for v in xs)


def paired(a, b, y, tests):
    # Within each split: identical TRAIN y, identical model, exactly one changed column.
    pred = np.full((len(y),3), np.nan)
    wins = 0
    for test in tests:
        assert not np.isfinite(pred[test]).any()
        old = fit(a[~test], y[~test])
        new = fit(b[~test], y[~test])
        pred[test] = np.column_stack((a[test]@old, b[test]@old, b[test]@new))
        err = pred[test]-y[test,None]
        wins += int(rmse(err[:,2]) < rmse(err[:,0]))
    use = np.isfinite(pred[:,0])
    assert np.array_equal(use, np.logical_or.reduce(tests))
    err = pred[use]-y[use,None]
    assert np.allclose(err[delta[use]==0,0], err[delta[use]==0,1])
    return err, wins


def regress(targets):
    specs = models(targets)
    report = []
    for key, (names, y, beta, published) in specs.items():
        a,b,j = design(names)
        assert np.allclose(fit(a,y), beta, rtol=1e-7, atol=1e-8), key
        assert np.isclose(rmse(a@beta-y), published, rtol=1e-8), key
        new = fit(b,y)
        frozen_change = b@beta-a@beta
        assert np.allclose(frozen_change, delta*beta[j])
        err = np.column_stack((a@beta,b@beta,b@new))-y[:,None]
        assert np.isclose(err[:,0].sum(),0,atol=1e-6) and np.isclose(err[:,2].sum(),0,atol=1e-6)
        report.append((key, beta[j]*1000, new[j]*1000, frozen_change.sum(),
                       frozen_change.max(), *(rmse(v) for v in err.T)))
    print("\nFull 233: model old/new ns per long, sum/max frozen shift us, RMSE us old/frozen/refit")
    for k,*v in report:
        print(k, fmt(*v))
    for label,tests in [("117/116", [hold]), ("disjoint w00-05 to w06-11", [windows >= "w06"]), ("12 windows", [windows==w for w in np.unique(windows)])]:
        print("\n"+label+": model RMSE us old/frozen/refit, delta RMSE and MAE ns refit-old, RMSE wins")
        for key, (names,y,_,_) in specs.items():
            a,b,j = design(names)
            e,wins = paired(a,b,y,tests)
            metric = [rmse(v) for v in e.T]
            print(key, fmt(*metric, 1000*(metric[2]-metric[0]),
                  1000*np.mean(np.abs(e[:,2])-np.abs(e[:,0]))),wins)
    print("strict hold blocks, affected, missing", (windows >= "w06").sum(),
          np.count_nonzero(delta[windows >= "w06"]), int(delta[windows >= "w06"].sum()))
    print("\nPrimary split: default m3 min, per worker, train old/new ns/long, hold errors by subset")
    for cell in CELLS[:2]:
        names, y, beta, _ = specs[cell+"-min"]
        a,b,j = design(names)
        e,_ = paired(a,b,y,[hold])
        print(cell, fmt(fit(a[~hold],y[~hold])[j]*1000,fit(b[~hold],y[~hold])[j]*1000))
        for mask in (delta[hold]>0,delta[hold]==0):
            print("n", mask.sum(), "RMSE us", fmt(*(rmse(v) for v in e[mask].T)))
        print("hold RMSE shift ns by omitted source window (same train fits)")
        print(fmt(*(1000*(rmse(e[windows[hold]!=w,2])-rmse(e[windows[hold]!=w,0]))
                    for w in np.unique(windows[hold]))))
        # Project the count error onto OLD design, isolating what can be absorbed.
        g = fit(a,delta)
        residual = delta-a@g
        new = fit(b,y)
        # New residual is orthogonal to NEW columns, not necessarily to OLD long.
        leak = fit(a,y-b@new)
        assert np.allclose(beta-new, g*new[j]+leak, atol=1e-7)
        assert np.allclose(b@new-a@beta, residual*new[j]-a@leak, atol=1e-7)
        print("old-new ns per long: total, projected count contribution, residual contribution",
              fmt(1000*(beta[j]-new[j]),1000*g[j]*new[j],1000*leak[j]))
        print("full old/new intercept us and slopes ns", fmt(beta[0],*(1000*beta[1:])),
              "/",fmt(new[0],*(1000*new[1:])))
        print("projected fraction squared omitted signal incl mean, centred R2, residual rms us",
              fmt(1-np.sum(residual**2)/np.sum(delta**2),
                  1-np.sum(residual**2)/np.sum((delta-delta.mean())**2),rmse(residual)*new[j]))


def downstream(targets):
    print("\nAtlas frozen: cell ns/visit, x1 shift us, min RMSE us old/new, rounded refit ns/visit")
    ratio32 = column(chase,"miss@32KiB")
    ratio256 = column(chase,"miss@256KiB")
    (limit,) = [r for r in table(R/"atlas-pricing/results/limit-sweep-233.tsv") if r["limit"]=="16"]
    assert int(limit[LONG]) == sealed.sum()
    for mode,cell in zip(("ns_1t","ns_10t"),CELLS[:2]):
        def p(name):
            return prices["atlas_primitives"][name][mode]
        part = x["m"]*((1-ratio32)*p("rand_hop_mlp_open_l1")+
                       (ratio32-ratio256)*p("rand_hop_mlp_open_l2")+
                       ratio256*p("rand_hop_mlp_open_l3")+p("word_copy_le16"))
        part += x["n"]*p("settle_l1_byte")+x["rle1_runs"]*30
        price = p("word_copy_long_exit")
        y = targets[cell+"-min"]
        a,b,j = design(["m",LONG,"rle1_runs"])
        assert round(fit(a,y)[j]*1000,2) == price
        print(cell, fmt(price,delta.sum()*price/1000,
              *(rmse((part+obs*price)/1000-y) for obs in (base,sealed)), round(fit(b,y)[j]*1000,2)))
    print("\nPlanner x4: release mode baseline wall ms, sealed CPU/wall and edited CPU/wall shifts us")
    assert all((RES/f).exists() for f in ("i9-prices.json","i9-floors.json","release-prices.json"))
    for release in ("0.5.33","0.5.35"):
        obj = plan.CostPlanner(release=release)
        if obj.rp:
            lv = obj.rp["long_visit"]
            assert lv["cells"]["x1"]["visits"] == 5*edited.sum()
            for chunk in ("c00","c07"):
                cell = lv["cells"][chunk]
                print("separate kernel", chunk, "x1 price vs observed ns, relative error %",
                      fmt(lv["ns_1t"], cell["ns_per_visit_interleaved"],
                          100*(lv["ns_1t"]/cell["ns_per_visit_interleaved"]-1)))
        for mode in ("1t","1t_fused","10t_direct","10t_stream","10t_par_fused"):
            def run(value, enabled=True):
                idea = plan.IdeaSpec(counts_override_x1={LONG: float(value)}, use_long_spells_term=enabled)
                return obj.predict(idea,mode)
            old = run(base.sum())
            vals = [old["predicted"]["wall_ms"]]
            for obs in (sealed,edited):
                r = run(obs.sum())
                assert abs(run(obs.sum(),False)["delta"]["cpu_ms"]) < 1e-8
                vals.extend([1000*r["delta"]["cpu_ms"],1000*r["delta"]["wall_ms"]])
            # Align both sides. The anchored no-change prediction remains unchanged.
            prev = obj.c1[LONG], obj.c4[LONG]
            obj.c1[LONG],obj.c4[LONG] = sealed.sum(),4*sealed.sum()
            aligned = run(sealed.sum())
            assert abs(aligned["predicted"]["wall_ms"]-vals[0]) < 1e-8
            obj.c1[LONG],obj.c4[LONG] = prev
            print(release, mode, fmt(*vals))
    print("all no-term controls and aligned no-change anchors unchanged")


def stores_check():
    pred = indexed(R/"distillate/i9/predictions/walk.tsv")
    fp = table(R/"distillate/results/footprint-233.tsv")
    assert sorted(pred) == ids
    recs = {b:0 for b in ids}
    for r in fp:
        if r["stage"] != "ALL":
            recs[int(r["block"])] += int(r["records"])
    count = column(pred,"records")
    assert np.array_equal(count, [recs[b] for b in ids])
    assert np.array_equal(count,column(indexed(R/"distillate/checks.tsv"),"records"))
    ti = count*4.857/4/4.9/1000
    assert np.all(abs(ti-column(pred,"t_ins_us")) <= 0.051)
    print("\nDistillate full record counts verified",len(pred))
    for mode in ("w1","w10"):
        tm = column(pred,mode+"_t_mem_us")
        print(mode,"minimum recorded memory minus computed instruction floor us",fmt(min(tm-ti)))
    ev = indexed(R/"distillate/results/footprint-233.tsv",stage="evac")
    ledger = indexed(HERE.parent/"2026-12-29-evacuation-census/blocks.tsv")
    groups = (column(ev,"stores")-np.ceil(column(ledger,"settled")/32)).sum()
    print("hypothetical instruction floor over x1, us lost if merged on both sides",
          fmt(2*groups*4.857/4/4.9/1000))


def ledger(ys):
    """One row per source-disjoint test block. Keep worker targets separate."""
    held = windows >= "w06"
    a,b,_ = design(["m",LONG,"rle1_runs"])
    columns = {}
    for cell in CELLS[:2]:
        y = ys[cell+"-min"]
        err,_ = paired(a,b,y,[held])
        columns[cell+"_actual"] = y[held]
        for label, e in zip(["old","frozen","refit"], err.T):
            columns[cell+"_"+label] = y[held]+e
    out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    out.writerow(["block","window","probed","sealed","edited"]+list(columns))
    for k,i in enumerate(np.flatnonzero(held)):
        out.writerow([ids[i], windows[i], int(base[i]), int(sealed[i]), int(edited[i])]+
                     [f"{v[k]:.6f}" for v in columns.values()])


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Use Python without -O")
    parser = argparse.ArgumentParser()
    parser.add_argument("--bundle", type=Path, help="verify the derived m3 table against the original tar.gz")
    parser.add_argument("--ledger", action="store_true", help="emit the disjoint predictions in us")
    args = parser.parse_args()
    if args.bundle:
        assert extract(args.bundle) == M3.read_text()
    assert sha256(M3.read_bytes()).hexdigest() == "ef6ad7697a293f6d30c5220f89e58999d2837fcd28aa85fcf6bde1d18bf414d7"
    if args.ledger:
        from contextlib import redirect_stdout
        with redirect_stdout(io.StringIO()):
            ys = inputs()
        ledger(ys)
    else:
        ys = inputs()
        regress(ys)
        downstream(ys)
        stores_check()
