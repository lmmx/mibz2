#!/usr/bin/env python3
"""Dry validator for the prepared (not queued) bench-composed-deferred-i9 qualification recipe."""

import hashlib
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RECIPE = ROOT / "bench" / "cooperative" / "bench-composed-deferred-i9.json"


def main() -> None:
    if "--dry" not in sys.argv:
        sys.exit("usage: validate.py --dry")
    spec = json.loads(RECIPE.read_text())
    assert spec["schema"] == 2
    assert spec["investigation"] == "decoder-composition--composed-deferred-output"
    assert spec["queued"] is False
    for role in ("stock", "pr4252", "pr4250", "both"):
        assert role in spec["roles"] and len(spec["roles"][role]) == 40
    for path, want in spec["sources"].items():
        got = hashlib.sha256((ROOT / path).read_bytes()).hexdigest()
        assert got == want, f"{path} is {got}, expected {want}"
    corpora = {c["file"]: c["bz2_sha256"] for c in json.loads((HERE.parent / "corpora_manifest.json").read_text()).values()}
    for file, want in spec["measure"]["corpora_sha256"].items():
        assert corpora[file] == want, f"{file} is not the one in corpora_manifest.json"
    subprocess.run([sys.executable, "-B", str(HERE / "score.py"), "--selftest"], check=True)
    # Verify recipe is NOT in workstation-queue.txt.
    queue = (ROOT / "bench" / "workstation-queue.txt").read_text()
    assert "bench-composed-deferred-i9" not in queue, "recipe must not be queued while dependencies are open"
    print("validate-bench-composed-deferred-i9 --dry: ok (not queued; awaiting #4252/#4250 owner disposition)")


if __name__ == "__main__":
    main()
