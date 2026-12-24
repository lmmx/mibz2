"""Read only a complete, pinned cooperative result, including the machine-code audit."""

from pathlib import Path
from statistics import median
import hashlib
import json
import re
import sys

from prepare import HERE, PLAN, PROBE, ROOT

sys.path.insert(0, str(PROBE))
sys.path.insert(0, str(ROOT / "bench"))
import cooperative as coop  # noqa: E402
import coop_measure as measure  # noqa: E402
from score import interval  # noqa: E402


def compare(plan, batches):
    """Keep directions, uncertainty and resource checks separate for both layouts."""
    rows = measure.verify_grid(plan, batches)
    if any(not isinstance(r["rss_kb"], int) or r["rss_kb"] <= 0 for r in rows):
        raise ValueError("missing peak memory")
    report = []
    primary_loss, risks = [], []
    transfer = True
    for name in plan["measure"]["files"]:
        corpus = Path(name).stem
        for suffix in ("", "32"):

            def arm(label):
                return [
                    r
                    for r in rows
                    if r["file"] == name and r["arm"].split("@")[0] == label + suffix
                ]

            ctrl, cand = arm("base"), arm("direct")
            if not ctrl or [r["round"] for r in ctrl] != [r["round"] for r in cand]:
                raise ValueError("comparison is not paired")

            def ratio(field):
                return [y[field] / x[field] for x, y in zip(ctrl, cand, strict=True)]

            m, lo, hi = interval(ratio("wall"))
            peak = median(ratio("rss_kb"))
            tag = corpus + ("/aligned" if suffix else "/default")
            report.append(
                dict(
                    cell=tag,
                    pairs=len(ctrl),
                    base_ms=median(x["wall"] for x in ctrl) * 1000,
                    candidate_ms=median(x["wall"] for x in cand) * 1000,
                    median=m,
                    lo=lo,
                    hi=hi,
                    peak_ratio=peak,
                    cpu_ratio=median(ratio("cpu")),
                    hash=ctrl[0]["hash"],
                )
            )
            if corpus in ("wikidata", "distinct"):
                transfer &= hi < 1
                if lo > 1:
                    primary_loss.append(tag)
            elif lo > 1 and m > 1.015:
                risks.append(tag)
            if peak > 1.05:
                risks.append(tag + "/peak")
    verdict = (
        "LOSS"
        if primary_loss
        else "REVIEW COST"
        if risks
        else "TRANSFER"
        if transfer
        else "UNCLEAR"
    )
    return dict(verdict=verdict, regressions=primary_loss, risks=risks, cells=report)


def verify_code(meta):
    """Bind the archived disassembly back to all four measured executables."""
    code = meta["disassembly"]
    files = meta["artifacts"]
    if files["disassembly.txt"] != hashlib.sha256(code.encode()).hexdigest():
        raise ValueError("invalid disassembly digest")
    _, default, aligned = code.split("\nlayout ")
    for layout, part in [("default", default), ("jcc", aligned)]:
        if not part.startswith(layout + " RUSTFLAGS "):
            raise ValueError("wrong disassembly layout")
        for v in ("base", "lazy"):
            sha = files[f"{v}-{layout}/release/examples/ab"]
            if f"\n{v} {sha}\n" not in part:
                raise ValueError("changed executable")
        ctrl, trial = part.split("\nlazy ")
        for label in ("records", "crc", "chase", "spell", "fused"):
            if any(f"\n  {label} " not in arm for arm in (ctrl, trial)):
                raise ValueError("missing stock SIMD path")
        for label in ("queue", "settle"):
            if f"\n  {label} " in ctrl or f"\n  {label} " not in trial:
                raise ValueError(f"unexpected kernel presence for {label}")


def read(path, pin):
    """Verify the frozen plan, pin, batch identity and input hashes before scoring."""
    plan = json.loads(PLAN.read_bytes())
    if plan != json.loads((path / "plan.json").read_bytes()):
        raise ValueError("other plan")
    ident = json.loads((path / "identity.json").read_bytes())
    final = json.loads((path / "completeness.json").read_bytes())
    digest = coop.registration_digest(plan)
    if (
        ident["pin"] != pin
        or final["completeness"] != "final"
        or final["batch"] + 1 != final["batches"]
        or final["batches"] != plan["batches"]
        or ident["registration"] != digest
        or final["registration"] != digest
    ):
        raise ValueError("requires the final bundle at the exact ready pin")
    batches = coop.verify(path, plan, ident)
    inputs = {p.stem + ".bz2": p.read_text().strip() for p in (HERE / "inputs").glob("*.sha256")}
    for b in batches:
        machine = b["machine"]
        meta = machine["env"]["sequential_reader"]
        if machine["files"] != plan["measure"]["files"] or meta["inputs"] != inputs:
            raise ValueError("other compressed inputs")
        if machine["executables"] != plan["measure"]["builds"]:
            raise ValueError("changed launcher")
        verify_code(meta)
    if any(not re.fullmatch("[0-9a-f]{16}", s["hash"]) for b in batches for s in b["samples"]):
        raise ValueError("missing output hash")
    return dict(pin=pin, registration=digest, **compare(plan, batches))


if __name__ == "__main__":
    print(json.dumps(read(Path(sys.argv[1]), sys.argv[2]), indent=2))
