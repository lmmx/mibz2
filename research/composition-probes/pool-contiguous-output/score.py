"""Read a final direct-placement bundle with the registered screen in README.md."""

import argparse
import json
import math
import re
from pathlib import Path
from statistics import median
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "bench"))
import cooperative  # noqa: E402
from coop_decoder import geo_ci  # noqa: E402
from primary_tradeoff import assess  # noqa: E402

RECIPE = ROOT / "bench/cooperative/bench-pool-contiguous-output-i9.json"
REF, CAND = "mibz2-whole", "mibz2-whole-placed"
OUTPUT = {
    "wikidata": (209700196, "a8830caee5c511a6"),
    "text": (7937675, "fc777964fd9417b8"),
    "text-x8": (63501400, "826eacf18008d332"),
    "random": (2000000, "bb2c86aa2b3fdab2"),
}
FOCUS = ("wikidata", 10)


def check_sample(s, corpus):
    if s["hash"] != OUTPUT[corpus][1] or s.get("termination") != "success":
        raise ValueError(f"{corpus} hash or termination")
    for col in ("api_s", "read_s", "verify_s", "rss_kb", "wall", "cpu"):
        v = s.get(col)
        if type(v) not in (float, int) or not math.isfinite(v) or v <= 0:
            raise ValueError(f"{corpus} invalid {col}")
    # ab records wall to four decimals and each span to six.
    if s["api_s"] + s["read_s"] + s["verify_s"] > s["wall"] + 0.000052:
        raise ValueError(f"{corpus} spans exceed wall")


def read(directory, pin):
    plan = json.loads(RECIPE.read_text())
    seen = json.loads((directory / "plan.json").read_text())
    digest = cooperative.registration_digest(plan)
    if cooperative.registration_digest(seen) != digest:
        raise ValueError("changed plan")
    identity = json.loads((directory / "identity.json").read_text())
    if not re.fullmatch(r"[0-9a-f]{40}", pin) or identity["pin"] != pin:
        raise ValueError("wrong dispatch pin")
    if json.loads((directory / "roles.json").read_text()) != plan["roles"]:
        raise ValueError("wrong source roles")
    comp = json.loads((directory / "completeness.json").read_text())
    attempt = comp["attempt"]
    if not attempt.startswith(RECIPE.stem + "/") or comp != cooperative.completeness(
        attempt, digest, plan["batches"] - 1, plan["batches"]
    ):
        raise ValueError("need the final complete bundle")
    # Checks batch identities, checksums, effort, order, stability and full grid.
    batches = cooperative.verify(directory, plan, identity)
    cells = {}
    for batch in batches:
        machine = batch["machine"]
        env = machine["env"]
        if (
            machine["machine"] != "x86_64"
            or (env["cpus"], env["cores"]) != (20, 10)
            or env["cpus_allowed"] != list(range(20))
            or machine["affinity"] != env["cpus_allowed"]
            or env["cpu_quota"]["state"] != "unlimited"
        ):
            raise ValueError("wrong topology or quota")
        if machine["files"] != plan["measure"]["files"]:
            raise ValueError("wrong corpus digest")
        if not re.fullmatch(r"[0-9a-f]{64}", machine["executables"][plan["measure"]["ab"]]):
            raise ValueError("invalid harness digest")
        if batch["effort_seconds"] > plan["batch_seconds"]:
            raise ValueError("batch overran")
        for sample in batch["samples"]:
            name = Path(sample["file"]).stem
            check_sample(sample, name)
            group = cells.setdefault((name, sample["threads"]), {})
            group.setdefault(sample["round"], {})[sample["arm"]] = sample
    return {k: stats(list(v.values())) for k, v in cells.items()}


def stats(pairs):
    out = {"n": len(pairs)}
    for column in ("api_s", "wall", "cpu"):
        ratios = [p[CAND][column] / p[REF][column] for p in pairs]
        mean, lo, hi = geo_ci(ratios)
        out[column] = dict(point=mean, lo=lo, hi=hi, wins=sum(r < 1 for r in ratios))
        for arm in (REF, CAND):
            out[column][arm] = median(p[arm][column] for p in pairs)
    ref = [p[REF]["rss_kb"] / 1024 for p in pairs]
    cand = [p[CAND]["rss_kb"] / 1024 for p in pairs]
    out["rss"] = dict(ref=median(ref), cand=median(cand), worst=max(cand) - min(ref))
    return out


def decision(cells):
    focal = cells[FOCUS]["api_s"]
    reasons = []
    for metric in ("api_s", "wall"):
        comparable = [
            dict(corpus="text" if name == "text-x8" else name, threads=t, **v[metric])
            for (name, t), v in cells.items()
        ]
        status, notes = assess(comparable)
        reasons.append(f"{metric} rule 2 {status}")
        reasons.extend(notes)
        if status == "owner":
            reasons.append(f"guard {metric} outside primary trade-off")
    for (name, t), v in cells.items():
        if name == "random" and v["api_s"]["point"] > 1.05:
            reasons.append(f"guard random {t}T API loss above 5%")
        rss = v["rss"]
        if rss["cand"] > 1.10 * rss["ref"] and (focal["point"] > 0.95 or rss["worst"] > 64):
            reasons.append(f"guard {name} {t}T memory")
    if focal["lo"] > 1:
        return "SLOWER", reasons
    if focal["hi"] >= 1:
        return "UNRESOLVED", reasons
    if any(note.startswith("guard ") for note in reasons):
        return "REDESIGN", reasons
    return "ADVANCE", reasons


def report(cells):
    def interval(v):
        return f"{v['point']:.4f} [{v['lo']:.4f}, {v['hi']:.4f}]"

    print("| File | T | API ratio [95%] | wins | API ms | GB/s | Wall ratio [95%] | Wall ms "
          "| CPU ratio [95%] | CPU ms | RSS MiB | max delta MiB |")
    print("|" + "---|" * 12)
    for (name, t), row in sorted(cells.items()):
        api, wall, cpu, rss = (row[k] for k in ("api_s", "wall", "cpu", "rss"))
        rates = ", ".join(f"{OUTPUT[name][0] / api[a] / 1e9:.2f}" for a in (REF, CAND))

        def ms(v):
            return f"{v[REF]*1000:.2f}, {v[CAND]*1000:.2f}"

        print(f"| {name} | {t} | {interval(api)} | {api['wins']}/{row['n']} | {ms(api)} | {rates} "
              f"| {interval(wall)} | {ms(wall)} | {interval(cpu)} | {ms(cpu)} "
              f"| {rss['ref']:.1f}, {rss['cand']:.1f} | {rss['worst']:+.1f} |")
    verdict, notes = decision(cells)
    for note in notes:
        print("-", note)
    print("Development screen", verdict)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("pin", help="40-hex dispatched commit from the receipt")
    args = parser.parse_args()
    try:
        report(read(args.directory, args.pin))
    except (ValueError, TypeError, OSError, KeyError, ArithmeticError) as exc:
        sys.exit(f"INVALID {exc}")
