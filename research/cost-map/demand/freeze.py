"""Reproduce the pre-measurement forecast from whole-block cuts and untimed, CRC-checked counts."""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent), str(HERE.parent / "recalibration")]
import measure
from release_account import Account, ROUTES

# bench/wikidata-distinct.json, December 2026. Independent Python bz2 + driver FNV over LE u64s.
HELD = {
    "c01": ("d14325129e7026ff85b5652ce6f37dadb231b451f8c46cd493db1c7537030346", "4a99f54b5b83d69f"),
    "c06": ("c5389ce48bf807c6183723cc1db9b785d7a967eb5e823b00b15d237148e98ef6", "3cee6d17491640e7"),
}


def freeze(work):
    account = Account()
    files = {key: work / f"{key}.blocks.bz2" for key in HELD}
    seen = {f["sha256"] for f in account.plan["files"].values()}
    for key, path in files.items():
        sha = measure.sha256(path)
        if sha in seen or sha != HELD[key][0]:
            raise ValueError(f"reused or unpinned input: {key}")
        seen.add(sha)
    counts = measure.count(work, files)
    cells = [account.forecast(m, counts[k]) | {"file": k} for m in ROUTES for k in HELD]
    return dict(identity=account.identity, development=["c02", "c05"],
                rule="Six rounds. Compare transfer vs account over eight cells. Require lower MAE and worst absolute error and smaller absolute bias. Diagnostic only.",
                files={k: dict(sha256=sha, hash=h, counts=counts[k]) for k, (sha, h) in HELD.items()},
                cells=cells)


if __name__ == "__main__":
    print(json.dumps(freeze(Path(sys.argv[1]).resolve()), indent=2))
