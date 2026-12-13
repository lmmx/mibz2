"""Composed fully paid run: OSF in src/ x pshl-memory-relief's incremental discovery, on the i9.

    python3 -B physical.py run OUT [--vm]   # build, verify, time, count; then score
    python3 -B physical.py score OUT        # the frozen rule, offline

A factorial on today's src/, every arm the same driver (`driver.rs` here) at PSHL's shape:

    S      stock Open, stock pool                         (PSHL on today's decoder; baseline)
    SI     stock Open, incremental discovery, 4W window   (pshl-memory-relief's PI4; reference)
    SI2    stock Open, incremental discovery, 2W window   (its PI2; reference)
    OSF    `out-scratch-flat`, stock pool                 (#3213's winner, now from src/)
    OSFI   `out-scratch-flat`, incremental, 4W            (joint candidate)
    OSFI2  `out-scratch-flat`, incremental, 2W            (joint candidate)

Verification, timing, the IMC panel, VOID conditions and the per-arm verdicts are
`pshl-flat-tour-i9/physical.py`'s, imported unchanged, with these arms. The joint readout
(README, Decision rule) is added in `joint()`.
"""

import importlib.util
import json
import shutil
import statistics
import subprocess as sp
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
_BASE = ROOT / "research/composition-probes/pshl-flat-tour-i9/physical.py"
_spec = importlib.util.spec_from_file_location("pshl_flat_tour_physical", _BASE)
P = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(P)
# the base harness's own helpers (its test_recipe) import it as `physical`: share this object
sys.modules.setdefault("physical", P)

OUT = ROOT / "target" / "osf-pshl-composed"
FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-A",
    "dead_code",
    "--cfg",
    'feature="pooled-division"',
]
# arm: (out-scratch-flat compiled in, incremental discovery's window factor; 0 = stock pool)
ARMS = {
    "S": (False, 0),
    "SI": (False, 4),
    "SI2": (False, 2),
    "OSF": (True, 0),
    "OSFI": (True, 4),
    "OSFI2": (True, 2),
}

P.BIN = OUT / "bin"
P.BASE = "S"
P.REFERENCE = "SI"
P.CANDIDATES = ["SI2", "OSF", "OSFI", "OSFI2"]  # every arm but S and SI gets a verdict here
P.ARMS = list(ARMS)


BUILD_LOG = []


def rustc(args):
    """Run rustc, keeping its output for build.log (so a failed build leaves its reason)."""
    r = sp.run(args, capture_output=True, text=True)
    BUILD_LOG.append("+ " + " ".join(map(str, args)) + "\n" + r.stdout + r.stderr)
    if r.returncode != 0:
        raise RuntimeError(f"rustc exit {r.returncode}:\n{r.stderr[-2000:]}")


def build(arm):
    """One arm: today's src/ with the arm's shim, and the driver linked against it."""
    flat, inc = ARMS[arm]
    work = OUT / arm
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    shutil.copytree(ROOT / "src", work / "src")
    with (work / "src/lib.rs").open("a") as f:
        f.write(
            "\n#[doc(hidden)]\npub fn pshl_arm_configure() {}\n"
            f"#[doc(hidden)]\npub fn pshl_arm_window() -> usize {{\n    {inc}\n}}\n"
        )
    cfg = ["--cfg", 'feature="out-scratch-flat"'] if flat else []
    lib = work / "libmibz2.rlib"
    rustc(
        [
            "rustc",
            *FLAGS,
            *cfg,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            work / "src/lib.rs",
            "-o",
            lib,
        ]
    )
    exe = P.BIN / arm
    exe.parent.mkdir(parents=True, exist_ok=True)
    rustc(
        [
            "rustc",
            *FLAGS,
            "-Clto=fat",
            *cfg,
            "--extern",
            f"mibz2={lib}",
            HERE / "driver.rs",
            "-o",
            exe,
        ]
    )
    return P.sha(exe.read_bytes())


