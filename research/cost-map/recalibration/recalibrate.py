#!/usr/bin/env python3
"""The performance model's calibration after a release (README.md).

    recalibrate.py ledger TAG            count the release's work (Callgrind; any Linux x86-64 with AVX2)
    recalibrate.py plan TAG              what the release invalidated, and the i9 run it needs, if any
    recalibrate.py publish BUNDLE        check a returned run from its samples and publish it
    recalibrate.py status                the calibrations held

Everything published is under `calibrations/TAG/`: `ledger.json`, `calibration.json` and
`validation.json`. A published file is never rewritten.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import math
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
import attribute  # noqa: E402
import ledger as ledgers  # noqa: E402
import measure  # noqa: E402
import model  # noqa: E402

# By its path: `import plan` would list the directory, every file of which the recipe's check then counts
_spec = importlib.util.spec_from_file_location("cost_map_plan", HERE.parent / "plan.py")
_plan = importlib.util.module_from_spec(_spec)
sys.modules[_spec.name] = _plan
_spec.loader.exec_module(_plan)
build_config = _plan.build_config

STORE = HERE.parent / "calibrations"
RECIPE = "bench-recalibrate-model-i9"
REFERENCE = "v0.5.33"
# A stage below this share of its mode's processor time does not call for a run by itself
SHARE = 0.01


def version(tag: str) -> tuple[int, ...]:
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        raise SystemExit(f"{tag}: not a release tag")
    return tuple(map(int, tag[1:].split(".")))


def held(store: Path = STORE) -> dict[str, dict[str, dict]]:
    """{tag: {ledger|calibration|validation: document}}, oldest first."""
    out = {}
    for d in sorted((p for p in store.glob("v*") if p.is_dir()), key=lambda p: version(p.name)):
        out[d.name] = {p.stem: json.loads(p.read_text()) for p in sorted(d.glob("*.json"))}
    return out


def write_new(path: Path, doc: dict) -> None:
    text = json.dumps(doc, indent=1) + "\n"
    if path.exists() and path.read_text() != text:
        raise SystemExit(f"{path} is published and differs: a published record is not rewritten")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def changed_since(commit: str, target: str) -> tuple[set[str], list[str]]:
    """(the src/ files, the parts of the build) that differ between two commits."""
    r = subprocess.run(["git", "-C", str(ROOT), "diff", "--name-only", commit, target, "--", "src", "build.rs", "rust-toolchain.toml"], capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(f"cannot compare {commit} with {target}: {r.stderr.strip()} (fetch the tags)")
    names = set(r.stdout.split())
    then, now = build_config(commit), build_config(target)
    if then is None or now is None:
        raise SystemExit(f"no Cargo.toml at {commit} or {target}")
    build = [k for k in then if then[k] != now[k]] + sorted(names - {n for n in names if n.startswith("src/")})
    return {n for n in names if n.startswith("src/")}, build


def assess(target: str, docs: dict, changed=changed_since) -> dict:
    """By mode: the calibration it would start from, what of it `target` invalidates, and whether to measure.

    A stage's price and timing lapse if a source of its code changed, or the build, or a file of the
    decoder that no stage lists, or if the two ledgers count different work for it. An unlisted file lapses
    every stage, and so does one of `other_overhead`'s on its route: that code allocates, routes and
    schedules, so it steers what the other stages cost, page faults among it, which no ledger counts."""
    if "ledger" not in docs.get(target, {}):
        raise SystemExit(f"{target} has no ledger, and a price is not said to apply without it: just recalibrate-ledger {target}")
    out: dict = {"target": target, "modes": {}, "measure": []}
    for mode in measure.PLAN["modes"]:
        have = [t for t, d in docs.items() if version(t) <= version(target) and mode in d.get("calibration", {}).get("modes", {})]
        if not have:
            out["modes"][mode] = {"from": None, "invalidated": None}
            out["measure"].append(mode)
            continue
        base = have[-1]
        cal, led = docs[base]["calibration"], docs[base]["ledger"]
        files, build = changed(cal["commit"], target)
        files = {f for f in files if not attribute.test_file(f)}
        unlisted = files - {f for m in led["modes"].values() for fs in m["files"].values() for f in fs}
        steers = files & set(led["modes"][mode]["files"].get("other_overhead", []))
        now = docs[target]["ledger"]["modes"][mode]["stages"]
        total = sum(c["instructions"][1] for c in now.values())
        work = ledgers.changed(led, docs[target]["ledger"]).get(mode, {})
        shares = {s: p["share"] for s, p in cal["modes"][mode]["stages"].items()}
        lapsed = {}
        for s in {**shares, **work}:
            sources = led["modes"][mode]["files"].get(s, [])
            # (a stage that the ledger's route did not run has no sources there: any change counts)
            hit = unlisted | steers | (files & set(sources) if sources else files if s not in ("libc", "driver") else set())
            # (libc's time is priced in the stages that call it, and its count says not which)
            if hit or build or s in work or "libc" in work:
                share = shares.get(s, 0.0)
                if s in work:  # its old share says little of it now
                    share = max(share * (work[s][0] or 1), now.get(s, {"instructions": [0, 0]})["instructions"][1] / total)
                lapsed[s] = {"share": share, "files": sorted(hit), "work": work.get(s, [1])[0] if s in work else 1.0}
        entry = {"from": base, "provisional": cal["provisional"], "build": build, "invalidated": lapsed, "applies": sorted(set(cal["modes"][mode]["stages"]) - set(lapsed))}
        out["modes"][mode] = entry
        if any(v["share"] >= SHARE for v in lapsed.values()):
            out["measure"].append(mode)
    older = [t for t, d in docs.items() if "ledger" in d and version(t) < version(target)]
    if older:
        out["counts_against"] = older[-1]
        out["counts_changed"] = ledgers.changed(docs[older[-1]]["ledger"], docs[target]["ledger"])
    return out


def queue_row(target: str, modes: list[str]) -> str:
    every = list(measure.PLAN["modes"])
    arg = "all" if modes == every else "+".join(modes)
    refs = ",".join(f"{t}@{measure.commit_of(t)}" for t in (target, REFERENCE))
    return (f"{RECIPE}    master    args={target},{REFERENCE},{arg}    expect=25m    refs={refs}    recalibration of the performance model at "
            f"{target[1:]}, {', '.join(modes)}: prices and stage timings by sampling the unmodified release, held-out walls predicted before they are "
            "timed; decides nothing in production (research/cost-map/recalibration/README.md)")


def cmd_ledger(tag: str, work: Path) -> None:
    doc = ledgers.make(tag, work)
    write_new(STORE / tag / "ledger.json", doc)
    print(f"{STORE / tag / 'ledger.json'}")
    for m, v in doc["modes"].items():
        total = sum(sum(c["instructions"]) / 2 for c in v["stages"].values())
        print(f"  {m:7} {total / doc['input']['out']:.3f} instructions a byte{'' if v['exact'] else ' (a range: threads share the blocks out as they come)'}")


def cmd_plan(tag: str) -> None:
    docs = held()
    got = assess(tag, docs)
    for mode, e in got["modes"].items():
        if e["from"] is None:
            print(f"{mode}: no calibration by this method; all of it is to be measured")
            continue
        if e["provisional"]:
            print(f"{mode}: {e['from']}'s stage split is provisional: its sampling was not shown to agree with the reference's counters")
        if not e["invalidated"]:
            print(f"{mode}: {e['from']}'s calibration applies")
            continue
        print(f"{mode}: from {e['from']}; still apply: {', '.join(e['applies']) or 'none'}" + (f"; build changed: {', '.join(e['build'])}" if e["build"] else ""))
        for s, v in sorted(e["invalidated"].items(), key=lambda kv: -kv[1]["share"]):
            print(f"  INVALIDATED {s:15} {100 * v['share']:5.1f}% of its time  {', '.join(v['files'])}"
                  + ("" if v["work"] == 1.0 else "  (work: new)" if v["work"] is None else f"  (work x{v['work']:.3f})"))
    if "counts_changed" in got:
        print(f"\nwork counted, against {got['counts_against']}:")
        for m, stages in got["counts_changed"].items():
            print(f"  {m}: " + ", ".join(f"{s} {'new' if r[0] is None else 'gone' if r[0] == 0 else f'x{r[0]:.3f}'}" for s, r in stages.items()))
        if not got["counts_changed"]:
            print("  unchanged")
    if got["measure"]:
        print(f"\nmeasure {', '.join(got['measure'])}: add to bench/workstation-queue.txt\n{queue_row(tag, got['measure'])}")
    else:
        print("\nno physical run is needed")


def same(a, b) -> bool:
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(map(same, a, b))
    if isinstance(a, float) or isinstance(b, float):
        return isinstance(a, (int, float)) and isinstance(b, (int, float)) and math.isclose(a, b, rel_tol=1e-9, abs_tol=1e-12)
    return a == b


def publish(bundle: Path, evidence: str, store: Path = STORE) -> dict:
    """The bundle's calibration and validation, made again from its samples and walls."""
    meta = json.loads((bundle / "run.json").read_text())
    tag = meta["target"]
    if measure.commit_of(tag) != meta["target_commit"]:
        raise SystemExit(f"{tag} is not {meta['target_commit']}")
    for name in ("plan", "stages"):
        file = HERE / ("plan.json" if name == "plan" else "stages.py")
        if measure.sha256(file) != meta[f"{name}_sha256"]:
            raise SystemExit(f"{file.name} is not what the run used: publish from {meta['recipe_commit']}")
    if measure.MACHINE not in (meta["machine"]["cpu"] or "") or meta["absent"]:
        raise SystemExit(f"not a calibration of the {measure.MACHINE}: run on {meta['machine']['cpu']}, not counted there: {', '.join(meta['absent']) or 'nothing'}")
    verdict = (bundle / "outcome.txt").read_text().strip()
    if not re.match(r"RECORDED( PROVISIONAL)?: ", verdict):
        raise SystemExit(f"the run recorded nothing: {verdict}")
    counts = json.loads((bundle / "counts.json").read_text())
    calibration = model.calibrate(bundle)
    predictions = json.loads((bundle / "predictions.json").read_text())
    again = model.predict(calibration, counts, measure.PLAN)
    if not same(again["cells"], predictions["cells"]):
        raise SystemExit("the predictions are not what the samples give")
    validation = model.validate(bundle, calibration, predictions)
    for name, doc in (("calibration", calibration), ("validation", validation)):
        if not same(doc, json.loads((bundle / f"{name}.json").read_text())):
            raise SystemExit(f"{name}.json is not what the samples give")
        if name == "calibration" and model.outcome(calibration, validation) != verdict:
            raise SystemExit("outcome.txt is not what the samples give")
        doc["evidence"] = evidence
    if "ledger" not in held(store).get(tag, {}):
        raise SystemExit(f"{tag} has no ledger: just recalibrate-ledger {tag}")
    validation["predictions_sha256"] = measure.sha256(bundle / "predictions.json")
    write_new(store / tag / "calibration.json", calibration)
    write_new(store / tag / "validation.json", validation)
    return calibration


