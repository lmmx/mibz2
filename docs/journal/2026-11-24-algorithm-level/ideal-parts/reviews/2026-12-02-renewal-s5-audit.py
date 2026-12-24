"""Independent raw-control audit of an ideal-screen bundle (does not import score.py)."""

import json, math, random, statistics as st, sys
from collections import defaultdict

B = sys.argv[1]
plan = json.load(open(f"{B}/plan.json"))
rows = [json.loads(l) for l in open(f"{B}/raw_runs.jsonl")]
norm = [json.loads(l) for l in open(f"{B}/normalized_rows.jsonl")]
F = plan["factors"]
ARMS = plan["arms"]
SCREEN = plan["screen_arms"]
EXP = plan["expected_output_sha256"]
fail = []


def chk(c, msg):
    if not c:
        fail.append(msg)


# completeness and pairing
chk(len(rows) == 17 * 12, f"rows {len(rows)}")
by = {(r["round"], r["arm"]): r for r in rows}
chk(len(by) == len(rows), "duplicate (round, arm)")
for rd in range(12):
    for a in ARMS:
        chk((rd, a) in by, f"missing {rd} {a}")
# randomisation order reproduces the frozen seed
for rd in range(12):
    exp = list(ARMS)
    random.Random(plan["seed"] * 1000 + rd).shuffle(exp)
    got = [
        r["arm"] for r in sorted((r for r in rows if r["round"] == rd), key=lambda r: r["order"])
    ]
    chk(got == exp, f"round {rd} order differs from seeded shuffle")
# output identity, termination, plan invariance
plans = set()
for r in rows:
    chk(r["termination"] == "success", f"term {r['arm']}")
    chk(r["hash"] == EXP and r["out"] == 838800784, f"hash/out {r['round']} {r['arm']}")
    plans.add((r["threads"], r["window"], r["lazy"], r["service"], r["pipelined"]))
chk(len(plans) == 1, f"plans {plans}")
screen = [r for r in rows if r["arm"] != "real-default"]
blocks = screen[0]["blocks"]
# removed work S/M/R and D
for r in screen:
    ideal = set(r["arm"]) if r["arm"] != "none" else set()
    for i, f in enumerate("SMR"):
        exp = [0, blocks] if f in ideal else [blocks, 0]
        chk(r["real_replay_smr"][i] == exp, f"smr {r['arm']} {f}")
    if "D" in ideal:
        chk(r["copied_bytes"] == 0 and r["discarded_bytes"] == r["out"], f"D {r['arm']}")
    else:
        chk(r["copied_bytes"] == r["out"] and r["discarded_bytes"] == 0, f"notD {r['arm']}")
    cr = r["c_record"]
    ct = r["c_timed"]
    chk(cr == screen[0]["c_record"], "c_record varies")
    chk(
        cr["admitted"] > 0
        and cr["walk_lanes"] > 0
        and cr["admitted"] == cr["walk_lanes"] + cr["walk_fallback"],
        "c_record",
    )
    if "C" in ideal:
        chk(
            ct["constructed"] == 0
            and ct["construct_admitted_ns"] == 0
            and ct["walk_lanes"] == 0
            and ct["replayed"] == cr["admitted"]
            and ct["replay_lanes"] == cr["walk_lanes"]
            and ct["replay_fallback"] == cr["walk_fallback"]
            and ct["replay_edge_copy_bytes"] > 0,
            f"C ideal {r['arm']}",
        )
    else:
        chk(
            ct["constructed"] == cr["admitted"] + cr["refused"]
            and ct["replayed"] == 0
            and ct["walk_lanes"] == cr["walk_lanes"]
            and ct["replay_edge_copy_ns"] == 0,
            f"C real {r['arm']}",
        )
    for i, f in enumerate("SCM"):
        if f in ideal:
            chk(
                r["lock_acquires_scm"][i] == 0 and r["frozen_lock_free_scm"][i] is True,
                f"lockfree {r['arm']} {f}",
            )
    chk(r["store_bytes_scmr"] == screen[0]["store_bytes_scmr"], "store bytes vary")
    chk(r["store_distinct_scmr"] == screen[0]["store_distinct_scmr"], "store distinct vary")
for r in rows:
    p = r["perf"]
    chk(p["scope"] == "timed-pass", "perf scope")
    for e, v in p["events"].items():
        chk(v["enabled_pct"] >= 99.9, f"multiplex {e}")
