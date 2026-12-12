"""Secondary caller analysis. See PLAN.md for the design and README.md for provenance."""

import hashlib
import json
import sys
from pathlib import Path
from statistics import median

P = "PCa0nL"
B = "PW9Ca0nL"
SCALE = 4.905e6  # cycles per reference core-ms
WITHHELD = ("cap6+write", "read+write")
ARCHIVES = {
    "natural": ("7e572b85f17af6bf081e7bd4fa93ce8ba0cfb7a1c2faac4c28a60c0bc70d0cf6", ()),
    "single": (
        "2c4bdcb284ffe355ee1cf0dfb83a1e6bc8fbd467fcd67b4b3aae3dccac2fec2c",
        ("cap", "read", "write"),
    ),
    "combined": (
        "b6d3368c568e563a6a48937d4e2551eb4667c8b39840681d38856eb03dfed591",
        ("cap6", *WITHHELD),
    ),
}


def cell(child, counter):
    """Same event order at all three pins. main has a single undivided 'other' window."""
    threads = child["parts"]["threads"]
    workers = [t for t in threads if t["name"].startswith("pool-")]
    (caller,) = (t for t in threads if t["name"] == "main")
    window = caller["parts"]["other"]
    if len(workers) != 9 or window["windows"] != 1 or caller["marks"] != 1:
        raise ValueError("unexpected participant or window count")
    c, i, third, _, fifth = window["values"]
    if counter == "H2":
        return {"llc_m": third / 1e6}
    if counter == "H3":
        return {"demand_m": fifth / 1e6}
    return {
        "wall_ms": child["wall"] * 1000,
        "X_m": sum(t["parts"]["invert"]["values"][4] for t in workers) / 1e6,
        "Y_ms": c / SCALE,
        "M_insn": i / 1e6,
        "GHz": c / window["enabled"],
        "stall_ms": third / SCALE,
        "L3_ms": fifth / SCALE,
        "on_ms": window["enabled"] / 1e6,
        "span_less_on_ms": (caller["span_ns"] - window["enabled"]) / 1e6,
        "span_less_wall_ms": caller["span_ns"] / 1e6 - child["wall"] * 1000,
    }


def read(directory, digest, extra):
    """Read the complete archived grid and select just the pool hardware passes."""
    raw = (directory / "raw_runs.jsonl").read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError("not the archived grid")
    names = {P: "P", B: "B", **{B + "+" + a: a for a in extra}}
    rows = [json.loads(row) for row in raw.splitlines()]
    frames = {(j, a): {} for j in range(12) for a in names.values()}
    # Join on round for tabulation only. Each contrast uses one pass.
    for row in rows:
        arm, counter = row["arm"], row["pass"]
        if arm in names and counter in ("H1", "H2", "H3"):
            frames[row["round"], names[arm]].update(cell(row["child"], counter))
    if any(len(d) != 12 for d in frames.values()):
        raise ValueError("incomplete grid")
    return {a: [frames[j, a] for j in range(12)] for a in names.values()}


def residuals(data):
    """Use each round to predict both strong injections from the two natural cells."""
    dx = [p["X_m"] - b["X_m"] for p, b in zip(data["P"], data["B"], strict=True)]
    if min(dx) <= 0:
        return None
    result = {}
    for name in WITHHELD:
        result[name] = [
            (a["Y_ms"] - b["Y_ms"]) - (p["Y_ms"] - b["Y_ms"]) * (a["X_m"] - b["X_m"]) / delta
            for a, p, b, delta in zip(data[name], data["P"], data["B"], dx, strict=True)
        ]
    return result


def decision(errors):
    """Apply the common signed miss rule at full precision."""
    if errors is None:
        return "withheld"
    for sign, label in ((1, "positive"), (-1, "negative")):
        if all(
            sign * median(e) >= 5 and sum(sign * v > 0 for v in e) >= 10 for e in errors.values()
        ):
            return label
    return "unresolved"


def report(study, name, key, series):
    """Print the paired median, two order statistics and counts by sign."""
    x = sorted(series)
    print(
        study,
        name,
        key,
        f"{median(x):.4f}",
        f"{x[2]:.4f}",
        f"{x[9]:.4f}",
        sum(v > 0 for v in x),
        sum(v < 0 for v in x),
        sep="\t",
    )


def main(paths):
    """Reduce archives in the order natural, single, combined."""
    print(
        "archive", "cell", "measure", "median", "rank3", "rank10", "positive", "negative", sep="\t"
    )
    for (study, (digest, extra)), directory in zip(ARCHIVES.items(), paths, strict=True):
        data = read(directory, digest, extra)
        for name, cells in data.items():
            for key in sorted(cells[0]):
                report(study, name, key, [a[key] for a in cells])
                if name != "B":
                    report(
                        study,
                        name + "-B",
                        key,
                        [a[key] - b[key] for a, b in zip(cells, data["B"], strict=True)],
                    )
        if study == "combined":
            errors = residuals(data)
            if errors is not None:
                for arm, vals in errors.items():
                    report(study, arm, "residual_ms", vals)
            print("common miss", decision(errors), file=sys.stderr)


if __name__ == "__main__":
    main([Path(p) for p in sys.argv[1:]])
