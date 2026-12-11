"""Generate or verify SHA-256 manifest for hybrid-budget-induction-bounds artifacts."""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TRACKED_FILES = [
    "PROTOCOL.md",
    "engine.py",
    "t35_scaling.py",
    "t36_budget_sweep.py",
    "t36_adversarial.py",
    "t37_witnesses.py",
    "t35_scaling.csv",
    "t36_budget_sweep.csv",
    "t36_adversarial.csv",
    "t36_adversarial.json",
    "t37_witnesses.json",
]


def sha256_file(path: Path) -> str:
    """Return the lowercase hex SHA-256 digest of a file."""
    h = hashlib.sha256()
    h.update(path.read_bytes())
    return h.hexdigest()


def build_manifest() -> dict:
    """Assemble the artifact manifest dictionary with current SHA-256 digests."""
    return {
        "investigation": "grothendieckian-synthesis--hybrid-budget-induction-bounds",
        "source_pin": "f4bde7639689605b70f4120f60f3b487b8913dcc",
        "protocol_commit": "3e8483d59c4d62197e26b0b7cfb6ad61b70f692d",
        "files": {name: sha256_file(HERE / name) for name in TRACKED_FILES},
    }


def main() -> None:
    """Generate or verify manifest.json from the CLI."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--verify", action="store_true")
    args = ap.parse_args()
    manifest_path = HERE / "manifest.json"
    if args.verify:
        stored = json.loads(manifest_path.read_text())
        for name, expected in stored["files"].items():
            actual = sha256_file(HERE / name)
            if actual != expected:
                print(f"MISMATCH {name}: expected {expected}, got {actual}", file=sys.stderr)
                sys.exit(1)
        print(f"Verified {len(stored['files'])} files against manifest.json")
    else:
        data = build_manifest()
        manifest_path.write_text(json.dumps(data, indent=2) + "\n")
        print(f"Wrote manifest.json covering {len(data['files'])} files")


if __name__ == "__main__":
    main()
