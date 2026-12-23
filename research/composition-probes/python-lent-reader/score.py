"""Read a complete, exact-pin cooperative bundle. See PHYSICAL.md for the decision."""

import json
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
PLAN = ROOT / "bench/cooperative/bench-python-lent-i9.json"
sys.path.insert(0, str(ROOT / "bench"))

import coop_decoder
import cooperative

FILES = {"wikidata": (209_700_196, "a8830caee5c511a6"), "text": (7_937_675, "fc777964fd9417b8")}
STREAM = {"py-blocks", "py-file", "mibz2-inmem-lent"}
BASE_PATHS = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "src",
    "build.rs",
    "python/mibz2",
    "examples/ab.rs",
    "bench/coop_measure.py",
    "bench/coop_decoder.py",
    "bench/cooperative.py",
)
CAND_PATHS = BASE_PATHS + tuple(
    str((HERE / path).relative_to(ROOT))
    for path in ("Cargo.toml", "Cargo.lock", "src", "child.py", "child.sh")
)


def check_pin(plan, pin):
    """Require an unchanged production baseline and unchanged candidate measurement inputs."""
    for role, paths in (("baseline", BASE_PATHS), ("candidate", CAND_PATHS)):
        subprocess.run(
            ["git", "diff", "--exit-code", "--stat", plan["roles"][role], pin, "--", *paths],
            cwd=ROOT,
            check=True,
        )


def require(value, why):
    """Keep validation live when the interpreter is run with -O."""
    if not value:
        raise ValueError(why)


def cells(plan, rows):
    """Verify the machine and API timing boundaries before forming complete pairs."""
    grid = {}
    for batch in rows:
        machine = batch["machine"]
        env = machine["env"]
        require(
            machine["machine"] == "x86_64"
            and env["cores"] == 10
            and env["cpus"] == 20
            and machine["affinity"] == env["cpus_allowed"] == list(range(20))
            and env["cpu_quota"]["state"] == "unlimited",
            "expected the unrestricted 10-core, 20-thread workstation",
        )
        require(machine["files"] == plan["measure"]["files"], "wrong input digests")
        for sample in batch["samples"]:
            name = Path(sample["file"]).stem
            arm = sample["arm"].split("@", 1)[0]
            require(sample["hash"] == FILES[name][1], "wrong output digest")
            require(sample["termination"] == "success" and not sample["err"], "failed child")
            wall, read = sample["wall"], sample["read_s"]
            require(0 < read < wall and sample["rss_kb"] > 0, "invalid read or RSS")
            if arm in STREAM:
                span = sample["last_byte_s"] - read
                total = sample["last_byte_s"]
            else:
                span = sample["api_s"]
                require(sample["verify_s"] > 0, "missing output verification")
                total = read + span + sample["verify_s"]
            # ab reports wall to 4 places and component seconds to 6.
            require(0 < span and total <= wall + 0.000052, "invalid return or EOF boundaries")
            pair = grid.setdefault((name, sample["threads"]), {}).setdefault(sample["round"], {})
            require(arm not in pair, "duplicate arm")
            pair[arm] = dict(sample, span=span)
    return grid


def compare(rounds, arm, control, size):
    """Score ratios of paired elapsed times and report resource use separately."""
    row = {"arm": arm, "control": control, "n": len(rounds)}
    for key in ("span", "wall", "cpu"):
        ratios = [r[arm][key] / r[control][key] for r in rounds.values()]
        row[key] = coop_decoder.geo_ci(ratios)
    for key, factor, field in (("rss_kb", 1 / 1024, "mib"), ("span", 1000, "ms")):
        row[field] = [
            statistics.median(r[a][key] * factor for r in rounds.values()) for a in (control, arm)
        ]
    row["gb_s"] = [size / x / 1e6 for x in row["ms"]]
    return row


def decision(results):
    """Pick a development direction only. No adoption or release decision."""
    harm = [
        (r["name"], r["threads"], key) for r in results for key in ("span", "wall") if r[key][1] > 1
    ]
    if harm:
        return {"route": "repair", "loss": harm}
    primary = next(r for r in results if r["name"] == "wikidata" and r["threads"] == 10)
    return {"route": "advance" if primary["span"][2] < 1 else "inconclusive"}


def score(root, pin):
    """Reject incomplete or mixed registrations and emit all cell-level comparisons."""
    plan = json.loads(PLAN.read_text())
    require(len(pin) == 40 and all(c in "0123456789abcdef" for c in pin), "expected full pin")
    require(json.loads((root / "plan.json").read_text()) == plan, "different plan")
    identity = json.loads((root / "identity.json").read_text())
    require(identity["pin"] == pin, "wrong dispatched pin")
    check_pin(plan, pin)
    complete = json.loads((root / "completeness.json").read_text())
    require(
        complete["completeness"] == "final"
        and complete["registration"] == identity["registration"],
        "not final",
    )
    rows = cooperative.verify(root, plan, identity)  # includes verify_grid and batch SHA-256s
    grid = cells(plan, rows)
    print(
        json.dumps(
            dict(host=identity["host"], pin=pin, effort=sum(r["effort_seconds"] for r in rows))
        )
    )
    for arm, control, production in (
        ("py-blocks", "py-file", True),
        ("py-blocks", "mibz2-inmem-lent", False),
        ("py-exact", "py-decompress", True),
        ("py-exact", "mibz2-whole", False),
    ):
        if not any(a.startswith(arm + "@") for a in plan["measure"]["arms"]):
            continue
        results = []
        for (name, threads), rounds in sorted(grid.items()):
            result = dict(compare(rounds, arm, control, FILES[name][0]), name=name, threads=threads)
            print(json.dumps(result, allow_nan=False))
            results.append(result)
        if production:
            print(json.dumps(dict(arm=arm, **decision(results))))


if __name__ == "__main__":
    if sys.argv[1:] == ["check"]:
        check_pin(json.loads(PLAN.read_text()), "HEAD")
    else:
        score(Path(sys.argv[1]), sys.argv[2])
