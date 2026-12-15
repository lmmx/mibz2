#!/usr/bin/env python3
"""Check saved hashes and reconstruct every patch in temporary directories only."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent


def digest(b):
    return hashlib.sha256(b).hexdigest()


def check(path, data, expected):
    if digest(data) != expected:
        raise SystemExit(f"SHA-256 mismatch for {path}")


def main():
    for entry in (HERE / "SHA256SUMS").read_text().splitlines():
        expected, name = entry.split("  ", 1)
        check(name, (HERE / name).read_bytes(), expected)
    for name, group in json.loads((HERE / "patches.json").read_text()).items():
        base = group["base"]
        with tempfile.TemporaryDirectory() as tmp:
            for file, spec in group["files"].items():
                data = subprocess.check_output(["git", "show", f"{base}:{file}"])
                check(f"{base}:{file}", data, spec["before"])
                path = Path(tmp) / file
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            env = dict(os.environ, GIT_CEILING_DIRECTORIES=str(Path(tmp).parent))
            for key in ("GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"):
                env.pop(key, None)
            subprocess.run(
                ["git", "apply", "--no-index", "--whitespace=error", str(HERE / name)],
                check=True, cwd=tmp, env=env,
            )
            for file, spec in group["files"].items():
                check(file, (Path(tmp) / file).read_bytes(), spec["after"])
        print(f"checked {name} at {base}")
    print("Files and patches verified. Compilation and physical validation are separate.")


if __name__ == "__main__":
    main()
