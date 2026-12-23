"""paired.py BASE CAND FILE WORKERS PAIRS CALLS OUT [--4k]: fresh processes, order alternated by pair.
A/A: a second copy of BASE runs in every round. Paired mean log ratio, bootstrap 95% interval."""
import ctypes, json, math, random, statistics as st, subprocess, sys
if "--4k" in sys.argv:
    sys.argv.remove("--4k")
    assert ctypes.CDLL(None).prctl(41, 1, 0, 0, 0) == 0  # PR_SET_THP_DISABLE, inherited
base, cand, f, w, pairs, calls, out = sys.argv[1:8]
arms = {"base": base, "aa": base, "cand": cand}
rows = []
order = list(arms)
for r in range(int(pairs)):
    o = order[r % 3:] + order[:r % 3]
    for a in (o if r % 2 == 0 else o[::-1]):
        p = subprocess.run([arms[a], f, w, calls], check=True, capture_output=True, text=True)
        rows += [dict(json.loads(l), arm=a, round=r, file=f.split("/")[-1]) for l in p.stdout.splitlines()]
assert len({x["hash"] for x in rows}) == 1, "outputs differ"
with open(out, "a") as g:
    g.writelines(json.dumps(x) + "\n" for x in rows)
rnd = random.Random(1)
def ci(l):
    b = sorted(sum(rnd.choices(l, k=len(l))) / len(l) for _ in range(4000))
    return "%.4f [%.4f, %.4f]" % tuple(math.exp(x) for x in (sum(l) / len(l), b[100], b[3899]))
for lap in ("first", "later") if int(calls) > 1 else ("first",):
    get = lambda a, r, k: st.median(x[k] for x in rows if x["arm"] == a and x["round"] == r and (x["call"] == 0) == (lap == "first"))
    med = {a: st.median(get(a, r, "ms") for r in range(int(pairs))) for a in arms}
    gap = {a: st.median(get(a, r, "ms") - get(a, r, "cpu") / rows[0]["used"] for r in range(int(pairs))) for a in arms}
    for a in ("aa", "cand"):
        print(f.split("/")[-1], lap, a, "ms %.2f -> %.2f" % (med["base"], med[a]), "gap %.2f -> %.2f" % (gap["base"], gap[a]),
              *(k + " " + ci([math.log(get(a, r, k) / get("base", r, k)) for r in range(int(pairs))]) for k in ("ms", "cpu")))
