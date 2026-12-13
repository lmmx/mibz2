"""End-to-end exactness of the `out-scratch-flat` src port against stock on today's `src/`.

Builds two arms of `pshl-flat-tour-i9`'s driver from the repository's own `src/` (no overlay):
`S` (stock) and `PORT` (`--cfg feature="out-scratch-flat"`), both with `pooled-division`, then
runs that harness's verification unchanged: byte exactness against libbzip2 on Wikidata x4
(pool), x1 (`seq`) and the four guards, and damaged-input parity with `S` (exit, error, partial
bytes and fold) on its 24 deterministic damaged inputs through `seq` and the pool. Optionally
times the two arms on the pool (`--time ROUNDS`).

    python3 -B research/composition-probes/osf-production-port/verify_port.py OUT [--time 5]
"""

import json
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "research/composition-probes/pshl-flat-tour-i9"))
import physical as P  # noqa: E402

OUT = ROOT / "target" / "osf-production-port"
FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "--cfg",
    'feature="pooled-division"',
]


def build(arm, cfg):
    """Build one arm from the repository's src/ with the shim the driver expects."""
    work = OUT / arm
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    shutil.copytree(ROOT / "src", work / "src")
    with (work / "src/lib.rs").open("a") as f:
        f.write("\n#[doc(hidden)]\npub fn pshl_arm_configure() {}\n")
    lib = work / "libmibz2.rlib"
    subprocess.run(
        [
            "rustc",
            *FLAGS,
            *cfg,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            work / "src/lib.rs",
            "-o",
            lib,
        ],
        check=True,
    )
    exe = OUT / "bin" / arm
    exe.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "rustc",
            *FLAGS,
            "-Clto=fat",
            *cfg,
            "--extern",
            f"mibz2={lib}",
            ROOT / "research/composition-probes/pshl-flat-tour-i9/driver.rs",
            "-o",
            exe,
        ],
        check=True,
    )
    return exe


def main():
    """Build S and PORT, verify, optionally time; print a summary."""
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    build("S", [])
    build("PORT", ["--cfg", 'feature="out-scratch-flat"'])
    P.BIN = OUT / "bin"
    P.ARMS = ["S", "PORT"]
    P.CANDIDATES = ["PORT"]
    recs = []
    bad = P.verify(out, "--vm" in sys.argv, recs.append)
    exact = [r for r in recs if r["kind"] == "exact"]
    damaged = [r for r in recs if r["kind"] == "damaged"]
    print(
        f"exact {sum(r['ok'] for r in exact)}/{len(exact)}; damaged identical "
        f"{sum(not r['differ'] for r in damaged)}/{len(damaged)}; disqualified {sorted(bad)}"
    )
    if "--time" in sys.argv:
        rounds = int(sys.argv[sys.argv.index("--time") + 1])
        cells = [("wiki", P.WIKI, 4, "pool_t4")]
        P.timed(cells, rounds, recs.append, ["S", "PORT"])
        t = [r for r in recs if r["kind"] == "timed"]
        ratios = P.paired(t, "wiki", "PORT", "S", "ns")
        g, lo, hi = P.geo_ci(ratios)
        print(
            f"pool_t4 Wikidata x4 PORT/S wall {g:.4f} [{lo:.4f}, {hi:.4f}] over {len(ratios)} rounds"
        )
    (out / "records.jsonl").write_text("".join(json.dumps(r) + "\n" for r in recs))
    for p in out.glob("raw-*"):
        p.unlink()
    shutil.rmtree(out / "damaged", ignore_errors=True)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
