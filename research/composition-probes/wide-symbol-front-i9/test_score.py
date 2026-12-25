"""`python3 test_score.py`: the scorer on made-up bundles in the form cooperative.py archives."""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

import score

cp = score.cooperative
cm = cp.measure_module()
PLAN = json.loads(score.RECIPE.read_text())
PINS = ("a" * 40, "b" * 40)


def bundle(root, pin, edit=None, **ratios):
    """A final bundle. ratios: corpus (`-` as `_`), or corpus and threads (`text_4`), to api_s ratio"""
    root.mkdir()
    digest = cp.registration_digest(PLAN)
    n = PLAN["batches"]
    identity = {"registration": digest, "pin": pin}
    cp.save(root / "plan.json", PLAN, sort_keys=False)
    cp.save(root / "identity.json", identity)
    cp.save(root / "completeness.json", cp.completeness(score.RECIPE.stem + "/test", digest, n - 1, n))
    batches = []
    for i in range(n):
        samples = []
        for cell in cm.expected_cells(PLAN, cm.batch_rounds(PLAN, i)):
            r, path, t, arm, _ = cell
            c = Path(path).stem
            wide = arm.startswith(score.CAND)
            api = 0.1 * (1 + 0.004 * (r * (3 if wide else 2) % 5 - 2))
            if wide:
                key = c.replace("-", "_")
                api *= ratios.get(f"{key}_{t}", ratios.get(key, 0.7 if c in score.GAIN else 1.0))
            rec = dict(api_s=api, read_s=0.01, verify_s=0.03, wall=api + 0.05, cpu=0.3,
                       rss_kb=200000, hash=f"hash of {c}", termination="success")
            samples.append(cm.sample_of(rec, cell))
        machine = dict(files=PLAN["measure"]["files"], executables={PLAN["measure"]["ab"]: "a" * 64})
        batches.append(dict(index=i, samples=samples, machine=machine, identity=identity, effort_seconds=700))
    if edit:
        edit(batches)
    for b in batches:
        path = root / f"batch-{b['index']:04d}.json"
        path.write_text(json.dumps(b))
        path.with_suffix(".sha256").write_text(cp.digest(path.read_bytes()))


def output(*runs, edit=None, pins=PINS):
    with tempfile.TemporaryDirectory() as d:
        argv = []
        for i, ratios in enumerate(runs):
            bundle(Path(d) / str(i), PINS[i], edit, **ratios)
            argv += [pins[i], str(Path(d) / str(i))]
        s = subprocess.run([sys.executable, "-B", score.__file__, *argv], capture_output=True, text=True)
    return (s.stdout + s.stderr).strip()


def verdict(*runs, **kw):
    return output(*runs, **kw).splitlines()[-1].split(":")[0]


def every(key, value, wide_only=False):
    def edit(batches):
        for b in batches:
            for s in b["samples"]:
                if not wide_only or s["arm"].startswith(score.CAND):
                    s[key] = value
    return edit


def one(key, value):
    return lambda batches: batches[1]["samples"][5].update({key: value})


# one run
assert verdict({}) == "PASS"
for c in ("wide_exe", "wide_lib"):
    assert verdict({c: 1.0}) == "FAIL"
    assert verdict({c: 1.0, f"{c}_10": 0.9}) == "PASS"  # a gain at one count is enough
    assert verdict({f"{c}_20": 1.02}) == "FAIL"  # a loss at one is not
for c in ("wide_source", "runs", "random", "records"):
    assert verdict({f"{c}_4": 1.03}) == "PASS"
    assert verdict({f"{c}_4": 1.07}) == "FAIL"
for c in ("wikidata_x4", "wikidata", "text"):
    assert verdict({f"{c}_10": 1.01}) == "PRIMARY LOSS"
    assert verdict({f"{c}_10": 1.01, "wide_exe": 1.0}) == "FAIL"

# a PRIMARY LOSS and its repeat
lost = {"text_10": 1.01}
assert verdict(lost, {}) == "PASS"
assert verdict(lost, lost) == "FAIL"
assert verdict(lost, {"wikidata_4": 1.01}) == "FAIL"  # another cell, level in the first run
assert verdict(lost | {"wikidata_4": 0.98}, {"wikidata_4": 1.01}) == "PASS"  # and faster in it
assert verdict(lost, {"wide_lib": 1.0}) == "FAIL"
assert verdict(lost, {"random_20": 1.07}) == "FAIL"
assert verdict({}, {}) == "INVALID"  # nothing to repeat
assert verdict({"wide_exe": 1.0}, {}) == "INVALID"
assert verdict(lost, {}, pins=(PINS[0], PINS[0])) == "INVALID"

# evidence that is no evidence
assert verdict({}, pins=("c" * 40,)) == "INVALID"
for key, value in (("hash", "other"), ("err", "x"), ("termination", "signal"), ("api_s", 0),
                   ("api_s", None), ("api_s", float("nan")), ("rss_kb", None), ("round", 99)):
    assert verdict({}, edit=one(key, value)) == "INVALID", (key, value)
assert verdict({}, edit=every("hash", None)) == "INVALID"
assert verdict({}, edit=lambda b: b.pop()) == "INVALID"
assert verdict({}, edit=lambda b: b[2]["samples"].pop()) == "INVALID"
assert verdict({}, edit=lambda b: b[0].update(overran=True)) == "INVALID"

# memory is reported, and decides nothing
assert "RSS GREW" not in output({})
grown = output({}, edit=every("rss_kb", 230000, wide_only=True))
assert grown.count("RSS GREW") == len(score.CORPORA) * len(score.THREADS) and grown.endswith("PASS")
print("ok")
