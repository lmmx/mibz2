"""Check the frozen screen and measured decisions without rewriting files or taking samples."""

import argparse
from contextlib import redirect_stdout
import hashlib
import io
import json
from pathlib import Path
from statistics import median
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

import price

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
EVIDENCE = "277359cff2431a98992a9eff121b3756eeee315e"
FINAL = {
    "retained-rank": (
        "20261220T024603Z-2f939084a13d",
        HERE.parent / "rank-gap-streams/results/rust-1.99.1/i9.json",
        "b96652b40291c688a56ccb4740d5f84c23775487fe99e980133d4c12403dabec",
    ),
    "width-queue": (
        "20261220T040318Z-34437afd29b4",
        HERE / "results/W1-i9.json",
        "5e0945e536383f5fc0c634dcb4e33358668561d91e8eb97cc800b8c9c9f2a9f0",
    ),
}


def python(script, *args):
    """Call an existing verifier in its own process and preserve failures."""
    return subprocess.check_output([sys.executable, "-B", HERE / script, *args], cwd=ROOT)


def prices(temp):
    """Rebuild all ledgers using the published training inputs."""
    out = price.PATH
    units = {k: price.fit(k) for k in price.BASE}
    assert (out / "units.json").read_text() == json.dumps(units, indent=2, sort_keys=True) + "\n"
    try:
        price.PATH = temp
        with redirect_stdout(io.StringIO()):
            price.rank()
    finally:
        price.PATH = out
    for file in ("priced.json", "ranking.tsv"):
        assert (temp / file).read_bytes() == (out / file).read_bytes()
    for key in ("W1", "R1"):
        for phase in ("kernel", "worker"):
            python("trials/score.py", key, phase, "--check")
    python("trials/decompose.py")
    for file in (
        "table",
        "trials/costs",
        "anchor",
        "extension/ledger",
        "extension/plot",
        "margins/residuals",
    ):
        python(file + ".py", "--check")
    print("Original 24, expanded 29, chart, paired local scores and margins agree")


def source(ref, path):
    """Read an exact git object. No fetch or checkout."""
    return subprocess.check_output(["git", "show", f"{ref}:{path}"], cwd=ROOT)


def physical(temp, name, start, saved, digest):
    """Verify both bundles, reproduce the registered score and check the toolchain."""
    decision = json.loads(saved.read_bytes())
    recipe = f"bench-{name}-i9"
    attempt = f"{recipe}/{start}"
    pin = decision["pin"]
    scorer = Path(f"research/{name}-transfer/score.py")
    for path in (
        scorer,
        Path(f"bench/cooperative/{recipe}.json"),
        Path("bench/cooperative.py"),
        Path("bench/coop_measure.py"),
    ):
        assert source(pin, path) == (ROOT / path).read_bytes(), path

    def receipt(event):
        return json.loads(source(EVIDENCE, f"receipts/{attempt}/{event}.json"))

    end = receipt("ended")
    assert end["pin"] == pin and end["exit"] == 0 and end["outcome"] == "passed"
    total = 0.0
    for i in range(2):
        row = receipt(f"batch-{i:04d}")
        assert row["head"] == pin and row["registration"] == decision["registration"]
        assert row["bundle"] == f"{attempt}-batch-{i:04d}.tar.gz" and not row["overran"]
        batch = source(EVIDENCE, row["bundle"])
        assert batch == source(row["evidence_commit"], row["bundle"])
        assert len(batch) == row["size"]
        assert hashlib.sha256(batch).hexdigest() == row["sha256"]
        total += row["effort_seconds"]
        with tarfile.open(fileobj=io.BytesIO(batch), mode="r:gz") as f:
            # Only use the pinned final bundle for scoring. Check that its
            # first batch is the same as the already published partial one.
            prefix = f"{start}-batch-{i:04d}"
            first = f.extractfile(prefix + "/batch-0000.json").read()
            if i == 0:
                partial = first
            else:
                assert (
                    first == partial and row["sha256"] == digest and row["completeness"] == "final"
                )
                f.extractall(temp, filter="data")
    assert total <= receipt("started")["budget_seconds"] == 1200
    dest = temp / prefix
    assert (dest / "toolchain.txt").read_text().startswith("rustc 1.99.1 (58cf8f9c3 ")
    assert python(ROOT / scorer, dest, pin) == saved.read_bytes()
    if name == "width-queue":
        python("transfer.py", dest, "--check")
    print(name, decision["verdict"], f"{total:.3f} seconds")
    for build, item in decision["builds"].items():
        r = item["ratios"]
        assert len(r) == 16 and median(r) == item["wall_ratio"]
        dropped = [median(r[:i] + r[i + 1 :]) for i in range(len(r))]
        print(
            f"  {build} {median(r):.8f}, omitting one pair {min(dropped):.8f} to {max(dropped):.8f}"
        )


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Checks require Python assertions")
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument(
        "--evidence",
        action="store_true",
        help="also verify original i9 archives from the local evidence history",
    )
    a = cli.parse_args()
    print(python("sources/check.py").decode().strip())
    with TemporaryDirectory() as directory:
        temp = Path(directory)
        prices(temp)
        if a.evidence:
            for name, inputs in FINAL.items():
                physical(temp, name, *inputs)