def run(out, vm):
    """Build, verify, time and count, then score: `pshl-flat-tour-i9`'s run with these arms."""
    out.mkdir(parents=True, exist_ok=True)
    h = P.host(vm)
    P.check_host(h)
    for k in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
        P.require(not __import__("os").environ.get(k), f"{k} must be unset")
    try:
        h["binaries"] = {a: build(a) for a in ARMS}
    finally:
        (out / "build.log").write_text("".join(BUILD_LOG))
    P.require(len(set(h["binaries"].values())) == len(ARMS), "arms must differ")
    (out / "host.json").write_text(json.dumps(h, indent=1))
    with (out / "records.jsonl").open("w") as fh:

        def log(x):
            fh.write(json.dumps(x) + "\n")
            fh.flush()

        bad = P.verify(out, vm, log)
        arms_ok = [a for a in ARMS if a not in bad]
        P.timed(P.VM_CELLS if vm else P.CELLS, P.VM_ROUNDS if vm else P.ROUNDS, log, arms_ok)
        if not vm:
            P.imc(log, arms_ok)
    for p in out.glob("raw-*"):
        p.unlink()
    shutil.rmtree(out / "damaged", ignore_errors=True)
    score(out)


def joint(out):
    """The joint readout (README): OSFI against OSF, and SI against S, on the primary cell."""
    recs = [json.loads(ln) for ln in (out / "records.jsonl").read_text().splitlines() if ln.strip()]
    timed = [x for x in recs if x["kind"] == "timed"]
    imc = [x for x in recs if x["kind"] == "imc"]
    vm = json.loads((out / "host.json").read_text())["vm"]
    cell = (P.VM_CELLS if vm else P.CELLS)[0][0]
    res = {}
    for a, ref in (("OSFI", "OSF"), ("OSFI2", "OSF"), ("SI", "S"), ("SI2", "S")):
        if not any(x["arm"] == a for x in timed) or not any(x["arm"] == ref for x in timed):
            res[f"{a}/{ref}"] = "not timed"
            continue
        g, lo, hi = P.geo_ci(P.paired(timed, cell, a, ref, "ns"))
        hwm = statistics.median(P.paired(timed, cell, a, ref, "hwm_kb"))
        im = None
        if imc:
            med = {
                x: statistics.median(r["bytes_per_decode"] for r in imc if r["arm"] == x)
                for x in (a, ref)
            }
            im = med[a] / med[ref]
        relieves = (hwm <= 0.95 or (im is not None and im <= 0.95)) and hi < 1.02
        if relieves:
            v = "RELIEVES"
        elif lo > 1.0:
            v = "COSTS"
        else:
            v = "NEUTRAL"
        res[f"{a}/{ref}"] = {
            "verdict": v,
            "wall": [round(g, 4), round(lo, 4), round(hi, 4)],
            "hwm": round(hwm, 4),
            "imc": None if im is None else round(im, 4),
        }
    return res


def score(out):
    """`pshl-flat-tour-i9`'s frozen rule over these arms, then the joint readout and the advance."""
    P.score(out)
    j = joint(out)
    s = json.loads((out / "summary.json").read_text())
    v = s["verdicts"]
    prim = (P.VM_CELLS if s["vm"] else P.CELLS)[0][0]
    wall = lambda a: s["arms"].get(a, {}).get(prim, {}).get("wall_ms", float("inf"))  # noqa: E731
    relief = [
        a
        for a in ("OSFI", "OSFI2")
        if v.get(a) == "PAID-WIN"
        and isinstance(j.get(f"{a}/OSF"), dict)
        and j[f"{a}/OSF"]["verdict"] == "RELIEVES"
    ]
    paid = [a for a in ("OSFI", "OSFI2") if v.get(a) == "PAID-WIN"]
    if s["void"]:
        adv = "none (VOID)"
    elif relief:
        adv = min(relief, key=wall)
    elif v.get("OSF") == "PAID-WIN":
        adv = "OSF"
    elif paid:
        adv = min(paid, key=wall)
    else:
        adv = "none"
    s.update(joint=j, advance=adv)
    (out / "summary.json").write_text(json.dumps(s, indent=1))
    extra = [f"joint {k}: {json.dumps(x)}" for k, x in j.items()] + [f"advance {adv}"]
    with (out / "outcome.txt").open("a") as f:
        f.write("\n".join(extra) + "\n")
    print("\n".join(extra))


def main():
    """Command-line entry point."""
    cmd, out = sys.argv[1], Path(sys.argv[2])
    if cmd == "run":
        run(out, "--vm" in sys.argv)
    elif cmd == "score":
        score(out)
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