# normalized rows agree with raw
nm = {(n["round"], "".join(n["ideal"]) or "none"): n for n in norm}
for r in screen:
    n = nm.get((r["round"], r["arm"]))
    chk(
        n is not None
        and n["wall"] == r["wall"]
        and n["hash"] == r["hash"]
        and n["out"] == r["out"],
        f"norm {r['round']} {r['arm']}",
    )
chk(len(norm) == len(screen), f"norm count {len(norm)}")

# statistics, own implementation (Student t, df=11)
T11 = 2.200985160082949


def ci(xs):
    m = st.mean(xs)
    h = T11 * st.stdev(xs) / math.sqrt(len(xs))
    return m, m - h, m + h


y = {(rd, a): math.log(by[(rd, a)]["wall"]) for rd in range(12) for a in ARMS}


def ar(s):
    return "none" if not s else "".join(sorted(s, key=F.index))


out = {}
ctl = ci([y[(rd, "none")] - y[(rd, "real-default")] for rd in range(12)])
out["none/real-default"] = [math.exp(v) for v in ctl]
for f in F:
    out[f"direct {f}"] = ci([y[(rd, "none")] - y[(rd, f)] for rd in range(12)])
for i, p in enumerate(F):
    for q in F[i + 1 :]:
        pq = ar({p, q})
        out[f"4q {p}{q}"] = ci(
            [y[(rd, "none")] - y[(rd, p)] - y[(rd, q)] + y[(rd, pq)] for rd in range(12)]
        )
        out[f"joint {p}{q}"] = ci([y[(rd, "none")] - y[(rd, pq)] for rd in range(12)])
        out[f"{p}|{q}"] = ci([y[(rd, q)] - y[(rd, pq)] for rd in range(12)])
        out[f"{q}|{p}"] = ci([y[(rd, p)] - y[(rd, pq)] for rd in range(12)])
# clock: per-arm median cycles/ref-cycles
cr_ = defaultdict(list)
wall = defaultdict(list)
usr = defaultdict(list)
rss = defaultdict(list)
llc = defaultdict(list)
for r in rows:
    e = r["perf"]["events"]
    cr_[r["arm"]].append(e["cycles"]["value"] / e["ref-cycles"]["value"])
    wall[r["arm"]].append(r["wall"])
    usr[r["arm"]].append(r["user_s"])
    rss[r["arm"]].append(r["maxrss_kib"])
    llc[r["arm"]].append(e["LLC-load-misses"]["value"])
meds = {a: st.median(v) for a, v in cr_.items()}
out["clock cycles/ref median min,max,spread"] = (
    min(meds.values()),
    max(meds.values()),
    max(meds.values()) / min(meds.values()) - 1,
)
# C handover / cold-store
k = screen[0]["threads"]


def med(arm, key):
    return st.median(by[(rd, arm)]["c_timed"][key] for rd in range(12))


out["C edge_copy ms/worker"] = med("C", "replay_edge_copy_ns") / 1e6 / k
out["C edge_copy / none construct"] = med("C", "replay_edge_copy_ns") / med(
    "none", "construct_admitted_ns"
)
for a in ["C", "SC", "CM", "CR", "CD"]:
    base = a.replace("C", "") or "none"
    out[f"edge/construct {a} vs {base}"] = med(a, "replay_edge_copy_ns") / med(
        base, "construct_admitted_ns"
    )
out["dwalk C-none ms/w"] = (med("C", "replay_walk_ns") - med("none", "walk_ns")) / 1e6 / k
out["dwalk SC-S ms/w"] = (med("SC", "replay_walk_ns") - med("S", "walk_ns")) / 1e6 / k
out["arm medians (wall ms, user s, maxrss MiB, LLC M)"] = {
    a: (
        round(st.median(wall[a]) * 1e3, 1),
        round(st.median(usr[a]), 2),
        round(st.median(rss[a]) / 1024, 0),
        round(st.median(llc[a]) / 1e6, 2),
    )
    for a in ARMS
}
out["stores MiB"] = [round(b / 2**20, 2) for b in screen[0]["store_bytes_scmr"]]
out["plan"] = sorted(plans)
out["c_record"] = screen[0]["c_record"]
print(
    json.dumps(
        {"failures": fail[:20], "n_failures": len(fail), **{k: v for k, v in out.items()}},
        indent=1,
        default=str,
    )
)