def cmd_status() -> None:
    for tag, d in held().items():
        cal = d.get("calibration")
        text = f"calibrated ({'+'.join(cal['modes'])}; {cal['run']['started'][:10]}; reference {cal['reference']['verdict']}{', provisional' if cal['provisional'] else ''})" if cal else "not measured"
        if v := d.get("validation"):
            text += f"; held-out walls missed by {v['mean_abs_error_pct']:.1f}% on average"
        print(f"{tag}: {'ledger, ' if 'ledger' in d else ''}{text}")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("ledger")
    p.add_argument("tag")
    p.add_argument("--work", type=Path, default=ROOT / "target/recalibrate-model")
    sub.add_parser("plan").add_argument("tag")
    p = sub.add_parser("publish")
    p.add_argument("bundle", type=Path)
    p.add_argument("--evidence", required=True, help="where the bundle is kept: branch path and commit")
    sub.add_parser("status")
    a = ap.parse_args()
    if a.cmd == "ledger":
        version(a.tag)
        cmd_ledger(a.tag, a.work)
    elif a.cmd == "plan":
        cmd_plan(a.tag)
    elif a.cmd == "publish":
        publish(a.bundle, a.evidence)
        cmd_status()
    else:
        cmd_status()


if __name__ == "__main__":
    main()
