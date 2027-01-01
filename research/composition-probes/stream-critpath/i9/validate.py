#!/usr/bin/env python3
"""Validate bench-stream-critpath-i9 registration, source/build digests, and child.sh syntax."""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
PLAN = ROOT / "bench/cooperative/bench-stream-critpath-i9.json"


def sha256(path: Path) -> str:
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def main() -> None:
    sys.path.insert(0, str(ROOT / "bench"))
    import cooperative

    plan = json.loads(PLAN.read_text())
    cooperative.validate(plan)
    for rel, want in plan.get("sources", {}).items():
        got = sha256(ROOT / rel)
        if got != want:
            sys.exit(f"source digest mismatch {rel}: {got} != {want}")
    for rel, want in plan.get("measure", {}).get("builds", {}).items():
        got = sha256(ROOT / rel)
        if got != want:
            sys.exit(f"build digest mismatch {rel}: {got} != {want}")
    for rel, want in plan.get("measure", {}).get("files", {}).items():
        p = ROOT / rel
        if p.is_file():
            got = sha256(p)
            if got != want:
                sys.exit(f"file digest mismatch {rel}: {got} != {want}")
    subprocess.run(["bash", "-n", str(ROOT / "research/composition-probes/stream-critpath/i9/child.sh")], check=True)
    print(f"OK: {PLAN.relative_to(ROOT)} registration digest {cooperative.registration_digest(plan)[:16]}")


if __name__ == "__main__":
    main()
